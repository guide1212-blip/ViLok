use super::*;
use std::io::{Read, Write};

struct OneByte<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Read for OneByte<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.data.len() || out.is_empty() {
            return Ok(0);
        }
        out[0] = self.data[self.pos];
        self.pos += 1;
        Ok(1)
    }
}

impl BufRead for OneByte<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.pos >= self.data.len() {
            Ok(&[])
        } else {
            Ok(&self.data[self.pos..self.pos + 1])
        }
    }

    fn consume(&mut self, amount: usize) {
        self.pos = (self.pos + amount).min(self.data.len());
    }
}

/// Returns small chunks and counts how many bytes were requested from it.
struct Chunked<'a> {
    data: &'a [u8],
    pos: usize,
    size: usize,
    fills: usize,
}

impl Read for Chunked<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let want = out.len().min(self.size);
        let take = want.min(self.data.len() - self.pos);
        out[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
        self.pos += take;
        Ok(take)
    }
}

impl BufRead for Chunked<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.fills += 1;
        let want = self.size.min(self.data.len() - self.pos);
        Ok(&self.data[self.pos..self.pos + want])
    }

    fn consume(&mut self, amount: usize) {
        self.pos = (self.pos + amount).min(self.data.len());
    }
}

fn budgets(source_bytes: usize, answer_bytes: usize, total_input_bytes: usize) -> Budgets {
    Budgets {
        source_bytes,
        answer_bytes,
        total_input_bytes,
        output_bytes: 1024,
        value_bytes: 1024,
    }
}

#[test]
fn formats_inclusive_limits() {
    assert_eq!(format_bytes(1024 * 1024), "1 MiB");
    assert_eq!(format_bytes(64 * 1024), "64 KiB");
    assert_eq!(format_bytes(1), "1 byte");
    assert_eq!(format_bytes(17), "17 bytes");
    assert_eq!(format_bytes(1500), "1500 bytes");
}

#[test]
fn source_budget_accepts_exact_and_rejects_one_more_byte() {
    let exact = vec![b'a'; 64];
    let mut exact_with_bom_crlf = b"\xEF\xBB\xBF".to_vec();
    exact_with_bom_crlf.extend_from_slice(b"show \"ok\"\r\n");
    let limit = exact_with_bom_crlf.len();
    let profile = budgets(limit, 16, 16);
    assert_eq!(
        read_source(exact_with_bom_crlf.as_slice(), &profile).unwrap(),
        String::from_utf8(exact_with_bom_crlf.clone()).unwrap()
    );

    let mut over = exact_with_bom_crlf.clone();
    over.push(b' ');
    assert!(matches!(
        read_source(over.as_slice(), &profile),
        Err(SourceError::TooLarge { limit: l }) if l == limit
    ));

    let small = budgets(64, 16, 16);
    assert_eq!(read_source(exact.as_slice(), &small).unwrap().len(), 64);
    assert!(matches!(
        read_source(&[b'a'; 65][..], &small),
        Err(SourceError::TooLarge { .. })
    ));
    assert_eq!(validate_source_len(64, &small), Ok(()));
    assert!(
        validate_source_len(65, &small)
            .unwrap_err()
            .contains("No steps ran.")
    );
}

#[test]
fn source_reader_stops_at_detection_byte_and_handles_one_byte_reads() {
    let data = vec![b'a'; 10_000];
    let profile = budgets(32, 16, 16);
    let mut reader = Chunked {
        data: &data,
        pos: 0,
        size: 1,
        fills: 0,
    };
    let error = read_source(&mut reader, &profile).unwrap_err();
    assert!(matches!(error, SourceError::TooLarge { limit: 32 }));
    assert_eq!(reader.pos, 33);

    let mut one = OneByte {
        data: b"show \"ok\"",
        pos: 0,
    };
    assert_eq!(
        read_source(&mut one, &budgets(32, 16, 16)).unwrap(),
        "show \"ok\""
    );
}

#[test]
fn source_rejects_invalid_utf8_within_budget() {
    let profile = budgets(16, 16, 16);
    assert!(matches!(
        read_source(&[b'a', 0xFF, b'\n'][..], &profile),
        Err(SourceError::InvalidUtf8)
    ));
}

#[test]
fn source_oversized_on_split_multibyte_reports_excess_first() {
    // "abc" + "é" (2 bytes) + first byte of a 3-byte character = 6 bytes.
    let bytes = b"abc\xC3\xA9\xE2";
    let profile = budgets(5, 16, 16);
    let error = read_source(&bytes[..], &profile).unwrap_err();
    assert!(format!("{error}").contains("larger than 5 bytes"));
    assert!(!format!("{error}").contains("UTF-8"));
}

