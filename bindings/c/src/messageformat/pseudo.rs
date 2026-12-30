//! A message, a plain message of Laravel and a text around what it has to
//! keep written as pseudo-localised ones, and a message of either around
//! what its caller found in it, over the bridge's `messageformat` module,
//! whose doc writes the options.

use std::mem::MaybeUninit;

use lunarlight_bridge::messageformat;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, called, place, text,
};

/// The message the text at `text` writes, in the syntax named at `syntax`,
/// written as a pseudo-localised message in the same syntax, as the JSON at
/// `options` asks: a preset by its name, or accents, share, open and close.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_pseudo(
    text: *const u8,
    text_len: usize,
    syntax: *const u8,
    syntax_len: usize,
    options: *const u8,
    options_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `syntax_len` bytes at `syntax`.
        let syntax = unsafe { self::text(syntax, syntax_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { self::text(options, options_len) }?;
        Ok(answered(out, messageformat::pseudo(text, syntax, options)?))
    })
}

/// The plain message of Laravel the text at `text` writes, written as a
/// pseudo-localised one, as the JSON at `options` asks: a preset by its
/// name, or accents, share, open and close.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_pseudo_laravel(
    text: *const u8,
    text_len: usize,
    options: *const u8,
    options_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { self::text(options, options_len) }?;
        Ok(answered(out, messageformat::pseudo_laravel(text, options)?))
    })
}

/// The text at `text`, in a syntax of the caller's own, written as a
/// pseudo-localised one around the ranges of its bytes the JSON at `keep`
/// writes, as `[[6, 14]]`, as the JSON at `options` asks: a preset by its
/// name, or accents, share, open and close.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_pseudo_keeping(
    text: *const u8,
    text_len: usize,
    keep: *const u8,
    keep_len: usize,
    options: *const u8,
    options_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `keep_len` bytes at `keep`.
        let keep = unsafe { self::text(keep, keep_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { self::text(options, options_len) }?;
        let written = messageformat::pseudo_keeping(text, keep, options)?;
        Ok(answered(out, written))
    })
}

/// The message the text at `text` writes, in the syntax named at `syntax`,
/// written as `lunarlight_messageformat_pseudo` writes it, but for what of
/// its texts is in the ranges of its bytes the JSON at `keep` writes, as
/// `[[3, 8]]`: that is written as it is, with the escapes of the syntax.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_pseudo_write_keeping(
    text: *const u8,
    text_len: usize,
    syntax: *const u8,
    syntax_len: usize,
    keep: *const u8,
    keep_len: usize,
    options: *const u8,
    options_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `syntax_len` bytes at `syntax`.
        let syntax = unsafe { self::text(syntax, syntax_len) }?;
        // SAFETY: the caller lends `keep_len` bytes at `keep`.
        let keep = unsafe { self::text(keep, keep_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { self::text(options, options_len) }?;
        let written = messageformat::pseudo_write_keeping(text, syntax, keep, options)?;
        Ok(answered(out, written))
    })
}

/// The plain message of Laravel the text at `text` writes, written as
/// `lunarlight_messageformat_pseudo_laravel` writes it, but for what is in
/// the ranges of its bytes the JSON at `keep` writes, as `[[3, 5]]`: that
/// is written as it is.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_messageformat_pseudo_laravel_keeping(
    text: *const u8,
    text_len: usize,
    keep: *const u8,
    keep_len: usize,
    options: *const u8,
    options_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `keep_len` bytes at `keep`.
        let keep = unsafe { self::text(keep, keep_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { self::text(options, options_len) }?;
        let written = messageformat::pseudo_laravel_keeping(text, keep, options)?;
        Ok(answered(out, written))
    })
}
