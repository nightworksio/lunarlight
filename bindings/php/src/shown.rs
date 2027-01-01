//! `Lunarlight\Shown\Shown`: text from elsewhere, written so that a
//! terminal or a log shows what it is, over the crate.
//!
//! A name read from somewhere else is whatever its author chose: a line
//! break in it starts a line that reads as the tool's own, an escape
//! sequence moves the cursor, and a right-to-left override shows it
//! backwards. Every control character and every character that shows as
//! nothing is written as its escape, as Rust's `char::escape_default`
//! writes it, and a backslash as two, so that no text reads as an escape. A piece of a text that is not UTF-8 is written as U+FFFD,
//! and `bytes`, `within` and `wrapped` write each of its bytes as `\xff`
//! is.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_shown::{
    Cut, ShownBytes, ShownLines, is_default_ignorable, is_format, is_invisible,
};

use crate::identity::Classes;
use crate::number::{count, whole};

/// The class of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module.identity_class::<Shown>()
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
    const FORMAT: &str = "\\x{ad}\\x{600}-\\x{605}\\x{61c}\\x{6dd}\\x{70f}\\x{890}-\\x{891}\\x{8e2}\\x{180e}\\x{200b}-\\x{200f}\\x{202a}-\\x{202e}\\x{2060}-\\x{206f}\\x{feff}\\x{fff9}-\\x{fffb}\\x{110bd}\\x{110cd}\\x{13430}-\\x{1343f}\\x{1bca0}-\\x{1bca3}\\x{1d173}-\\x{1d17a}\\x{e0000}-\\x{e007f}";
    /// The line and paragraph separators, which end a line without being a
    /// line feed, as the body of a PCRE character class.
    const LINE_SEPARATORS: &str = "\\x{2028}\\x{2029}";
    /// The characters that show as nothing and are no format characters of
    /// Unicode, such as the variation selectors but `U+FE0F` and the Hangul
    /// fillers, as the body of a PCRE character class. With `FORMAT` and
    /// `LINE_SEPARATORS` they are every character `value` escapes besides
    /// the control characters and the backslash.
    const BLANK: &str = "\\x{34f}\\x{115f}-\\x{1160}\\x{180b}-\\x{180d}\\x{180f}\\x{3164}\\x{fe00}-\\x{fe0e}\\x{ffa0}\\x{e0100}-\\x{e01ef}";

    /// One value, such as a name or a path, with every control character
    /// and every character that shows as nothing written as its escape,
    /// line feed and carriage return among them, and a backslash as two,
    /// so that no text reads as an escape.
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

    /// Bytes that should be text and need not be, such as a file's name,
    /// written as `value` writes a text, each byte that is no text as `\x`
    /// and its two hexadecimal digits.
    #[php(sensitive(bytes))]
    pub fn bytes(bytes: BinarySlice<u8>) -> String {
        ShownBytes(bytes.into()).to_string()
    }

    /// How many columns of a terminal `text` takes, on one line: two for an
    /// ideograph or an emoji, none for a mark over another character, and
    /// one for any other. A piece that is not UTF-8 is read as U+FFFD.
    #[php(sensitive(text))]
    pub fn columns(text: BinarySlice<u8>) -> i64 {
        whole(lunarlight_unicode::columns(&String::from_utf8_lossy(
            text.into(),
        )))
    }

    /// One value, written as `bytes` writes it and held to `columns` of a
    /// terminal: as it is where it fits, and otherwise cut, with `mark` after
    /// what is kept, `…` where it is null, counted in `columns`. Where
    /// `middle` is true, its start and its end are kept, with the mark
    /// between them.
    #[php(sensitive(value))]
    #[php(defaults(middle = false))]
    pub fn within(
        value: BinarySlice<u8>,
        columns: i64,
        middle: bool,
        mark: Option<&str>,
    ) -> Result<String, PhpException> {
        let most = count(columns, "a width")?;
        let value: &[u8] = value.into();
        let cut = mark.map_or(Cut::new(most), |mark| Cut::new(most).mark(mark));
        Ok(if middle { cut.middle() } else { cut }.shown(value))
    }

    /// Text of several lines as lines of at most `columns` of a terminal,
    /// two at the least, each written as `bytes` writes a value and broken
    /// at a space where one leaves it within them. Where `whole` is true, a
    /// word wider than a line is left whole on a line of its own.
    #[php(sensitive(text))]
    #[php(defaults(whole = false))]
    pub fn wrapped(
        text: BinarySlice<u8>,
        columns: i64,
        whole: bool,
    ) -> Result<Vec<String>, PhpException> {
        let width = count(columns, "a width")?;
        let text: &[u8] = text.into();
        Ok(if whole {
            lunarlight_shown::wrapped_whole(text, width)
        } else {
            lunarlight_shown::wrapped(text, width)
        })
    }

    /// Whether `character`, one character in UTF-8, is a format character
    /// of Unicode: one that shows as nothing, or that shapes the characters
    /// after it.
    #[php(sensitive(character))]
    pub fn is_format(character: BinarySlice<u8>) -> bool {
        one(character.into()).is_some_and(is_format)
    }

    /// Whether `character`, one character in UTF-8, changes what a reader
    /// sees without a mark of its own: a format character, a line or
    /// paragraph separator, or a blank that is no format character.
    #[php(sensitive(character))]
    pub fn is_invisible(character: BinarySlice<u8>) -> bool {
        one(character.into()).is_some_and(is_invisible)
    }

    /// Whether Unicode lets a reader pass over `character`, one character
    /// in UTF-8, as if it were not there, by its property
    /// `Default_Ignorable_Code_Point`. Nothing here escapes by it: it holds
    /// every variation selector, which is ordinary in an emoji.
    #[php(sensitive(character))]
    pub fn is_default_ignorable(character: BinarySlice<u8>) -> bool {
        one(character.into()).is_some_and(is_default_ignorable)
    }
}

/// The one character `bytes` are in UTF-8, or none where they are no
/// character, or more than one.
fn one(bytes: &[u8]) -> Option<char> {
    let mut characters = std::str::from_utf8(bytes).ok()?.chars();
    let character = characters.next()?;
    characters.next().is_none().then_some(character)
}
