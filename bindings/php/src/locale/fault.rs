//! `Lunarlight\Locale\Fault`, the kind of a `TagError`, and
//! `Lunarlight\Locale\Direction`, which way a language is written, each by
//! the name it has in every language.

use ext_php_rs::prelude::*;

/// Why a text is not a language tag, or not one that can be used. An object
/// PHP makes with no constructor holds the first, which PHP never makes of a
/// final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Locale\\Fault")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fault {
    /// The text is longer than a tag can be.
    #[default]
    #[php(value = "too_long")]
    TooLong,
    /// The subtag cannot be where it is.
    #[php(value = "malformed")]
    Malformed,
    /// The variant or the extension is there twice.
    #[php(value = "repeated")]
    Repeated,
    /// The subtag is not in the registry, or not as what it is used for.
    #[php(value = "unregistered")]
    Unregistered,
    /// The part cannot be said both in a language tag and in the other
    /// system's spelling. Only a `Spelling` refuses for this.
    #[php(value = "unspellable")]
    Unspellable,
    /// CLDR knows no likely script or region for the language. Only
    /// `maximize` and `minimize` refuse a tag for this.
    #[php(value = "no_likely_subtags")]
    NoLikelySubtags,
    /// The text is not UTF-8, which every tag is.
    #[php(value = "not_utf8")]
    NotUtf8,
}

/// Which way a language is written, by the name it has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Locale\\Direction")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Left to right, as English is.
    #[php(value = "ltr")]
    Ltr,
    /// Right to left, as Arabic and Hebrew are.
    #[php(value = "rtl")]
    Rtl,
}
