//! Signing a delivery as its vendor would, in a build with `webhook-sign`,
//! over the bridge's `webhook` module, whose doc writes the request and the
//! answer.

use std::mem::MaybeUninit;
use std::ptr;

use lunarlight_bridge::webhook;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, bytes, called, refused, text,
};

/// The headers that sign the delivery the JSON at `request` describes,
/// whose body is the bytes at `body`, as a JSON list of `[name, value]`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_sign(
    request: *const u8,
    request_len: usize,
    body: *const u8,
    body_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends `body_len` bytes at `body`.
        let body = unsafe { bytes(body, body_len) }?;
        answered(out, webhook::sign(request, body)?)
    })
}

/// The refusal to sign of the kind named at `kind`, as the engine tells it,
/// written into `refusal`, for a host that makes one itself.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_refused_to_sign(
    kind: *const u8,
    kind_len: usize,
    refusal: Option<&mut MaybeUninit<LunarlightFailure>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `kind_len` bytes at `kind`, as `refused`
    // asks; the refusal to sign is about nothing more, so it is lent none.
    unsafe {
        refused(
            (kind, kind_len),
            (ptr::null(), 0),
            refusal,
            failure,
            |kind, _| webhook::refused_to_sign(kind),
        )
    }
}
