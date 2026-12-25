use std::io::{self, Cursor, Write};

use crate::budget::{self, Budgets};
use crate::engine;

/// Browser-side cap to prevent excessive output from overwhelming the UI.
/// This is a playground safeguard and does not change ViLok language limits.
pub const PLAYGROUND_OUTPUT_LIMIT: usize = 256 * 1024;
pub const PLAYGROUND_OUTPUT_LIMIT_MESSAGE: &str =
    "Browser output limit reached (256 KB). Try fewer repeats or shorter output.";

pub struct CappedWriter {
    buf: Vec<u8>,
    truncated: bool,
    limit: usize,
}

impl CappedWriter {
    pub fn new(limit: usize) -> Self {
        Self {
            buf: Vec::new(),
            truncated: false,
            limit,
        }
    }

    pub fn truncated(&self) -> bool {
        self.truncated
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    fn over_limit(&mut self) -> io::Error {
        self.truncated = true;
        io::Error::new(io::ErrorKind::WriteZero, "Browser output limit reached.")
    }
}

impl Write for CappedWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let remaining = self.limit.saturating_sub(self.buf.len());
        if remaining == 0 {
            return Err(self.over_limit());
        }
        let take = data.len().min(remaining);
        self.buf.extend_from_slice(&data[..take]);
        if take < data.len() {
            return Err(self.over_limit());
        }
        Ok(take)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Debug)]
pub struct PlayResult {
    pub ok: bool,
    pub output: Vec<u8>,
    pub message: String,
}

/// Check and run source with predefined input under an output byte cap.
pub fn run(source: &str, input: &str, limit: usize) -> PlayResult {
    let budgets = Budgets::default();
    let program = match engine::check_with_budgets(source, &budgets) {
        Ok(program) => program,
        Err(message) => {
            return PlayResult {
                ok: false,
                output: Vec::new(),
                message,
            };
        }
    };
    run_checked(&program, input.as_bytes(), limit, &budgets)
}

/// Execute a checked program with the same input and output bounds as WASM.
pub(crate) fn run_checked(
    program: &engine::Program<'_>,
    input: &[u8],
    limit: usize,
    budgets: &Budgets,
) -> PlayResult {
    if input.len() > budgets.total_input_bytes {
        return PlayResult {
            ok: false,
            output: Vec::new(),
            message: format!(
                "Answers are larger than {} in total. Use fewer or shorter answers.",
                budget::format_bytes(budgets.total_input_bytes)
            ),
        };
    }
    let mut writer = CappedWriter::new(limit);
    let mut reader = Cursor::new(input);
    match program.run_with_budgets(&mut reader, &mut writer, budgets) {
        Ok(()) => PlayResult {
            ok: true,
            output: writer.into_bytes(),
            message: String::new(),
        },
        Err(message) => {
            let truncated = writer.truncated();
            let message = if truncated {
                PLAYGROUND_OUTPUT_LIMIT_MESSAGE.into()
            } else {
                message
            };
            PlayResult {
                ok: false,
                output: writer.into_bytes(),
                message,
            }
        }
    }
}
