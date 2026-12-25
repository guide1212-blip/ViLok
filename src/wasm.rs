use std::cell::RefCell;
use std::io::{self, Cursor, Write};
use std::slice;

use crate::budget::{self, Budgets};
use crate::engine;

/// Browser-side cap to prevent excessive output from overwhelming the UI.
/// This is a playground safeguard and does not change ViLok language limits.
const MAX_OUTPUT_BYTES: usize = 256 * 1024;
/// Largest single buffer `vilok_alloc` will reserve for the worker.
const MAX_ALLOC_BYTES: usize = {
    let source = budget::DEFAULT_SOURCE_BYTES;
    let total = budget::DEFAULT_TOTAL_INPUT_BYTES;
    if source > total { source } else { total }
};

thread_local! {
    static OUTPUT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static MESSAGE_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

struct CappedWriter {
    buf: Vec<u8>,
    truncated: bool,
}

impl Write for CappedWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let remaining = MAX_OUTPUT_BYTES.saturating_sub(self.buf.len());
        if remaining == 0 {
            self.truncated = true;
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "Browser output limit reached.",
            ));
        }
        let take = data.len().min(remaining);
        self.buf.extend_from_slice(&data[..take]);
        if take < data.len() {
            self.truncated = true;
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "Browser output limit reached.",
            ));
        }
        Ok(take)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn read_bytes<'a>(ptr: *const u8, len: usize) -> Result<&'a [u8], String> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err("Internal playground error: null input buffer.".into());
    }
    // The worker keeps the allocated buffer alive for the whole call and
    // nothing in the engine allocates through `vilok_alloc`.
    Ok(unsafe { slice::from_raw_parts(ptr, len) })
}

fn set_buffers(output: Vec<u8>, message: String) {
    OUTPUT_BUF.with(|b| *b.borrow_mut() = output);
    MESSAGE_BUF.with(|b| *b.borrow_mut() = message.into_bytes());
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_alloc(len: usize) -> *mut u8 {
    if len > MAX_ALLOC_BYTES {
        return std::ptr::null_mut();
    }
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr` must have been allocated by `vilok_alloc` with the same `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vilok_dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        unsafe {
            drop(Vec::from_raw_parts(ptr, 0, len));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_source_limit() -> usize {
    Budgets::default().source_bytes
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_answer_limit() -> usize {
    Budgets::default().answer_bytes
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_total_input_limit() -> usize {
    Budgets::default().total_input_bytes
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_output_ptr() -> *const u8 {
    OUTPUT_BUF.with(|b| b.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_output_len() -> usize {
    OUTPUT_BUF.with(|b| b.borrow().len())
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_message_ptr() -> *const u8 {
    MESSAGE_BUF.with(|b| b.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_message_len() -> usize {
    MESSAGE_BUF.with(|b| b.borrow().len())
}

/// Validates a ViLok program without executing any steps or reading answers.
/// Returns `0` on success, `1` on error.
#[unsafe(no_mangle)]
pub extern "C" fn vilok_check(src_ptr: *const u8, src_len: usize) -> i32 {
    let budgets = Budgets::default();
    if src_len > budgets.source_bytes {
        set_buffers(
            Vec::new(),
            budget::validate_source_len(src_len, &budgets).unwrap_err(),
        );
        return 1;
    }
    let bytes = match read_bytes(src_ptr, src_len) {
        Ok(bytes) => bytes,
        Err(msg) => {
            set_buffers(Vec::new(), msg);
            return 1;
        }
    };
    let source = match std::str::from_utf8(bytes) {
        Ok(source) => source,
        Err(_) => {
            set_buffers(
                Vec::new(),
                "This program is not valid UTF-8 text. Save it as UTF-8 and try again. No steps ran."
                    .into(),
            );
            return 1;
        }
    };
    match engine::check_with_budgets(source, &budgets) {
        Ok(_) => {
            set_buffers(Vec::new(), "Check passed. No steps ran.".into());
            0
        }
        Err(msg) => {
            set_buffers(Vec::new(), msg);
            1
        }
    }
}

/// Checks and executes a ViLok program using predefined UTF-8 input lines.
/// Returns `0` on success, `1` on error.
#[unsafe(no_mangle)]
pub extern "C" fn vilok_run(
    src_ptr: *const u8,
    src_len: usize,
    in_ptr: *const u8,
    in_len: usize,
) -> i32 {
    let budgets = Budgets::default();
    if src_len > budgets.source_bytes {
        set_buffers(
            Vec::new(),
            budget::validate_source_len(src_len, &budgets).unwrap_err(),
        );
        return 1;
    }
    let src_bytes = match read_bytes(src_ptr, src_len) {
        Ok(bytes) => bytes,
        Err(msg) => {
            set_buffers(Vec::new(), msg);
            return 1;
        }
    };
    let source = match std::str::from_utf8(src_bytes) {
        Ok(source) => source,
        Err(_) => {
            set_buffers(
                Vec::new(),
                "This program is not valid UTF-8 text. Save it as UTF-8 and try again. No steps ran."
                    .into(),
            );
            return 1;
        }
    };
    let program = match engine::check_with_budgets(source, &budgets) {
        Ok(program) => program,
        Err(msg) => {
            set_buffers(Vec::new(), msg);
            return 1;
        }
    };
    if in_len > budgets.total_input_bytes {
        set_buffers(
            Vec::new(),
            format!(
                "Answers are larger than {} in total. Use fewer or shorter answers.",
                budget::format_bytes(budgets.total_input_bytes)
            ),
        );
        return 1;
    }
    let input = match read_bytes(in_ptr, in_len) {
        Ok(bytes) => bytes,
        Err(msg) => {
            set_buffers(Vec::new(), msg);
            return 1;
        }
    };
    let mut writer = CappedWriter {
        buf: Vec::new(),
        truncated: false,
    };
    // Borrow the answer bytes in WebAssembly memory directly; no second copy.
    let mut reader = Cursor::new(input);
    match program.run_with_budgets(&mut reader, &mut writer, &budgets) {
        Ok(()) => {
            set_buffers(writer.buf, String::new());
            0
        }
        Err(msg) => {
            let final_msg = if writer.truncated {
                "Browser output limit reached (256 KB). Try fewer repeats or shorter output.".into()
            } else {
                msg
            };
            set_buffers(writer.buf, final_msg);
            1
        }
    }
}
