//! Host-controlled resource budgets and bounded input reading.
//!
//! These limits belong to the trusted host, not to ViLok syntax. A program
//! cannot read, raise or replace them. The defaults are the proposed test
//! profile from `docs/design/input-limits.md`, measured before adoption.

use std::fmt;
use std::io::{self, BufRead, Read, Write};

/// Inclusive source byte limit for the default test profile (1 MiB).
pub const DEFAULT_SOURCE_BYTES: usize = 1024 * 1024;
/// Inclusive answer content limit, excluding one line ending (64 KiB).
pub const DEFAULT_ANSWER_BYTES: usize = 64 * 1024;
/// Inclusive raw input byte limit for one run, including line endings (1 MiB).
pub const DEFAULT_TOTAL_INPUT_BYTES: usize = 1024 * 1024;
/// Inclusive output byte limit for the default test profile (8 MiB).
pub const DEFAULT_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Inclusive limit for text built by joining values with the default profile (1 MiB).
pub const DEFAULT_VALUE_BYTES: usize = 1024 * 1024;

/// Trusted host limits for one check and one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Budgets {
    /// Complete source size in UTF-8 bytes, including a byte order mark and CRLF.
    pub source_bytes: usize,
    /// One answer's UTF-8 content, excluding one LF or CRLF line ending.
    pub answer_bytes: usize,
    /// Raw bytes consumed by all answers in one run, including endings and retries.
    pub total_input_bytes: usize,
    /// Output bytes shown in one run.
    pub output_bytes: usize,
    /// Largest text value built by joining in one run. Single source literals
    /// are bounded by `source_bytes`, and one answer by `answer_bytes`.
    pub value_bytes: usize,
}

impl Default for Budgets {
    fn default() -> Self {
        Self {
            source_bytes: DEFAULT_SOURCE_BYTES,
            answer_bytes: DEFAULT_ANSWER_BYTES,
            total_input_bytes: DEFAULT_TOTAL_INPUT_BYTES,
            output_bytes: DEFAULT_OUTPUT_BYTES,
            value_bytes: DEFAULT_VALUE_BYTES,
        }
    }
}

/// Formats a byte limit for plain-English messages.
pub fn format_bytes(bytes: usize) -> String {
    if bytes >= 1024 * 1024 && bytes.is_multiple_of(1024 * 1024) {
        format!("{} MiB", bytes / (1024 * 1024))
    } else if bytes >= 1024 && bytes.is_multiple_of(1024) {
        format!("{} KiB", bytes / 1024)
    } else if bytes == 1 {
        "1 byte".to_string()
    } else {
        format!("{bytes} bytes")
    }
}

/// A source read failure. Messages never include source text.
#[derive(Debug)]
pub enum SourceError {
    /// The source was longer than the host limit.
    TooLarge { limit: usize },
    /// The complete source within budget was not valid UTF-8.
    InvalidUtf8,
    /// The operating system could not read the file.
    Io(io::Error),
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { limit } => write!(
                f,
                "This program is larger than {}. Shorten it and try again. No steps ran.",
                format_bytes(*limit)
            ),
            Self::InvalidUtf8 => f.write_str(
                "This program is not valid UTF-8 text. Save it as UTF-8 and try again. No steps ran.",
            ),
            Self::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SourceError {}

/// Checks a source length at the shared checker entry point.
pub fn validate_source_len(len: usize, budgets: &Budgets) -> Result<(), String> {
    if len > budgets.source_bytes {
        return Err(SourceError::TooLarge {
            limit: budgets.source_bytes,
        }
        .to_string());
    }
    Ok(())
}

/// Reads all source through a bounded reader.
///
/// At most `limit + 1` bytes are read. The extra byte detects excess and
/// separates an exact-length source from an oversized one. UTF-8 is checked
/// only after the length check, so an oversized file ending in a split
/// multibyte character reports excess. No partial prefix is returned.
pub fn read_source<R: Read>(mut reader: R, budgets: &Budgets) -> Result<String, SourceError> {
    let limit = budgets.source_bytes;
    let cap = limit.saturating_add(1);
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let remaining = cap.saturating_sub(bytes.len());
        if remaining == 0 {
            break;
        }
        let want = remaining.min(chunk.len());
        let read = match reader.read(&mut chunk[..want]) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(SourceError::Io(error)),
        };
        if bytes.try_reserve_exact(read).is_err() {
            return Err(SourceError::TooLarge { limit });
        }
        bytes.extend_from_slice(&chunk[..read]);
    }
    if bytes.len() > limit {
        return Err(SourceError::TooLarge { limit });
    }
    String::from_utf8(bytes).map_err(|_| SourceError::InvalidUtf8)
}

