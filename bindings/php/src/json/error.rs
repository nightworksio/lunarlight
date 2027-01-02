//! `Lunarlight\Json\JsonError` and its `Reason`, and `PointerError` and its
//! `PointerKind`.

use std::convert::identity;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_json::{Error, Kind};

use crate::entries::runtime_exception;
use crate::failure;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

/// Why a text is not JSON, or why an edit or a canonical form cannot be
/// made, by the name each has in every language. An object PHP makes with
/// no constructor holds the first, which PHP never makes of a final class
/// of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Json\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The text ends inside a value, or holds no value at all.
    #[default]
    #[php(value = "end")]
    End,
    /// A character stands where JSON allows none of its kind, or a byte is
    /// no part of a character of UTF-8.
    #[php(value = "unexpected")]
    Unexpected,
    /// A number is not written as JSON writes one.
    #[php(value = "number")]
    Number,
    /// A backslash in a string starts no escape.
    #[php(value = "escape")]
    Escape,
    /// An escape names half of a character.
    #[php(value = "surrogate")]
    Surrogate,
    /// A string holds a control character unescaped.
    #[php(value = "control")]
    Control,
    /// Something follows the value.
    #[php(value = "trailing")]
    Trailing,
    /// The text is longer than the limits allow, or an edit would make it
    /// so.
    #[php(value = "too_large")]
    TooLarge,
    /// Arrays and objects nest deeper than the limits allow, or an edit
    /// would make them.
    #[php(value = "too_deep")]
    TooDeep,
    /// The path names no value.
    #[php(value = "no_path")]
    NoPath,
    /// The path steps into a value of another kind.
    #[php(value = "mismatch")]
    Mismatch,
    /// The object has a member of that key already.
    #[php(value = "key_exists")]
    KeyExists,
    /// The object has the key more than once, so a rename would bring back
    /// the value it hides.
    #[php(value = "duplicate_key")]
    DuplicateKey,
    /// A new number or raw value is not spelled as JSON spells one.
    #[php(value = "spelling")]
    Spelling,
    /// A replacement does not fit the text.
    #[php(value = "range")]
    Range,
    /// An object has a key more than once where each key is asked for
    /// once: readers differ on which value of two they keep.
    #[php(value = "repeated")]
    Repeated,
    /// A number to be written canonically is past the largest double.
    #[php(value = "overflow")]
    Overflow,
    /// A number to be written canonically is an integer the double it
    /// reads as writes otherwise.
    #[php(value = "inexact")]
    Inexact,
    /// The value of bytes read as one object is no object.
    #[php(value = "not_an_object")]
    NotAnObject,
    /// An indent is wider than `Layout::MOST_INDENT` spaces.
    #[php(value = "too_wide")]
    TooWide,
}

/// Why a text is not JSON, or an edit or a canonical form not made: the
/// reason, the byte and its line, and the limit passed. It never quotes the
/// text, as a document may hold a credential.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Json\\JsonError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Clone)]
pub struct JsonError {
    reason: Reason,
    refusal: Error,
}

/// A text that ends before its value, which PHP never makes of a final
/// class of an extension with no constructor.
impl Default for JsonError {
    fn default() -> Self {
        Self {
            reason: Reason::default(),
            refusal: Error::new(Kind::End, "", 0),
        }
    }
}

#[php_impl]
impl JsonError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// Where it is, in bytes from the start of the text: the character
    /// that is wrong, the start of the value that is, the end of a text
    /// that ends too soon, where the text passes a limit, the value where a
    /// path stops, or the key that repeats an earlier one.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.refusal.at())
    }

    /// The line of the text `$at` is on, counted from 1, a line ending at
    /// `\n`, `\r\n` or `\r`. It is no `$line`, which an exception holds for
    /// the line of PHP it was made on.
    #[php(getter)]
    pub fn get_text_line(&self) -> i64 {
        whole(self.refusal.line())
    }

    /// The limit passed: for `Reason::TooLarge`, `Reason::TooDeep` and
    /// `Reason::TooWide` alone.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        match self.refusal.reason() {
            Kind::TooLarge { most: limit }
            | Kind::TooDeep { most: limit }
            | Kind::TooWide { most: limit } => Some(whole(limit)),
            _ => None,
        }
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl JsonError {
    /// The crate's refusal, as PHP holds it: thrown, or kept where a block
    /// of a page is skipped for it.
    ///
    /// # Errors
    ///
    /// One of a kind PHP has no case for yet is an `Error` that names it, which
    /// no build of the extension's own crate makes.
    pub(crate) fn read(error: &Error) -> Result<Self, PhpException> {
        let unknown = error.kind();
        let reason = Reason::try_from(error.kind())
            .or(Err(unknown))
            .map_err(failure::uncased)?;
        Ok(Self {
            reason,
            refusal: *error,
        })
    }

    /// The crate's refusal, to be thrown, or the `Error` `read` makes of
    /// it.
    pub(crate) fn thrown(error: Error) -> PhpException {
        Self::read(&error).map_or_else(identity, |fields| Made::of(fields, &error).thrown())
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it, with its line as the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for JsonError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}

/// What makes a text no JSON Pointer, by the name each has in every
/// language. An object PHP makes with no constructor holds the first.
#[php_enum]
#[php(name = "Lunarlight\\Json\\PointerKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PointerKind {
    /// It is longer than the limits take.
    #[default]
    #[php(value = "too_long")]
    TooLong,
    /// It has more tokens than the limits take in depth.
    #[php(value = "too_deep")]
    TooDeep,
    /// It is not empty and does not start with `/`.
    #[php(value = "rooted")]
    Rooted,
    /// A `~` is followed by neither `0` nor `1`.
    #[php(value = "escape")]
    Escape,
}

/// Why a text is no JSON Pointer, and where. It never quotes the text: a
/// key may be a credential's name and value both.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Json\\PointerError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct PointerError {
    reason: PointerKind,
    refusal: lunarlight_json::PointerError,
}

/// A pointer longer than is taken, which PHP never makes of a final class
/// of an extension with no constructor.
impl Default for PointerError {
    fn default() -> Self {
        Self {
            reason: PointerKind::default(),
            refusal: lunarlight_json::PointerError::new(lunarlight_json::PointerKind::TooLong, 0),
        }
    }
}

#[php_impl]
impl PointerError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> PointerKind {
        self.reason
    }

    /// The byte of the text the fault is at, the first being 0: the `~`,
    /// the `/` of the first token past the depth, or the first byte past
    /// the bound.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.refusal.at())
    }

    /// What is wrong.
    pub fn reason(&self) -> PointerKind {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the kind, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl PointerError {
    /// The crate's refusal, to be thrown, as `JsonError::thrown` throws
    /// one.
    pub(crate) fn thrown(error: lunarlight_json::PointerError) -> PhpException {
        let unknown = error.kind();
        let made = PointerKind::try_from(error.kind()).ok().map(|reason| {
            let fields = Self {
                reason,
                refusal: error,
            };
            Made::of(fields, &error)
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A pointer refused turns into the problem its reader sees, under the
/// code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for PointerError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
