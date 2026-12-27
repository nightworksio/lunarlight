//! The bridge's `http` module, through the C ABI.

use lunarlight_c::http::{
    lunarlight_http_answer_range, lunarlight_http_read_content_range, lunarlight_http_read_range,
    lunarlight_http_received_range, lunarlight_http_write_range,
};

use super::{Failure, called, text};

pub fn write_range(ranges: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_http_write_range(ranges.as_ptr(), ranges.len(), out, failure) }
    })
    .map(text)
}

pub fn read_range(field: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_http_read_range(field.as_ptr(), field.len(), out, failure) }
    })
    .map(text)
}

pub fn read_content_range(field: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_http_read_content_range(field.as_ptr(), field.len(), out, failure) }
    })
    .map(text)
}

pub fn answer_range(request: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_http_answer_range(request.as_ptr(), request.len(), out, failure) }
    })
    .map(text)
}

pub fn received_range(came: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_http_received_range(came.as_ptr(), came.len(), out, failure) }
    })
    .map(text)
}
