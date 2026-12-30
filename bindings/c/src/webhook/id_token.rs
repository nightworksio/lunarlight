//! Checking an ID token, or a bearer token, against the rules a caller
//! states, and the token Microsoft's Bot Framework sends with an activity
//! under the framework's rules, in a build with `webhook-id-token`, over
//! the bridge's `webhook` module, whose doc writes the request and every
//! answer. The token, and the values it is held to, are lent as secret
//! handles, which the request names by their places among the handles of
//! `secrets`.

use std::mem::MaybeUninit;

use lunarlight_bridge::webhook::{self, IdToken};

use super::LunarlightVerified;
use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, answered_or_none,
    bytes, called, handed, handle, held, place, secrets, text, told,
};
use crate::secret::LunarlightSecrets;

/// An ID token that was checked. What it says is asked for, and never
/// shown.
pub struct LunarlightIdToken(IdToken, Broken);

handle!(LunarlightIdToken(IdToken));

/// Whether the text at `name` names an algorithm an ID token is checked
/// with, as JWS names it.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_is_token_algorithm(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        Ok(told(out, webhook::is_token_algorithm(name)))
    })
}

/// Checks the ID token the JSON at `request` presents against the rules it
/// states, the token and the values it names among `secrets`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_check_id_token(
    request: *const u8,
    request_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightIdToken>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends the handles `secrets` points to.
        let secrets = unsafe { self::secrets(secrets) }?;
        let token = webhook::check_id_token(request, &secrets)?;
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
pub unsafe extern "C" fn lunarlight_webhook_screen_id_token(
    request: *const u8,
    request_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends the handles `secrets` points to.
        let secrets = unsafe { self::secrets(secrets) }?;
        Ok(answered(out, webhook::screen_id_token(request, &secrets)?))
    })
}

/// Checks the token Microsoft's Bot Framework sent with the delivery the
/// JSON at `request` describes, whose headers' secrets it names among
/// `secrets`, under the rules of its cloud for its bot, with the keys of
/// its set endorsed for its channel.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_check_bot_framework(
    request: *const u8,
    request_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightIdToken>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends the handles `secrets` points to.
        let secrets = unsafe { self::secrets(secrets) }?;
        let token = webhook::check_bot_framework(request, &secrets)?;
        Ok(handed(out, LunarlightIdToken::of(token)))
    })
}

/// The ids of the keys of the Bot Framework's key set at `jwks`, as it
/// publishes them, endorsed for the channel named at `channel`, and of
/// those passed over, as JSON: `{ "endorsed", "passed_over" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_bot_framework_endorsement(
    jwks: *const u8,
    jwks_len: usize,
    channel: *const u8,
    channel_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `jwks_len` bytes at `jwks`.
        let jwks = unsafe { bytes(jwks, jwks_len) }?;
        // SAFETY: the caller lends `channel_len` bytes at `channel`.
        let channel = unsafe { text(channel, channel_len) }?;
        Ok(answered(
            out,
            webhook::bot_framework_endorsement(jwks, channel)?,
        ))
    })
}

/// Checks that the Bot Framework has a cloud named at `name`, `public` or
/// `us_government`: `DONE` where it has, for a host that refuses a bot of
/// another as it is made, and a failure of kind `request` where it has
/// not, in the words a delivery naming it is refused in.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_bot_framework_cloud(
    name: *const u8,
    name_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        webhook::bot_framework_cloud(name)?;
        Ok(LunarlightStatus::Done)
    })
}

/// What it says, as JSON: `{ "issuer", "subject", "proven" }`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_id_token_said(
    token: Option<&LunarlightIdToken>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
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
    called(failure, || {
        let out = place(out)?;
        let token = held(token, "the token")?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        Ok(answered_or_none(out, token.0.claim(name)))
    })
}

/// What was proven, which `lunarlight_verified_once` accepts once.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_id_token_verified(
    token: Option<&LunarlightIdToken>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightVerified>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let verified = held(token, "the token")?.0.verified();
        Ok(handed(out, LunarlightVerified::of(verified)))
    })
}

/// Frees `token`. A null `token` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_id_token_free(token: Option<Box<LunarlightIdToken>>) {
    drop(token);
}