#[test]
fn source_reads_a_file_that_grows_after_the_first_read() {
    struct Growing {
        first: bool,
        rest: &'static [u8],
    }
    impl Read for Growing {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let data = if self.first {
                self.first = false;
                b"show \"ok\""
            } else {
                self.rest
            };
            let take = data.len().min(out.len());
            out[..take].copy_from_slice(&data[..take]);
            Ok(take)
        }
    }
    let mut reader = Growing {
        first: true,
        rest: &[b' '; 200],
    };
    assert!(matches!(
        read_source(&mut reader, &budgets(20, 16, 16)),
        Err(SourceError::TooLarge { limit: 20 })
    ));
}

#[test]
fn host_can_override_source_budget() {
    let data = vec![b' '; 100];
    assert!(read_source(data.as_slice(), &budgets(10, 16, 16)).is_err());
    assert_eq!(
        read_source(data.as_slice(), &budgets(100, 16, 16))
            .unwrap()
            .len(),
        100
    );
}

#[test]
fn answer_reader_handles_lf_crlf_eof_and_one_byte_chunks() {
    let input = b"one\ntwo\r\nthree";
    let profile = budgets(16, 16, 64);
    let mut source = OneByte {
        data: input,
        pos: 0,
    };
    let mut reader = AnswerReader::new(&mut source, &profile);
    assert_eq!(reader.read_answer().unwrap(), "one");
    assert_eq!(reader.read_answer().unwrap(), "two");
    assert_eq!(reader.read_answer().unwrap(), "three");
    assert_eq!(reader.read_answer(), Err(AnswerError::EndOfInput));
    assert_eq!(reader.used_bytes(), input.len());
}

#[test]
fn answer_reader_keeps_split_crlf_out_of_content() {
    let profile = budgets(16, 5, 64);
    let input = b"12345\r\n";
    let mut source = Chunked {
        data: input,
        pos: 0,
        size: 1,
        fills: 0,
    };
    let mut reader = AnswerReader::new(&mut source, &profile);
    assert_eq!(reader.read_answer().unwrap(), "12345");
    assert_eq!(reader.used_bytes(), 7);
}

#[test]
fn answer_content_limit_counts_bytes_and_allows_one_terminator() {
    let profile = budgets(16, 4, 64);
    for input in [
        &b"aaaa\n"[..],
        &b"aaaa\r\n"[..],
        &b"aaaa"[..],
        "éé\r\n".as_bytes(),
    ] {
        let mut source: &[u8] = input;
        let mut reader = AnswerReader::new(&mut source, &profile);
        let answer = reader.read_answer().unwrap();
        assert!(answer == "aaaa" || answer == "éé");
    }

    for input in [
        &b"aaaaa\n"[..],
        &b"aaaaa\r\n"[..],
        &b"aaaaa"[..],
        "ééa\n".as_bytes(),
    ] {
        let mut source: &[u8] = input;
        let mut reader = AnswerReader::new(&mut source, &profile);
        let error = reader.read_answer().unwrap_err();
        assert_eq!(error, AnswerError::TooLong { limit: 4 }, "{input:?}");
    }
}

#[test]
fn answer_with_five_content_bytes_and_crlf_is_too_long() {
    let profile = budgets(16, 5, 64);
    let mut source: &[u8] = b"123456\r\n";
    let mut reader = AnswerReader::new(&mut source, &profile);
    assert_eq!(reader.read_answer(), Err(AnswerError::TooLong { limit: 5 }));
}

#[test]
fn answer_utf8_is_checked_after_length_and_within_budget() {
    let profile = budgets(16, 4, 64);
    let mut source: &[u8] = &[0xFF, b'\n'];
    let mut reader = AnswerReader::new(&mut source, &profile);
    assert_eq!(reader.read_answer(), Err(AnswerError::InvalidUtf8));

    // Two ASCII bytes plus a split two-byte character exceeds four bytes.
    let split = [b'a', b'a', 0xC3, 0xA9, b'b', b'\n'];
    let mut source: &[u8] = &split;
    let mut reader = AnswerReader::new(&mut source, &profile);
    assert_eq!(reader.read_answer(), Err(AnswerError::TooLong { limit: 4 }));
    assert_eq!(reader.used_bytes(), 0);
}

#[test]
fn oversized_answer_stops_without_draining_a_long_stream() {
    let data = vec![b'x'; 100_000];
    let profile = budgets(16, 8, 1_000_000);
    let mut source = Chunked {
        data: &data,
        pos: 0,
        size: 1,
        fills: 0,
    };
    let error;
    {
        let mut reader = AnswerReader::new(&mut source, &profile);
        error = reader.read_answer();
        assert_eq!(reader.used_bytes(), 0);
    }
    assert_eq!(error, Err(AnswerError::TooLong { limit: 8 }));
    // It peeks only the byte after the limit to detect the line end.
    assert_eq!(source.fills, 9);
    assert_eq!(source.pos, 8);
}

