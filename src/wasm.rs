use std::cell::RefCell;
use std::slice;

use crate::budget::{self, Budgets};
use crate::engine;
use crate::web::{content, highlight, play};
/// Largest single buffer `vilok_alloc` will reserve for the worker.
const MAX_ALLOC_BYTES: usize = {
    let source = budget::DEFAULT_SOURCE_BYTES;
    let total = budget::DEFAULT_TOTAL_INPUT_BYTES;
    if source > total { source } else { total }
};

thread_local! {
    static OUTPUT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static MESSAGE_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static RESULT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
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

fn set_result(text: String) {
    RESULT_BUF.with(|b| *b.borrow_mut() = text.into_bytes());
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

#[unsafe(no_mangle)]
pub extern "C" fn vilok_result_ptr() -> *const u8 {
    RESULT_BUF.with(|b| b.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn vilok_result_len() -> usize {
    RESULT_BUF.with(|b| b.borrow().len())
}

/// Return the playground lessons, examples, and AI prompt as a JSON string.
#[unsafe(no_mangle)]
pub extern "C" fn vilok_playground_json() -> i32 {
    set_result(content::playground_json());
    0
}

/// Return syntax-highlighting tokens for one line as `[kind, text]` JSON pairs.
#[unsafe(no_mangle)]
pub extern "C" fn vilok_tokenize_line(ptr: *const u8, len: usize) -> i32 {
    match read_bytes(ptr, len)
        .and_then(|bytes| std::str::from_utf8(bytes).map_err(|_| "Invalid UTF-8".into()))
    {
        Ok(line) => {
            set_result(highlight::tokenize_line_json(line));
            0
        }
        Err(_) => {
            set_result("[]".into());
            1
        }
    }
}

/// Return 1 when pressing Enter after this line should add one indentation step.
#[unsafe(no_mangle)]
pub extern "C" fn vilok_should_indent(ptr: *const u8, len: usize) -> i32 {
    match read_bytes(ptr, len)
        .and_then(|bytes| std::str::from_utf8(bytes).map_err(|_| "Invalid UTF-8".into()))
    {
        Ok(line) => i32::from(content::should_indent_after(line)),
        Err(_) => 0,
    }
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
    let result = play::run_checked(&program, input, play::PLAYGROUND_OUTPUT_LIMIT, &budgets);
    set_buffers(result.output, result.message);
    if result.ok { 0 } else { 1 }
}
