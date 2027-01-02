//! The bridge's `token` module, through the C ABI.

use lunarlight_c::token::{
    lunarlight_token_code_holds, lunarlight_token_code_kept, lunarlight_token_code_mint,
    lunarlight_token_hash, lunarlight_token_mint, lunarlight_token_random, lunarlight_token_read,
    lunarlight_token_totp_check, lunarlight_token_totp_code,
};

use super::secret::{Answer, Secret, handles, made};
use super::{Failure, called, text};

pub fn mint(request: &str, random: &[u8], secrets: &[&Secret]) -> Result<Answer, Failure> {
    let handles = handles(secrets);
    made(|out, minted, failure| {
        // SAFETY: the request, the bytes and the handles are lent for the
        // call.
        unsafe {
            lunarlight_token_mint(
                request.as_ptr(),
                request.len(),
                random.as_ptr(),
                random.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                minted,
                failure,
            )
        }
    })
}

pub fn random(random: &[u8]) -> Result<Answer, Failure> {
    made(|out, minted, failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_token_random(random.as_ptr(), random.len(), out, minted, failure) }
    })
}

pub fn code_mint(request: &str, random: &[u8], secrets: &[&Secret]) -> Result<Answer, Failure> {
    let handles = handles(secrets);
    made(|out, minted, failure| {
        // SAFETY: the request, the bytes and the handles are lent for the
        // call.
        unsafe {
            lunarlight_token_code_mint(
                request.as_ptr(),
                request.len(),
                random.as_ptr(),
                random.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                minted,
                failure,
            )
        }
    })
}

pub fn totp_code(request: &str, secrets: &[&Secret]) -> Result<Secret, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_token_totp_code(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(Secret::handed)
}

pub fn read_token(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_token_read(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn hash(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_token_hash(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn code_kept(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_token_code_kept(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn code_holds(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_token_code_holds(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn totp_check(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_token_totp_check(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}