#[test]
fn blank_answers_and_retries_count_toward_the_total() {
    let profile = budgets(16, 4, 6);
    let input = b"\n\nabc\nx";
    let mut source: &[u8] = input;
    let mut reader = AnswerReader::new(&mut source, &profile);
    assert_eq!(reader.read_answer().unwrap(), "");
    assert_eq!(reader.read_answer().unwrap(), "");
    assert_eq!(reader.read_answer().unwrap(), "abc");
    assert_eq!(reader.used_bytes(), 6);
    assert_eq!(
        reader.read_answer(),
        Err(AnswerError::TotalExceeded { limit: 6 })
    );
}

#[test]
fn total_limit_counts_raw_bytes_and_stops_at_the_first_excess_byte() {
    let profile = budgets(16, 100, 4);
    let input = b"abcde\n";
    let mut source: &[u8] = input;
    let mut reader = AnswerReader::new(&mut source, &profile);
    assert_eq!(
        reader.read_answer(),
        Err(AnswerError::TotalExceeded { limit: 4 })
    );
    assert_eq!(reader.used_bytes(), 0);
}

#[test]
fn default_profile_total_holds_sixteen_maximal_answers_and_rejects_one_more() {
    let line = format!("{}\n", "a".repeat(DEFAULT_ANSWER_BYTES - 1));
    let batch = line.repeat(16);
    assert_eq!(batch.len(), DEFAULT_TOTAL_INPUT_BYTES);
    let profile = Budgets::default();
    let mut source: &[u8] = batch.as_bytes();
    let mut reader = AnswerReader::new(&mut source, &profile);
    for _ in 0..16 {
        assert_eq!(
            reader.read_answer().unwrap().len(),
            DEFAULT_ANSWER_BYTES - 1
        );
    }
    assert_eq!(reader.used_bytes(), DEFAULT_TOTAL_INPUT_BYTES);
    assert_eq!(reader.read_answer(), Err(AnswerError::EndOfInput));

    let with_extra = format!("{batch}\n");
    let mut source: &[u8] = with_extra.as_bytes();
    let mut reader = AnswerReader::new(&mut source, &profile);
    for _ in 0..16 {
        reader.read_answer().unwrap();
    }
    assert_eq!(
        reader.read_answer(),
        Err(AnswerError::TotalExceeded {
            limit: DEFAULT_TOTAL_INPUT_BYTES
        })
    );
}

#[test]
fn new_reader_resets_counters_for_a_new_run() {
    let profile = budgets(16, 4, 5);
    let input = b"abc\n";
    let mut first_source: &[u8] = &input[..];
    let mut first = AnswerReader::new(&mut first_source, &profile);
    assert_eq!(first.read_answer().unwrap(), "abc");
    assert_eq!(first.used_bytes(), 4);
    let mut second_source: &[u8] = &input[..];
    let mut second = AnswerReader::new(&mut second_source, &profile);
    assert_eq!(second.used_bytes(), 0);
    assert_eq!(second.read_answer().unwrap(), "abc");
}

#[test]
fn default_answer_profile_accepts_32768_e_acute_with_crlf() {
    let mut input = "é".repeat(32_768).into_bytes();
    input.extend_from_slice(b"\r\n");
    assert_eq!(input.len(), DEFAULT_ANSWER_BYTES + 2);
    let mut source: &[u8] = &input;
    let mut reader = AnswerReader::new(&mut source, &Budgets::default());
    assert_eq!(reader.read_answer().unwrap().len(), DEFAULT_ANSWER_BYTES);
    assert_eq!(reader.used_bytes(), DEFAULT_ANSWER_BYTES + 2);

    let mut over = "é".repeat(32_768).into_bytes();
    over.extend_from_slice(b"a\r\n");
    let mut over_source: &[u8] = &over;
    let mut reader = AnswerReader::new(&mut over_source, &Budgets::default());
    assert_eq!(
        reader.read_answer(),
        Err(AnswerError::TooLong {
            limit: DEFAULT_ANSWER_BYTES
        })
    );
}

#[test]
fn limited_writer_accepts_exact_limit_and_stops_after() {
    let mut out = Vec::new();
    {
        let mut writer = LimitedWriter::new(&mut out, 5);
        writer.write_all(b"12345").unwrap();
        assert!(!writer.reached());
        assert!(writer.write_all(b"x").is_err());
        assert!(writer.reached());
        assert_eq!(writer.limit(), 5);
    }
    assert_eq!(out, b"12345");
}
