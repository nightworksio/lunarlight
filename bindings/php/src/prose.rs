//! `Lunarlight\Prose\Prose`: whether a text is prose or a token, over the
//! crate.
//!
//! A tool that reads the texts of a program meets those written for a
//! person and those written for a machine: a URL, a path, the name of a
//! key, a list of class names, a date pattern. The crate tells them apart,
//! the first kind that fits being the answer, and the class hands its
//! answer over as the kind's name. A piece of the text that is not UTF-8 is
//! read as U+FFFD.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_prose::{Kind, MOST_READ, Thresholds, kind};

use crate::identity::Classes;
use crate::number::held;

/// The class of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module.identity_class::<Prose>()
}

/// The most bytes a character that starts among the bytes the crate reads
/// ends past them: one of four bytes that starts at the last of them.
const MOST_SPARE: usize = 3;

/// Whether a text is prose or a token.
#[php_class]
#[php(name = "Lunarlight\\Prose\\Prose")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Prose;

#[php_impl]
impl Prose {
    /// How many bytes of a text are read: 16 KiB.
    const MOST_READ: usize = MOST_READ;
    /// The fewest letters of prose, where a caller sets none.
    const LEAST_LETTERS: u32 = Thresholds::new().least_letters;
    /// The fewest words of prose, where a caller sets none.
    const LEAST_WORDS: u32 = Thresholds::new().least_words;
    /// The least share of the characters of prose that are letters, where a
    /// caller sets none.
    const LEAST_LETTER_SHARE: f64 = Thresholds::new().least_letter_share;

    /// The name of what `text` is: `blank`, `url`, `email`, `mime`, `path`,
    /// `number`, `color`, `pattern`, `regex`, `css_classes`, `identifier` or
    /// `symbol`, the first of them it fits in that order, or `prose` where
    /// it fits none and meets the thresholds, or `other`.
    ///
    /// Each threshold left out is the class's constant. A count below zero
    /// asks for none, as zero does.
    #[php(sensitive(text))]
    pub fn kind(
        text: BinarySlice<u8>,
        leastLetters: Option<i64>,
        leastWords: Option<i64>,
        leastLetterShare: Option<f64>,
    ) -> String {
        let defaults = Thresholds::new();
        let thresholds = Thresholds {
            least_letters: leastLetters.map_or(defaults.least_letters, held),
            least_words: leastWords.map_or(defaults.least_words, held),
            least_letter_share: leastLetterShare.unwrap_or(defaults.least_letter_share),
        };
        read(text.into(), &thresholds).name().to_owned()
    }

    /// The style `text` is written in where it is an identifier: `snake`,
    /// `screaming`, `kebab`, `camel`, `pascal` or `dotted`.
    #[php(sensitive(text))]
    pub fn style(text: BinarySlice<u8>) -> Option<String> {
        if let Kind::Identifier(style) = read(text.into(), &Thresholds::new()) {
            Some(style.name().to_owned())
        } else {
            None
        }
    }

    /// What `text` writes where it is a pattern: `date` or `printf`.
    #[php(sensitive(text))]
    pub fn pattern(text: BinarySlice<u8>) -> Option<String> {
        if let Kind::Pattern(pattern) = read(text.into(), &Thresholds::new()) {
            Some(pattern.name().to_owned())
        } else {
            None
        }
    }
}

/// What the text `bytes` are is.
///
/// Only the bytes the crate can come to read are made a text of, so that a
/// text of megabytes is not copied to have its first 16 KiB read. The
/// crate reads [`MOST_READ`] bytes of the text. A piece that is no UTF-8 is no
/// shorter as U+FFFD than it was, so what the crate reads is made of the
/// first [`MOST_READ`] of these bytes or fewer, and a character that starts
/// among them ends within [`MOST_SPARE`] more. What is cut at the end of those
/// starts past where the crate stops.
fn read(bytes: &[u8], thresholds: &Thresholds) -> Kind {
    let head = bytes
        .get(..MOST_READ.saturating_add(MOST_SPARE))
        .unwrap_or(bytes);
    kind(&String::from_utf8_lossy(head), thresholds)
}
