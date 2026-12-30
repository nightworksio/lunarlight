//! Verifying a delivery, described as JSON, with its body as bytes, and
//! accepting it once, over the bridge's `webhook` module, whose doc writes
//! every request and answer.
//!
//! A key the delivery is checked with, and a bearer token a request
//! carries, are lent as secret handles, which the request names by their
//! places, so no credential crosses as text.
//!
//! A verified delivery is accepted once through the question loop:
//! `lunarlight_verified_once` answers `ASKS` with a task where it asks the
//! host's store whether it has seen the delivery, and
//! `lunarlight_task_answer` takes the task on; `lunarlight_verified_release`
//! asks the store, as a question too, to forget one whose handling failed.
//! An ID token is checked in a build with `webhook-id-token`, and a
//! delivery signed in a build with `webhook-sign`, in [`id_token`] and
//! [`sign`].

#[cfg(feature = "webhook-id-token")]
pub mod id_token;
#[cfg(feature = "webhook-sign")]
pub mod sign;

use std::mem::MaybeUninit;

use lunarlight_bridge::webhook::{self, Verified};

use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, bytes, called, handed,
    handle, held, place, refused, secrets, text,
};
use crate::secret::LunarlightSecrets;
use crate::task::{self, LunarlightTask};

/// A delivery that is its vendor's.
pub struct LunarlightVerified(pub(crate) Verified, Broken);

handle!(LunarlightVerified(Verified));

/// The names of the vendors in the catalogue, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_webhook_vendors(
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, webhook::vendors()))
    })
}

/// Verifies the delivery the JSON at `request` describes, whose body is the
/// bytes at `body`, with the keys and the headers' secrets it names among
/// `secrets`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_verify(
    request: *const u8,
    request_len: usize,
    body: *const u8,
    body_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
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
        let verified = webhook::verify(request, body, &secrets)?;
        Ok(handed(out, LunarlightVerified::of(verified)))
    })
}

/// Verifies the token pushed with the delivery the JSON at `request`
/// describes, whose headers' secrets it names among `secrets`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_verify_token(
    request: *const u8,
    request_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends the handles `secrets` points to.
        let secrets = unsafe { self::secrets(secrets) }?;
        let verified = webhook::verify_token(request, &secrets)?;
        Ok(handed(out, LunarlightVerified::of(verified)))
    })
}

/// Checks the issuer's keys at `jwks`, as they are published: `DONE` where
/// a token can be read with them.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_check_jwks(
    jwks: *const u8,
    jwks_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `jwks_len` bytes at `jwks`.
        let jwks = unsafe { bytes(jwks, jwks_len) }?;
        webhook::check_jwks(jwks)?;
        Ok(LunarlightStatus::Done)
    })
}

/// What was proven, as JSON: `{ "scheme", "proof", "id", "until" }`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_verified_proven(
    verified: Option<&LunarlightVerified>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(verified, "the delivery")?.0.proven()))
    })
}

/// Accepts the delivery unless the host's store was told of it before,
/// which the store is asked as a question: `DONE` with what was proven
/// written to `out` as JSON, `{ "scheme", "proof", "id", "until" }`, or
/// `ASKS` with the task that waits for the store written to `task`. It is
/// remembered until the instant in RFC 3339 at `until`. The delivery is
/// lent and not given: `verified` is still the host's after, and is the
/// delivery accepted.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_verified_once(
    verified: Option<&LunarlightVerified>,
    until: *const u8,
    until_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let task = place(task)?;
        let verified = held(verified, "the delivery")?;
        // SAFETY: the caller lends `until_len` bytes at `until`.
        let until = unsafe { text(until, until_len) }?;
        task::stepped(out, task, || {
            verified.0.once(until).map(|kept| kept.proven())
        })
    })
}

/// Forgets the delivery in the host's store, which `lunarlight_verified_once`
/// remembered, so that its sender's next attempt is accepted, which the
/// store is asked as a question: `DONE` with JSON `null` written to `out`
/// once it is forgotten, or `ASKS` with the task that waits for the store
/// written to `task`. A delivery that names no id was never remembered,
/// and is `DONE` with nothing asked. The delivery is lent and not given.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_verified_release(
    verified: Option<&LunarlightVerified>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let task = place(task)?;
        let verified = held(verified, "the delivery")?;
        task::stepped(out, task, || {
            verified.0.release().map(|()| "null".to_owned())
        })
    })
}

/// Frees `verified`. A null `verified` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_verified_free(verified: Option<Box<LunarlightVerified>>) {
    drop(verified);
}

/// The refusal of the kind named at `kind` about what the JSON at `about`
/// describes, `{ "what", "timing" }`, as the engine tells it, written into
/// `refusal`, for a host that makes one itself.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_refused(
    kind: *const u8,
    kind_len: usize,
    about: *const u8,
    about_len: usize,
    refusal: Option<&mut MaybeUninit<LunarlightFailure>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `kind_len` bytes at `kind` and `about_len`
    // at `about`, as `refused` asks.
    unsafe {
        refused(
            (kind, kind_len),
            (about, about_len),
            refusal,
            failure,
            webhook::refused,
        )
    }
}

/// What a refusal says of the time the text at `name` names, where it is
/// not accepted: `is not valid yet` of `not_yet`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_timing(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        Ok(answered(out, webhook::timing(name)?))
    })
}
