//! A cookie session's core, over the bridge's `session` module, whose doc
//! writes every request and answer: an id drawn from random bytes the host
//! hands, the key the store keeps it under, where a session stands against
//! its limits, and the check that a request which changes something came
//! from the application's own pages.
//!
//! A cookie's id and a form's tokens are credentials, so each is lent as a
//! handle the request names by its place, and the id a draw makes is
//! handed back as one, in a list beside the answer's JSON.

use std::mem::MaybeUninit;

use lunarlight_bridge::session;

use crate::abi::{LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary};
use crate::secret::{LunarlightSecret, LunarlightSecretList, made};

/// A new session's id drawn from the `random_len` bytes at `random`, of
/// which it takes 32: `{ "id": { "secret": 0 }, "key" }` at `out`, and the
/// id, the one secret it names, in the list at `secrets`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_session_draw(
    random: *const u8,
    random_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    secrets: Option<&mut MaybeUninit<Option<Box<LunarlightSecretList>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out, secrets], read[bytes(random, random_len)] => {
        Ok(made(out, secrets, session::draw(random)?))
    })
}

/// The key the store keeps a session under, of the id the JSON at
/// `request` names among `secrets` or of the key it writes: `{ "key" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_session_key(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        Ok(answered(out, session::key(request, &secrets)?))
    })
}

/// Where the session the JSON at `request` describes stands, and how long
/// its cookie is kept: `{ "standing", "left" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_session_standing(
    request: *const u8,
    request_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len)] => {
        Ok(answered(out, session::standing(request)?))
    })
}

/// Whether the request the JSON at `request` describes may change
/// something, its form tokens among `secrets`: `{ "sent" }`, or a failure
/// of kind `cross_origin` or `form_token` where it is refused.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_session_check(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        Ok(answered(out, session::check(request, &secrets)?))
    })
}
