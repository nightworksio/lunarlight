//! A message, a plain message of Laravel and a text written as
//! pseudo-localised ones, with the options JSON describes, as the module's
//! doc writes them.

use std::ops::Range;

use lunarlight_messageformat::{Pseudo, PseudoError, PseudoPreset};
use serde::Deserialize;

use super::{errors, syntax};
use crate::failure::{Failure, read};
use crate::given::never_null;
use crate::object::read_object;

/// The options of a pseudo-localised message, as JSON describes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PseudoAsked {
    #[serde(default, deserialize_with = "never_null")]
    preset: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    accents: Option<bool>,
    #[serde(default, deserialize_with = "never_null")]
    share: Option<serde_json::Number>,
    #[serde(default, deserialize_with = "never_null")]
    open: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    close: Option<String>,
}

impl PseudoAsked {
    /// The options it asks for: those of a preset, or the caller's own. A
    /// share that is no whole number the engine holds is past its bound.
    fn options(self) -> Result<Pseudo, Failure> {
        match (self.preset, self.accents, self.share, self.open, self.close) {
            (Some(name), None, None, None, None) => PseudoPreset::named(&name)
                .map(Pseudo::preset)
                .ok_or_else(|| Failure::new(Failure::REQUEST, format_args!("{name} is no preset"))),
            (None, Some(accents), Some(share), Some(open), Some(close)) => share
                .as_u64()
                .and_then(|share| u16::try_from(share).ok())
                .ok_or(PseudoError::ShareOutOfBounds)
                .and_then(|share| Pseudo::new(accents, share, &open, &close))
                .map_err(|refused| pseudo_refused(&refused)),
            _ => Err(Failure::new(
                Failure::REQUEST,
                "the options are a preset alone, or accents, share, open and close",
            )),
        }
    }
}

/// Why a message is not written as a pseudo-localised one, with every
/// error of a message that cannot be read under `errors` in its detail.
fn pseudo_refused(refused: &PseudoError) -> Failure {
    Failure::new(refused.kind(), refused)
        .explained_by(refused)
        .said_by(refused)
        .with("errors", errors(refused.errors()))
}

/// The message `text` writes, in `syntax`, written as a pseudo-localised
/// message in the same syntax, as the JSON `options` ask: its text
/// accented, lengthened and in brackets, and all else as it was.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for another syntax, and for options
/// that cannot be read or name no preset; of kind `share_out_of_bounds`,
/// `bracket_too_long` or `bracket_character` for options past their
/// bounds; of the kind of the first error of a message that cannot be
/// read, with every error under `errors` in its detail; and of kind
/// `pseudo_too_long` where what would be written is longer than a message
/// that is read.
pub fn pseudo(text: &str, syntax: &str, options: &str) -> Result<String, Failure> {
    let syntax = self::syntax(syntax)?;
    let options = read_object::<PseudoAsked>(options)?.options()?;
    options
        .write(text, syntax)
        .map_err(|refused| pseudo_refused(&refused))
}

/// The plain message of Laravel `text` writes, written as a
/// pseudo-localised one, as the JSON `options` ask: each segment by itself,
/// and its condition, each `|` and every `:name` as they were. Every text
/// is such a message.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for options that cannot be read or name
/// no preset; of kind `share_out_of_bounds`, `bracket_too_long` or
/// `bracket_character` for options past their bounds; and of kind
/// `pseudo_too_long` where the message is, or would be written, longer than
/// a message that is read.
pub fn pseudo_laravel(text: &str, options: &str) -> Result<String, Failure> {
    let options = read_object::<PseudoAsked>(options)?.options()?;
    options
        .laravel(text)
        .map_err(|refused| pseudo_refused(&refused))
}

/// `text`, in a syntax of the caller's own, written as a pseudo-localised
/// one, as the JSON `options` ask, around the ranges the JSON `keep`
/// writes: each the first of its bytes and the one after its last.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for ranges and options that cannot be
/// read; of the kinds of [`pseudo_laravel`]; and of kind
/// `keep_out_of_place` for a range out of order, past the end of the text
/// or within a character, and for a place that is no whole number.
pub fn pseudo_keeping(text: &str, keep: &str, options: &str) -> Result<String, Failure> {
    let keep = ranges(keep)?;
    let options = read_object::<PseudoAsked>(options)?.options()?;
    options
        .keeping(text, &keep)
        .map_err(|refused| pseudo_refused(&refused))
}

/// The message `text` writes, in `syntax`, written as [`pseudo`] writes
/// it, but for what of its texts is in the ranges the JSON `keep` writes,
/// as [`pseudo_keeping`] reads them: that is written as it is, with the
/// escapes of the syntax, and is not lengthened for. A character is in a
/// range by the byte the source writes it at.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for ranges that cannot be read; of the
/// kinds of [`pseudo`]; and, once the message is read, of kind
/// `keep_out_of_place` as [`pseudo_keeping`] gives it.
pub fn pseudo_write_keeping(
    text: &str,
    syntax: &str,
    keep: &str,
    options: &str,
) -> Result<String, Failure> {
    let keep = ranges(keep)?;
    let syntax = self::syntax(syntax)?;
    let options = read_object::<PseudoAsked>(options)?.options()?;
    options
        .write_keeping(text, syntax, &keep)
        .map_err(|refused| pseudo_refused(&refused))
}

/// The plain message of Laravel `text` writes, written as
/// [`pseudo_laravel`] writes it, but for what is in the ranges the JSON
/// `keep` writes, as [`pseudo_keeping`] reads them: that is written as it
/// is, and is not lengthened for.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for ranges that cannot be read; of the
/// kinds of [`pseudo_laravel`]; and, after the length of the message, of
/// kind `keep_out_of_place` as [`pseudo_keeping`] gives it.
pub fn pseudo_laravel_keeping(text: &str, keep: &str, options: &str) -> Result<String, Failure> {
    let keep = ranges(keep)?;
    let options = read_object::<PseudoAsked>(options)?.options()?;
    options
        .laravel_keeping(text, &keep)
        .map_err(|refused| pseudo_refused(&refused))
}

/// The ranges the JSON `keep` writes, `[[start, end], ...]`. A place that
/// is no whole number of `usize` is past the end of any text, so it is
/// `keep_out_of_place` where the crate looks at the ranges.
fn ranges(keep: &str) -> Result<Vec<Range<usize>>, Failure> {
    let keep: Vec<(serde_json::Number, serde_json::Number)> = read(keep)?;
    let place = |place: &serde_json::Number| {
        let place = place.as_u64().and_then(|place| usize::try_from(place).ok());
        place.unwrap_or(usize::MAX)
    };
    Ok(keep
        .iter()
        .map(|(start, end)| place(start)..place(end))
        .collect())
}
