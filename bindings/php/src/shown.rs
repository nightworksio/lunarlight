//! `Lunarlight\Shown\Shown`: text from elsewhere, written so that a
//! terminal or a log shows what it is, over the crate.
//!
//! A name read from somewhere else is whatever its author chose: a line
//! break in it starts a line that reads as the tool's own, an escape
//! sequence moves the cursor, and a right-to-left override shows it
//! backwards. Every control character and every character that shows as
//! nothing is written as its escape, as Rust's `char::escape_default`
//! writes it. A piece of the text that is not UTF-8 is written as U+FFFD.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_shown::{ShownLines, is_format, is_invisible};

/// The class of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module.class::<Shown>()
}

/// Text from elsewhere, written so that a terminal or a log shows what it
/// is.
#[php_class]
#[php(name = "Lunarlight\\Shown\\Shown")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Shown;

#[php_impl]
impl Shown {
    /// The format characters of Unicode 16 (general category Cf), which
    /// show as nothing or shape the characters around them, as the body of
    /// a PCRE character class, for a caller that drops them otherwise. The
    /// crate holds the same list, and a test holds this one to it.
    const FORMAT: &'static str = "\\x{ad}\\x{600}-\\x{605}\\x{61c}\\x{6dd}\\x{70f}\\x{890}-\\x{891}\\x{8e2}\\x{180e}\\x{200b}-\\x{200f}\\x{202a}-\\x{202e}\\x{2060}-\\x{206f}\\x{feff}\\x{fff9}-\\x{fffb}\\x{110bd}\\x{110cd}\\x{13430}-\\x{1343f}\\x{1bca0}-\\x{1bca3}\\x{1d173}-\\x{1d17a}\\x{e0000}-\\x{e007f}";
    /// The line and paragraph separators, which end a line without being a
    /// line feed, as the body of a PCRE character class.
    const LINE_SEPARATORS: &'static str = "\\x{2028}\\x{2029}";

    /// One value, such as a name or a path, with every control character
    /// and every character that shows as nothing written as its escape,
    /// line feed and carriage return among them.
    #[php(sensitive(value))]
    pub fn value(value: BinarySlice<u8>) -> String {
        lunarlight_shown::Shown(&String::from_utf8_lossy(value.into())).to_string()
    }

    /// Text of several lines, such as the output of a command, that keeps
    /// its lines and has every other control character and every character
    /// that shows as nothing written as its escape. A `\r` before a line's
    /// `\n`, or at the end of the text, belongs to the ending.
    #[php(sensitive(text))]
    pub fn lines(text: BinarySlice<u8>) -> String {
        ShownLines(&String::from_utf8_lossy(text.into())).to_string()
    }

    /// Whether `character`, one character in UTF-8, is a format character
    /// of Unicode: one that shows as nothing, or that shapes the characters
    /// after it.
    #[php(sensitive(character))]
    pub fn is_format(character: BinarySlice<u8>) -> bool {
        one(character.into()).is_some_and(is_format)
    }

    /// Whether `character`, one character in UTF-8, changes what a reader
    /// sees without a mark of its own: a format character, or a line or
    /// paragraph separator.
    #[php(sensitive(character))]
    pub fn is_invisible(character: BinarySlice<u8>) -> bool {
        one(character.into()).is_some_and(is_invisible)
    }
}

/// The one character `bytes` are in UTF-8, or none where they are no
/// character, or more than one.
fn one(bytes: &[u8]) -> Option<char> {
    let mut characters = std::str::from_utf8(bytes).ok()?.chars();
    let character = characters.next()?;
    characters.next().is_none().then_some(character)
}
