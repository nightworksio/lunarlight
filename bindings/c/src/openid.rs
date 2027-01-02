//! Checking an ID token, or a bearer token, against the rules a caller
//! states, over the bridge's `openid` module, whose doc writes the request
//! and every answer. The token, and the values it is held to, are lent as
//! secret handles, which the request names by their places among the
//! handles of `secrets`.
//!
//! A token that was checked is a `LunarlightIdToken`: what it says, a claim
//! by its name, its id and the instant until which it is accepted, which a
//! host that takes a token once keeps; in a build with `webhook-id-token`,
//! the delivery `lunarlight_verified_once` takes once.

use std::mem::MaybeUninit;

use lunarlight_bridge::openid::{self, IdToken};

#[cfg(feature = "webhook-id-token")]
use crate::webhook::LunarlightVerified;

use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, answered_or_none,
    boundary, handed, handle, held, refused, told,
};
use crate::secret::LunarlightSecret;

/// An ID token that was checked. What it says is asked for, and never
/// shown.
pub struct LunarlightIdToken(pub(crate) IdToken, Broken);

handle!(LunarlightIdToken(IdToken));

/// Whether the text at `name` names an algorithm an ID token is checked
/// with, as JWS names it.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_openid_is_algorithm(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(name, name_len)] => {
        Ok(told(out, openid::is_algorithm(name)))
    })
}

/// Checks the ID token the JSON at `request` presents against the rules it
/// states, the token and the values it names among `secrets`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_openid_check(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightIdToken>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        let token = openid::check(request, &secrets)?;
        Ok(handed(out, LunarlightIdToken::of(token)))
    })
}

/// The ID token the JSON at `request` presents held to the rules it states
/// with no key, the token and the values it names among `secrets`:
/// `{ "issuer", "key_id" }`, as JSON. Nothing is proven.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_openid_screen(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        Ok(answered(out, openid::screen(request, &secrets)?))
    })
}

/// The refusal of the kind named at `kind` about what the JSON at `about`
/// describes, `{ "what", "timing" }`, as the engine tells it, written into
/// `refusal`, for a host that makes one itself.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_openid_refused(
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
            openid::refused,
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
pub unsafe extern "C" fn lunarlight_openid_timing(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(name, name_len)] => {
        Ok(answered(out, openid::timing(name)?))
    })
}

/// What it says, as JSON: `{ "issuer", "subject" }`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_id_token_said(
    token: Option<&LunarlightIdToken>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        Ok(answered(out, held(token, "the token")?.0.said()))
    })
}

/// Its claim named at `name` as text, where it carries one a pattern reads,
/// or the buffer that holds nothing.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_id_token_claim(
    token: Option<&LunarlightIdToken>,
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[token "the token"], read[text(name, name_len)] => {
        Ok(answered_or_none(out, token.0.claim(name)))
    })
}

/// Which token it is, `openid:` and the SHA-256 of what it signs in hex,
/// which a host that takes a token once keeps.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_id_token_id(
    token: Option<&LunarlightIdToken>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        Ok(answered(out, held(token, "the token")?.0.id()))
    })
}

/// The instant it stops being accepted, in milliseconds after the Unix epoch:
/// a host that takes it once keeps its id until then.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_id_token_until(
    token: Option<&LunarlightIdToken>,
    out: Option<&mut MaybeUninit<i64>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        let until = held(token, "the token")?.0.until();
        Ok(told(out, until.milliseconds()))
    })
}

/// The token as a delivery, which `lunarlight_verified_once` accepts once.
#[cfg(feature = "webhook-id-token")]
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_id_token_verified(
    token: Option<&LunarlightIdToken>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        let verified = held(token, "the token")?.0.verified();
        Ok(handed(out, LunarlightVerified::of(verified)))
    })
}

/// Frees `_token`. A null `_token` is nothing to free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_id_token_free(_token: Option<Box<LunarlightIdToken>>) {}
