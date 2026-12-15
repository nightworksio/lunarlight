//! Detecting and reading a bank's export, and its self-check, over the
//! bridge's `statement` module, whose doc writes the options and every
//! answer.

use std::mem::MaybeUninit;

use lunarlight_bridge::statement;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, answered_or_none, bytes,
    called, place, text,
};

/// The format the bytes at `bytes` are in, by its name, without reading the
/// whole file, or the buffer that holds nothing where none reads them.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_statement_detect(
    bytes: *const u8,
    bytes_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `bytes_len` bytes at `bytes`.
        let bytes = unsafe { self::bytes(bytes, bytes_len) }?;
        Ok(answered_or_none(out, statement::detect(bytes)))
    })
}

/// The name of every format, in the order detecting tries them, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_statement_formats(
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, statement::formats()))
    })
}

/// The format the text at `name` names, by the name it has in every
/// language.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_statement_format(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        Ok(answered(out, statement::format(name)?))
    })
}

/// Checks the options the JSON at `options` writes, as reading checks them,
/// without reading a file: `DONE` where they are taken.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_statement_check_options(
    options: *const u8,
    options_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { text(options, options_len) }?;
        statement::check_options(options)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Every statement of the file at `bytes`, read with the options the JSON
/// at `options` writes, and the self-check of each:
/// `{ "format", "statements", "checks" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_statement_read(
    bytes: *const u8,
    bytes_len: usize,
    options: *const u8,
    options_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `bytes_len` bytes at `bytes`.
        let bytes = unsafe { self::bytes(bytes, bytes_len) }?;
        // SAFETY: the caller lends `options_len` bytes at `options`.
        let options = unsafe { text(options, options_len) }?;
        Ok(answered(out, statement::read_statements(bytes, options)?))
    })
}
