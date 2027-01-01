//! The bridge's `cloudevents` module, through the C ABI.

use lunarlight_c::cloudevents::{
    lunarlight_cloudevents_checked, lunarlight_cloudevents_each, lunarlight_cloudevents_message,
    lunarlight_cloudevents_received,
};

use super::{Failure, called, text};

pub fn received(headers: &str, body: &[u8], limits: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the headers, the body and the limits are lent for the
        // call.
        unsafe {
            lunarlight_cloudevents_received(
                headers.as_ptr(),
                headers.len(),
                body.as_ptr(),
                body.len(),
                limits.as_ptr(),
                limits.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn each(document: &[u8], limits: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the document and the limits are lent for the call.
        unsafe {
            lunarlight_cloudevents_each(
                document.as_ptr(),
                document.len(),
                limits.as_ptr(),
                limits.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn checked(event: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the event is lent for the call.
        unsafe { lunarlight_cloudevents_checked(event.as_ptr(), event.len(), out, failure) }
    })
    .map(text)
}

pub fn message(mode: &str, events: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the mode and the events are lent for the call.
        unsafe {
            lunarlight_cloudevents_message(
                mode.as_ptr(),
                mode.len(),
                events.as_ptr(),
                events.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}
