//! Byte ranges, over the bridge's `http` module, whose doc writes every
//! request and answer: a `Range` written and read, a `Content-Range` read,
//! how a server answers a range, and what came back held to what was asked.

use std::mem::MaybeUninit;

use lunarlight_bridge::http;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, called, place, text,
};

/// The value of a `Range` that asks for the ranges the JSON list at `ranges`
/// writes, each `{ "first", "last" }`, `{ "first" }` or `{ "suffix" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_http_write_range(
    ranges: *const u8,
    ranges_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `ranges_len` bytes at `ranges`.
        let ranges = unsafe { text(ranges, ranges_len) }?;
        Ok(answered(out, http::write_range(ranges)?))
    })
}

/// The value of a `Range` at `field`, read: `{ "ranges", "written" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_http_read_range(
    field: *const u8,
    field_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `field_len` bytes at `field`.
        let field = unsafe { text(field, field_len) }?;
        Ok(answered(out, http::read_range(field)?))
    })
}

/// The value of a `Content-Range` at `field`, read: `{ "first", "last",
/// "complete", "written" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_http_read_content_range(
    field: *const u8,
    field_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `field_len` bytes at `field`.
        let field = unsafe { text(field, field_len) }?;
        Ok(answered(out, http::read_content_range(field)?))
    })
}

/// How a server answers the request the JSON at `request` writes, `{ "method",
/// "headers", "length" }`: `{ "status", "content_range", "part" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_http_answer_range(
    request: *const u8,
    request_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        Ok(answered(out, http::answer_range(request)?))
    })
}

/// Holds what came back, which the JSON at `came` writes, `{ "asked",
/// "status", "headers" }`, to what was asked: `"whole"`, or the
/// `Content-Range` of the part, and otherwise a failure of the answer's kind.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_http_received_range(
    came: *const u8,
    came_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `came_len` bytes at `came`.
        let came = unsafe { text(came, came_len) }?;
        Ok(answered(out, http::received_range(came)?))
    })
}
