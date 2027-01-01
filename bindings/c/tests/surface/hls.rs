//! The bridge's `hls` module, through the C ABI.

use lunarlight_c::hls::{
    lunarlight_hls_every, lunarlight_hls_read, lunarlight_hls_rewrite,
    lunarlight_hls_rewrite_every, lunarlight_hls_value,
};

use super::secret::{Secret, handles};
use super::{Failure, called, text};

pub fn read(bytes: &[u8], options: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the bytes, the options and the handles are lent for the
        // call.
        unsafe {
            lunarlight_hls_read(
                bytes.as_ptr(),
                bytes.len(),
                options.as_ptr(),
                options.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn rewrite(
    bytes: &[u8],
    options: &str,
    replace: &str,
    secrets: &[&Secret],
) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the bytes, both texts and the handles are lent for the
        // call.
        unsafe {
            lunarlight_hls_rewrite(
                bytes.as_ptr(),
                bytes.len(),
                options.as_ptr(),
                options.len(),
                replace.as_ptr(),
                replace.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn every(bytes: &[u8], options: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the bytes, the options and the handles are lent for the
        // call.
        unsafe {
            lunarlight_hls_every(
                bytes.as_ptr(),
                bytes.len(),
                options.as_ptr(),
                options.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn rewrite_every(
    bytes: &[u8],
    options: &str,
    replace: &str,
    secrets: &[&Secret],
) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the bytes, both texts and the handles are lent for the
        // call.
        unsafe {
            lunarlight_hls_rewrite_every(
                bytes.as_ptr(),
                bytes.len(),
                options.as_ptr(),
                options.len(),
                replace.as_ptr(),
                replace.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn value(value: &str) -> String {
    let read = called(|out, failure| {
        // SAFETY: the value is lent for the call.
        unsafe { lunarlight_hls_value(value.as_ptr(), value.len(), out, failure) }
    });
    text(read.unwrap())
}
