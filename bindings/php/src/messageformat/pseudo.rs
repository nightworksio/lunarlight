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
use lunarlight_bridge::Failure;
use lunarlight_bridge::messageformat as bridge;
use serde_json::json;

use super::{MF2, unreadable};
use crate::entries::invalid_argument_exception;
use crate::thrown::{Made, made_by_factories};

/// Options past their bounds, or a message that would be written too long.
/// Its message says why. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\PseudoRefused")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct PseudoRefused {
    kind: &'static str,
}

#[php_impl]
impl PseudoRefused {
    /// The name the refusal has in every language: `share_out_of_bounds`,
    /// `bracket_too_long`, `bracket_character` or `pseudo_too_long`.
    #[php(getter)]
    pub fn get_kind(&self) -> &'static str {
        self.kind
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
        "share_out_of_bounds" | "bracket_too_long" | "bracket_character" | "pseudo_too_long"
    ) {
        return Made::new(PseudoRefused { kind }, failure.message.clone()).thrown();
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
}

impl Pseudo {
    /// The options `options` writes, held once the bridge has written the
    /// empty message with them.
    fn read(options: String) -> Result<Self, PhpException> {
        bridge::pseudo("", MF2, &options).map_err(|failure| thrown(&failure))?;
        Ok(Self { options })
    }
}