/// A bounded answer read failure. Messages never include answer text.
#[derive(Debug, PartialEq, Eq)]
pub enum AnswerError {
    /// Input ended before any byte of the next answer.
    EndOfInput,
    /// The answer content was longer than the per-answer limit.
    TooLong { limit: usize },
    /// All answers together used more bytes than the per-run limit.
    TotalExceeded { limit: usize },
    /// The completed answer within budget was not valid UTF-8.
    InvalidUtf8,
    /// The reader returned an operating system error.
    Io,
    /// Memory for the bounded answer could not be allocated.
    OutOfMemory,
}

/// Reads answers one line at a time within host limits.
///
/// The reader counts raw UTF-8 bytes, keeps no bytes from earlier lines and
/// stops on the first excess byte instead of draining the stream. It works
/// with a reader that returns one byte at a time.
pub struct AnswerReader<'io> {
    input: &'io mut dyn BufRead,
    answer_limit: usize,
    total_limit: usize,
    used: usize,
}

impl<'io> AnswerReader<'io> {
    /// Starts a fresh set of counters for one run.
    pub fn new(input: &'io mut dyn BufRead, budgets: &Budgets) -> Self {
        Self {
            input,
            answer_limit: budgets.answer_bytes,
            total_limit: budgets.total_input_bytes,
            used: 0,
        }
    }

    /// Raw bytes consumed by answers so far in this run.
    pub fn used_bytes(&self) -> usize {
        self.used
    }

    /// Reads one answer. A final line without LF is accepted at end of input.
    pub fn read_answer(&mut self) -> Result<String, AnswerError> {
        let answer_limit = self.answer_limit;
        let total_limit = self.total_limit;
        let mut content = Vec::new();
        let mut line_bytes = 0usize;
        loop {
            let mut consumed = 0usize;
            let mut line_finished = false;
            let mut eof = false;
            {
                let buf = self.input.fill_buf().map_err(|_| AnswerError::Io)?;
                if buf.is_empty() {
                    eof = true;
                } else {
                    for (index, &byte) in buf.iter().enumerate() {
                        if self.used.saturating_add(line_bytes) >= total_limit {
                            return Err(AnswerError::TotalExceeded { limit: total_limit });
                        }
                        line_bytes += 1;
                        consumed = index + 1;
                        if byte == b'\n' {
                            // A CR immediately before LF belongs to the line ending.
                            if content.last() == Some(&b'\r') {
                                content.pop();
                            }
                            line_finished = true;
                            break;
                        }
                        if content.try_reserve(1).is_err() {
                            return Err(AnswerError::OutOfMemory);
                        }
                        content.push(byte);
                        let over = content.len() > answer_limit;
                        // One CR may be the first half of a CRLF terminator.
                        let pending_cr =
                            content.len() == answer_limit.saturating_add(1) && byte == b'\r';
                        if over && !pending_cr {
                            return Err(AnswerError::TooLong {
                                limit: answer_limit,
                            });
                        }
                    }
                }
            }
            if consumed > 0 {
                self.input.consume(consumed);
            }
            if line_finished {
                self.used += line_bytes;
                break;
            }
            if eof {
                if line_bytes == 0 {
                    return Err(AnswerError::EndOfInput);
                }
                self.used += line_bytes;
                break;
            }
        }
        if content.len() > answer_limit {
            return Err(AnswerError::TooLong {
                limit: answer_limit,
            });
        }
        String::from_utf8(content).map_err(|_| AnswerError::InvalidUtf8)
    }
}

/// Writes output through a host byte limit.
pub struct LimitedWriter<'io> {
    inner: &'io mut dyn Write,
    limit: usize,
    written: usize,
    reached: bool,
}

impl<'io> LimitedWriter<'io> {
    /// Wraps a writer with an inclusive byte limit.
    pub fn new(inner: &'io mut dyn Write, limit: usize) -> Self {
        Self {
            inner,
            limit,
            written: 0,
            reached: false,
        }
    }

    /// Reports whether a write stopped because of the limit.
    pub fn reached(&self) -> bool {
        self.reached
    }

    /// The active output limit in bytes.
    pub fn limit(&self) -> usize {
        self.limit
    }
}

impl Write for LimitedWriter<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        let remaining = self.limit.saturating_sub(self.written);
        if remaining == 0 {
            self.reached = true;
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "output limit reached",
            ));
        }
        let take = data.len().min(remaining);
        let wrote = self.inner.write(&data[..take])?;
        self.written += wrote;
        Ok(wrote)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests;
