use js_sys::{JsString, Reflect};
use vilok::budget::{
    Budgets, DEFAULT_ANSWER_BYTES as ANSWER_LIMIT, DEFAULT_SOURCE_BYTES as SOURCE_LIMIT,
    DEFAULT_TOTAL_INPUT_BYTES as TOTAL_LIMIT, validate_source_len,
};
use wasm_bindgen::{JsCast, JsValue};

// Adjustable host profile defaults proposed in the separate budget work.
// These are not ViLok language-wide limits.
const SOURCE_ERROR: &str =
    "This program is larger than 1 MiB. Shorten it and try again. No steps ran.";
const TOTAL_ERROR: &str = "Answers are larger than 1 MiB in total. Use fewer or shorter answers.";
const ANSWER_ERROR: &str = "An answer is larger than 64 KiB. Use a shorter answer.";

pub fn get_text(obj: &JsValue, key: &str) -> JsString {
    Reflect::get(obj, &key.into())
        .ok()
        .filter(JsValue::is_string)
        .map(JsCast::unchecked_into)
        .unwrap_or_else(|| JsString::from(""))
}

// Measure UTF-8 size of the existing host string without allocating a Rust string.
// Reject malformed/unpaired surrogates conservatively as the replacement char's 3 bytes.
fn measure(text: &JsString, max: usize, answer: bool) -> Result<(), &'static str> {
    let failure = if answer { TOTAL_ERROR } else { SOURCE_ERROR };
    if text.length() as usize > max {
        return Err(failure);
    }
    let mut total = 0usize;
    let mut line = 0usize;
    let mut i = 0u32;
    while i < text.length() {
        let unit = text.char_code_at(i) as u32;
        let next = if i + 1 < text.length() {
            text.char_code_at(i + 1) as u32
        } else {
            0
        };
        let bytes = if unit < 0x80 {
            1
        } else if unit < 0x800 {
            2
        } else if (0xd800..=0xdbff).contains(&unit) && (0xdc00..=0xdfff).contains(&next) {
            i += 1;
            4
        } else {
            3
        };
        total += bytes;
        if total > max {
            return Err(failure);
        }
        if answer {
            if unit == 10 {
                line = 0;
            } else if unit == 13 && next == 10 {
                // CR in CRLF is part of delimiter, not answer content.
            } else {
                line += bytes;
                if line > ANSWER_LIMIT {
                    return Err(ANSWER_ERROR);
                }
            }
        }
        i += 1;
    }
    Ok(())
}

pub fn source(text: &JsString) -> Result<String, &'static str> {
    measure(text, SOURCE_LIMIT, false)?;
    let value: String = text.as_string().ok_or(SOURCE_ERROR)?;
    if validate_source_len(value.len(), &Budgets::default()).is_err() {
        return Err(SOURCE_ERROR);
    }
    Ok(value)
}
pub fn answers(text: &JsString) -> Result<String, &'static str> {
    measure(text, TOTAL_LIMIT, true)?;
    let value: String = text.as_string().ok_or(TOTAL_ERROR)?;
    if value.len() > TOTAL_LIMIT {
        return Err(TOTAL_ERROR);
    }
    if value.lines().any(|line| line.len() > ANSWER_LIMIT) {
        return Err(ANSWER_ERROR);
    }
    Ok(value)
}
