//! A message written as a pseudo-localised one, as the crate's `Pseudo`
//! writes it.
//!
//! The options are read where a `Pseudo` is made, so every `Pseudo` holds
//! options a message is written with.
//!
//! Options past their bounds, and a message that would be written too
//! long, are a `PseudoRefused`, an `InvalidArgumentException` of its kind.
//! A message that cannot be read is the `Unreadable` it is where it is
//! parsed.

use std::ops::Range;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_messageformat::{PseudoError, PseudoPreset};

use super::{MF2, syntax};
use crate::failure::{type_error, value_error};

mod refused;
pub use refused::PseudoRefused;
use refused::thrown;

/// How a message is written as a pseudo-localised one: its letters
/// accented, each text lengthened by a share, and the whole in brackets.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Pseudo")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Pseudo(lunarlight_messageformat::Pseudo);

#[php_impl]
impl Pseudo {
    /// The most a text is lengthened by, in 100.
    const MOST_SHARE: i64 = 200;

    /// The longest bracket, in bytes of UTF-8.
    const MOST_BRACKET_BYTES: i64 = 16;

    /// Options of the caller's own: whether letters are accented, the
    /// `share` in 100 each text is lengthened by, and what is written
    /// before and after all a message says.
    ///
    /// # Errors
    ///
    /// A `PseudoRefused` where the share or a bracket is past its bounds.
    pub fn __construct(
        accents: bool,
        share: i64,
        open: &str,
        close: &str,
    ) -> Result<Self, PhpException> {
        // A share that is no whole number the crate holds is past its
        // bound.
        let share = u16::try_from(share).or(Err(PseudoError::ShareOutOfBounds));
        share
            .and_then(|share| lunarlight_messageformat::Pseudo::new(accents, share, open, close))
            .map(Self)
            .map_err(thrown)
    }

    /// The options the preset `name` names: `accented`, `bracketed` or
    /// `expanded`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where there is no such preset.
    pub fn preset(name: &str) -> Result<Self, PhpException> {
        PseudoPreset::named(name)
            .map(|preset| Self(lunarlight_messageformat::Pseudo::preset(preset)))
            .ok_or_else(|| value_error(format!("{name} is no preset")))
    }

    /// `text`, a message in `syntax`, written as a pseudo-localised message
    /// in the same syntax.
    ///
    /// # Errors
    ///
    /// An `Unreadable`, with every error, where the message has one; a
    /// `ValueError` for another syntax; and a `PseudoRefused` where what
    /// would be written is longer than a message that is read.
    #[php(defaults(syntax = MF2))]
    #[php(sensitive(text))]
    pub fn write(&self, text: &str, syntax: &str) -> Result<String, PhpException> {
        self.0.write(text, self::syntax(syntax)?).map_err(thrown)
    }

    /// `text`, a plain message of Laravel, written as a pseudo-localised
    /// one: each segment by itself, and the condition it begins with, the
    /// `|` between two and every `:name` as they are.
    ///
    /// # Errors
    ///
    /// A `PseudoRefused` where the message is, or would be written, longer
    /// than a message that is read.
    #[php(sensitive(text))]
    pub fn laravel(&self, text: &str) -> Result<String, PhpException> {
        self.0.laravel(text).map_err(thrown)
    }

    /// `text`, in a syntax of the caller's own, written as a
    /// pseudo-localised one around the ranges of its bytes to `keep`: each
    /// the first byte and the one after the last, as `preg_match_all` tells
    /// where a placeholder is.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `keep` is no list of pairs of `int`; and a
    /// `PseudoRefused` where a range is out of order, past the end or within
    /// a character, or the text is, or would be written, longer than a
    /// message that is read.
    #[php(sensitive(text))]
    pub fn keeping(&self, text: &str, keep: &ZendHashTable) -> Result<String, PhpException> {
        self.0.keeping(text, &ranges(keep)?).map_err(thrown)
    }

    /// `text`, a message in `syntax`, written as `write` writes it, but for
    /// what of its texts is in the ranges of its bytes to `keep`, as
    /// `keeping` takes them: that is written as it is, with the escapes of
    /// the syntax, and is not lengthened for. A character is in a range by
    /// the byte the source writes it at.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `keep` is no list of pairs of `int`; those of
    /// `write`; and, once the message is read, a `PseudoRefused` where a
    /// range is out of place.
    #[php(defaults(syntax = MF2))]
    #[php(sensitive(text))]
    pub fn write_keeping(
        &self,
        text: &str,
        keep: &ZendHashTable,
        syntax: &str,
    ) -> Result<String, PhpException> {
        let keep = ranges(keep)?;
        self.0
            .write_keeping(text, self::syntax(syntax)?, &keep)
            .map_err(thrown)
    }

    /// `text`, a plain message of Laravel, written as `laravel` writes it,
    /// but for what is in the ranges of its bytes to `keep`, as `keeping`
    /// takes them: that is written as it is, and is not lengthened for.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `keep` is no list of pairs of `int`; and a
    /// `PseudoRefused` where the message is too long, and then where a
    /// range is out of place, or the message would be written too long.
    #[php(sensitive(text))]
    pub fn laravel_keeping(
        &self,
        text: &str,
        keep: &ZendHashTable,
    ) -> Result<String, PhpException> {
        self.0.laravel_keeping(text, &ranges(keep)?).map_err(thrown)
    }
}

/// The ranges `list` holds. A place below zero is written as one past the
/// end of any text, so it is `keep_out_of_place` where the crate looks at
/// the ranges.
///
/// # Errors
///
/// A `TypeError` where `list` is no list of pairs of `int`.
fn ranges(list: &ZendHashTable) -> Result<Vec<Range<usize>>, PhpException> {
    let range = |range: &Zval| {
        let range = range.array().filter(|range| range.len() == 2)?;
        let place = |at| range.get_index(at).and_then(Zval::long);
        Some((place(0)?, place(1)?))
    };
    let ranges = list
        .has_numerical_keys()
        .then(|| list.values().map(range).collect::<Option<Vec<_>>>());
    let ranges = ranges
        .flatten()
        .ok_or_else(|| type_error("a list of pairs of whole numbers was expected"))?;
    let place = |place: i64| usize::try_from(place).unwrap_or(usize::MAX);
    Ok(ranges
        .into_iter()
        .map(|(start, end)| place(start)..place(end))
        .collect())
}
