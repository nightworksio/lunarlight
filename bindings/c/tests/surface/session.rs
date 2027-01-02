//! The bridge's `session` module, through the C ABI.

use lunarlight_c::session::{
    lunarlight_session_check, lunarlight_session_draw, lunarlight_session_key,
    lunarlight_session_standing,
};

use super::secret::{Answer, Secret, handles, made};
use super::{Failure, called, text};

pub fn draw(random: &[u8]) -> Result<Answer, Failure> {
    made(|out, secrets, failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_session_draw(random.as_ptr(), random.len(), out, secrets, failure) }
    })
}

pub fn key(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_session_key(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn standing(request: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_session_standing(request.as_ptr(), request.len(), out, failure) }
    })
    .map(text)
}

pub fn check(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_session_check(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}
