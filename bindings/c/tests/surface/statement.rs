//! The bridge's `statement` module, through the C ABI.

use lunarlight_c::statement::{lunarlight_statement_detect, lunarlight_statement_read};

use super::{Failure, called, text, text_or_none};

pub fn detect(bytes: &[u8]) -> Option<String> {
    let detected = called(|out, failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_statement_detect(bytes.as_ptr(), bytes.len(), out, failure) }
    });
    text_or_none(detected.unwrap())
}

pub fn read_statements(bytes: &[u8], options: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_statement_read(
                bytes.as_ptr(),
                bytes.len(),
                options.as_ptr(),
                options.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}
