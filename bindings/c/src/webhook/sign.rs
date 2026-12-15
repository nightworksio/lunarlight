//! Signing a delivery as its vendor would, in a build with `webhook-sign`,
//! over the bridge's `webhook` module, whose doc writes the request and the
//! answer. The key a delivery is signed with is lent as a secret handle,
//! which the request names by its place among the handles of `secrets`.

use std::mem::MaybeUninit;
use std::ptr;

use lunarlight_bridge::webhook;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, bytes, called, place, refused,
    secrets, text,
};
use crate::secret::LunarlightSecrets;

/// The headers that sign the delivery the JSON at `request` describes,
/// whose body is the bytes at `body`, with the key it names among
/// `secrets`, as a JSON list of `[name, value]`.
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
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends `body_len` bytes at `body`.
        let body = unsafe { bytes(body, body_len) }?;
        // SAFETY: the caller lends the handles `secrets` points to.
        let secrets = unsafe { self::secrets(secrets) }?;
        Ok(answered(out, webhook::sign(request, body, &secrets)?))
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
