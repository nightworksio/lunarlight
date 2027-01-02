//! Passkeys on the server, over the bridge's `webauthn` module, whose doc
//! writes every request and answer: a registration and an authentication,
//! each begun with a challenge drawn from random bytes the host hands and
//! finished against the ceremony it began, and a configuration, a
//! credential record and a ceremony read.
//!
//! A configuration, a ceremony, a record and a browser's response each
//! cross as the JSON text the engine reads and writes, which holds no
//! credential: a passkey's private key never leaves the authenticator.

use std::mem::MaybeUninit;

use lunarlight_bridge::webauthn;

use crate::abi::{LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary};

/// Whether the JSON text at `configuration` describes a relying party that
/// can hold: `DONE`, or a failure of the kind of the first setting that
/// cannot.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webauthn_configuration(
    configuration: *const u8,
    configuration_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, read[text(configuration, configuration_len)] => {
        webauthn::configuration(configuration)?;
        Ok(LunarlightStatus::Done)
    })
}

/// The registration the JSON at `request` describes begun, its challenge
/// drawn from the `random_len` bytes at `random`: `{ "options", "ceremony" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webauthn_begin_registration(
    request: *const u8,
    request_len: usize,
    random: *const u8,
    random_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), bytes(random, random_len)] => {
        Ok(answered(
            out,
            webauthn::begin_registration(request, random)?,
        ))
    })
}

/// The authentication the JSON at `request` describes begun, its
/// challenge drawn from the `random_len` bytes at `random`: `{ "options",
/// "ceremony" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webauthn_begin_authentication(
    request: *const u8,
    request_len: usize,
    random: *const u8,
    random_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), bytes(random, random_len)] => {
        Ok(answered(
            out,
            webauthn::begin_authentication(request, random)?,
        ))
    })
}

/// The browser's response to the registration the JSON at `request` names,
/// checked against its ceremony: `{ "record", "user_verified",
/// "extensions" }`, or a failure of the kind of the first check that fails.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webauthn_finish_registration(
    request: *const u8,
    request_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len)] => {
        Ok(answered(out, webauthn::finish_registration(request)?))
    })
}

/// The browser's response to the authentication the JSON at `request`
/// names, checked against its ceremony with the passkey of its record:
/// `{ "record", "user_verified", "counter_regressed", "extensions" }`, the
/// record brought up to date, or a failure of the kind of the first check
/// that fails.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webauthn_finish_authentication(
    request: *const u8,
    request_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len)] => {
        Ok(answered(out, webauthn::finish_authentication(request)?))
    })
}

/// The credential record the JSON text at `json` writes, read and written
/// again as the engine writes it.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webauthn_record(
    json: *const u8,
    json_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(json, json_len)] => {
        Ok(answered(out, webauthn::record(json)?))
    })
}

/// The ceremony the JSON text at `json` writes, read and written again as
/// the engine writes it.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webauthn_ceremony(
    json: *const u8,
    json_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(json, json_len)] => {
        Ok(answered(out, webauthn::ceremony(json)?))
    })
}
