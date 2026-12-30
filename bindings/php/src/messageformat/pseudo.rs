//! A message written as a pseudo-localised one, over the bridge's
//! `messageformat::pseudo`.
//!
//! The options are read where a `Pseudo` is made, by writing the empty
//! message with them, so every `Pseudo` holds options a message is
//! written with.
//!
//! Options past their bounds, and a message that would be written too
//! long, are a `PseudoRefused`, an `InvalidArgumentException` of its kind.
//! A message that cannot be read is the `Unreadable` it is where it is
//! parsed.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::messageformat as bridge;
use serde_json::{Value as Json, json};

use super::{MF2, unreadable};
use crate::entries::invalid_argument_exception;
use crate::explanation::Explanation;
use crate::failure::type_error;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// Options past their bounds, a message that would be written too long, or
/// a range to keep out of its place.
/// Its message says why. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\PseudoRefused")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct PseudoRefused {
    kind: &'static str,
    explanation: Explanation,
}

#[php_impl]
impl PseudoRefused {
    /// The name the refusal has in every language: `share_out_of_bounds`,
    /// `bracket_too_long`, `bracket_character`, `pseudo_too_long` or
    /// `keep_out_of_place`.
    #[php(getter)]
    pub fn get_kind(&self) -> &'static str {
        self.kind
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for PseudoRefused {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// The `PseudoRefused` of a failure of one of its kinds, and for every
/// other what a message that is parsed throws: the `Unreadable` of a
/// message that cannot be read, or the `ValueError` of a syntax or a
/// preset there is not.
fn thrown(failure: &Failure) -> PhpException {
    let kind = failure.kind;
    if matches!(
        kind,
        "share_out_of_bounds"
            | "bracket_too_long"
            | "bracket_character"
            | "pseudo_too_long"
            | "keep_out_of_place"
    ) {
        let explanation = Explanation::of(failure);
        let fields = PseudoRefused { kind, explanation };
        return Made {
            said: failure.said.as_deref().cloned(),
            ..Made::new(fields, failure.message.clone())
        }
        .thrown();
    }
    unreadable(failure)
}

/// How a message is written as a pseudo-localised one: its letters
/// accented, each text lengthened by a share, and the whole in brackets.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Pseudo")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Pseudo {
    /// The options, as the bridge reads them.
    options: String,
}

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
        let options = json!({ "accents": accents, "share": share, "open": open, "close": close });
        Self::read(options.to_string())
    }

    /// The options the preset `name` names: `accented`, `bracketed` or
    /// `expanded`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where there is no such preset.
    pub fn preset(name: &str) -> Result<Self, PhpException> {
        Self::read(json!({ "preset": name }).to_string())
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
        bridge::pseudo(text, syntax, &self.options).map_err(|failure| thrown(&failure))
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
        bridge::pseudo_laravel(text, &self.options).map_err(|failure| thrown(&failure))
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
        let keep = ranges(keep)?.to_string();
        bridge::pseudo_keeping(text, &keep, &self.options).map_err(|failure| thrown(&failure))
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
        let keep = ranges(keep)?.to_string();
        bridge::pseudo_write_keeping(text, syntax, &keep, &self.options)
            .map_err(|failure| thrown(&failure))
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
        let keep = ranges(keep)?.to_string();
        bridge::pseudo_laravel_keeping(text, &keep, &self.options)
            .map_err(|failure| thrown(&failure))
    }
}

/// The ranges `list` holds, as the bridge reads them.
fn ranges(list: &ZendHashTable) -> Result<Json, PhpException> {
    let range = |range: &Zval| {
        let range = range.array().filter(|range| range.len() == 2)?;
        let place = |at| range.get_index(at).and_then(Zval::long);
        Some(json!([place(0)?, place(1)?]))
    };
    let ranges = list
        .has_numerical_keys()
        .then(|| list.values().map(range).collect::<Option<_>>());
    ranges
        .flatten()
        .ok_or_else(|| type_error("a list of pairs of whole numbers was expected"))
}

impl Pseudo {
    /// The options `options` writes, held once the bridge has written the
    /// empty message with them.
    fn read(options: String) -> Result<Self, PhpException> {
        bridge::pseudo("", MF2, &options).map_err(|failure| thrown(&failure))?;
        Ok(Self { options })
    }
}
