//! Short signed tokens and one-time codes, over the bridge's `token`
//! module, whose doc writes every request and answer: a token minted and
//! read under a ring of keys, a token of random bytes alone and its hash,
//! one-time codes minted and held to their kept form, and TOTP codes.
//!
//! Every key, token and code is a credential, so each is lent as a handle
//! the request names by its place, and one a call makes is handed back as
//! one: in a list beside the answer's JSON, which names it by its place, or
//! as a handle alone where it is the whole answer.

use std::mem::MaybeUninit;

use lunarlight_bridge::token;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary, handed,
};
use crate::secret::{LunarlightSecret, LunarlightSecretList, made};

/// The token the JSON at `request` asks for, signed with the key it names
/// among `secrets`, its `jti` drawn from the `random_len` bytes at
/// `random`: `{ "token": { "secret": 0 }, "hash", "issued", "expires" }` at
/// `out`, and the token in the list at `minted`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_mint(
    request: *const u8,
    request_len: usize,
    random: *const u8,
    random_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    minted: Option<&mut MaybeUninit<Option<Box<LunarlightSecretList>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out, minted], read[text(request, request_len), bytes(random, random_len), secrets(secrets, secrets_len)] => {
        Ok(made(out, minted, token::mint(request, random, &secrets)?))
    })
}

/// The claims of the token the JSON at `request` presents among `secrets`,
/// read under the keys it names: `{ "key_id", "purpose", "issued",
/// "expires", "subject", "issuer", "hash", "until" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_read(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        Ok(answered(out, token::read_token(request, &secrets)?))
    })
}

/// A token of the `random_len` bytes at `random` alone, of which it takes
/// 32: `{ "token": { "secret": 0 }, "hash" }` at `out`, and the token in
/// the list at `minted`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_random(
    random: *const u8,
    random_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    minted: Option<&mut MaybeUninit<Option<Box<LunarlightSecretList>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out, minted], read[bytes(random, random_len)] => {
        Ok(made(out, minted, token::random(random)?))
    })
}

/// The hash of the token the JSON at `request` names among `secrets`, as a
/// JSON text, or, where it names a kept hash as `written`, or its digits
/// alone as `hex`, whether the token is the one it is of, as JSON's `true`
/// or `false`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_hash(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        Ok(answered(out, token::hash(request, &secrets)?))
    })
}

/// A one-time code minted as the JSON at `request` asks, under the key it
/// names among `secrets`, drawn from the `random_len` bytes at `random`:
/// `{ "code": { "secret": 0 }, "kept" }` at `out`, and the code in the list
/// at `minted`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_code_mint(
    request: *const u8,
    request_len: usize,
    random: *const u8,
    random_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    minted: Option<&mut MaybeUninit<Option<Box<LunarlightSecretList>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out, minted], read[text(request, request_len), bytes(random, random_len), secrets(secrets, secrets_len)] => {
        Ok(made(
            out,
            minted,
            token::code_mint(request, random, &secrets)?,
        ))
    })
}

/// The kept form of the code the JSON at `request` names among `secrets`,
/// as a JSON text.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_code_kept(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        Ok(answered(out, token::code_kept(request, &secrets)?))
    })
}

/// Whether the code the JSON at `request` presents among `secrets` is the
/// one kept, as JSON's `true` or `false`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_code_holds(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        Ok(answered(out, token::code_holds(request, &secrets)?))
    })
}

/// The TOTP code of the step the JSON at `request` names, of the secret it
/// names among `secrets`, as a handle the host frees: the code is a
/// credential, and the whole answer.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_totp_code(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecret>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        let code = token::totp_code(request, &secrets)?;
        Ok(handed(out, LunarlightSecret::of(code)))
    })
}

/// The step the TOTP code the JSON at `request` presents among `secrets`
/// holds at, or JSON's `null` where it holds at none.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_token_totp_check(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        Ok(answered(out, token::totp_check(request, &secrets)?))
    })
}
