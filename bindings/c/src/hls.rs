//! HLS playlists, over the bridge's `hls` module, whose doc writes what one
//! is read with and every answer. The address a playlist was fetched from,
//! and those it is rewritten with, name each secret they carry by its place
//! among the handles that are lent beside them.

use std::mem::MaybeUninit;

use lunarlight_bridge::hls;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary, secrets, text,
};
use crate::secret::LunarlightSecret;

/// The playlist the bytes at `bytes` are, read with what the JSON at
/// `options` writes: `{ "kind", "version", "tags", "addresses", "skipped",
/// "variables" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_hls_read(
    bytes: *const u8,
    bytes_len: usize,
    options: *const u8,
    options_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        // SAFETY: the caller lends `bytes_len` bytes at `bytes`.
        let bytes = unsafe { crate::abi::bytes(bytes, bytes_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { text(options, options_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets, secrets_len) }?;
        Ok(answered(out, hls::read(bytes, options, &secrets)?))
    })
}

/// The same playlist written again, with every byte but its addresses as it
/// was: the JSON list at `replace` has an entry for each address reading
/// answers, in their order, null for one that is kept.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_hls_rewrite(
    bytes: *const u8,
    bytes_len: usize,
    options: *const u8,
    options_len: usize,
    replace: *const u8,
    replace_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        // SAFETY: the caller lends `bytes_len` bytes at `bytes`.
        let bytes = unsafe { crate::abi::bytes(bytes, bytes_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { text(options, options_len) }?;
        // SAFETY: the caller lends `replace_len` bytes at `replace`.
        let replace = unsafe { text(replace, replace_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets, secrets_len) }?;
        Ok(answered(
            out,
            hls::rewrite(bytes, options, replace, &secrets)?,
        ))
    })
}

/// Every address a player might find in the bytes at `bytes`, whether or not
/// they are a playlist, read with what the JSON at `options` writes: a JSON
/// list of them, each as reading a playlist answers one.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_hls_every(
    bytes: *const u8,
    bytes_len: usize,
    options: *const u8,
    options_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        // SAFETY: the caller lends `bytes_len` bytes at `bytes`.
        let bytes = unsafe { crate::abi::bytes(bytes, bytes_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { text(options, options_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets, secrets_len) }?;
        Ok(answered(out, hls::every(bytes, options, &secrets)?))
    })
}

/// The same text written again, with every byte but those addresses as it
/// was: the JSON list at `replace` has an entry for each, in their order,
/// null for one that is kept.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_hls_rewrite_every(
    bytes: *const u8,
    bytes_len: usize,
    options: *const u8,
    options_len: usize,
    replace: *const u8,
    replace_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        // SAFETY: the caller lends `bytes_len` bytes at `bytes`.
        let bytes = unsafe { crate::abi::bytes(bytes, bytes_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { text(options, options_len) }?;
        // SAFETY: the caller lends `replace_len` bytes at `replace`.
        let replace = unsafe { text(replace, replace_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets, secrets_len) }?;
        Ok(answered(
            out,
            hls::rewrite_every(bytes, options, replace, &secrets)?,
        ))
    })
}

/// The attribute's value the text at `value` writes, by each type it reads
/// as, or JSON's null where it is none.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_hls_value(
    value: *const u8,
    value_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(value, value_len)] => {
        Ok(answered(out, hls::value(value)))
    })
}
