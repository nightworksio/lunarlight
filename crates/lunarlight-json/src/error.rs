//! Why a text is not JSON, or why an edit cannot be made, and where.

use std::fmt;

use lunarlight_lines::{Ends, Place};

/// What is wrong.
///
/// None of them holds a part of the document. A document may hold anything
/// its author wrote, a credential included, and an error is the thing most
/// often printed. [`Error::at`] says where to look instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The text ends inside a value, or holds no value at all.
    End,
    /// A character stands where JSON allows none of its kind: a missing
    /// colon or comma, a comma before a closing bracket, a quote that is not
    /// `"`, a word that is not `true`, `false` or `null`.
    Unexpected,
    /// A number is not written as JSON writes one: a sign or a point with no
    /// digit after it, a zero before another digit, an exponent without one.
    Number,
    /// A backslash in a string is followed by what is no escape, or `\u` by
    /// fewer than four hexadecimal digits.
    Escape,
    /// A `\u` escape names half of a character, a surrogate, without the
    /// other half beside it. No string of Unicode text holds one.
    Surrogate,
    /// A string holds a control character as it is. JSON asks for those to
    /// be escaped, as `\n` or `\u0001`.
    Control,
    /// Something follows the value, which is the whole document.
    Trailing,
    /// The text is longer than the caller allows, or an edit would make it
    /// so.
    TooLarge {
        /// The most bytes the caller allows.
        limit: usize,
    },
    /// Arrays and objects nest deeper than the caller allows, or an edit
    /// would make them.
    TooDeep {
        /// The deepest the caller allows.
        limit: usize,
    },
    /// The path names no value: a key the object does not have, an index
    /// past the end of the array, or, for an edit that needs a member or an
    /// element, the document's own value.
    NoPath,
    /// The path steps into a value of another kind: a key into what is no
    /// object, an index into what is no array. An object is inserted into
    /// only where the path ends at one.
    Mismatch,
    /// The object has a member of that key already.
    KeyExists,
    /// The object has the key more than once, so a rename would bring back
    /// the value it hides.
    DuplicateKey,
    /// A new number is not spelled as JSON spells one, or a new raw value
    /// is not one JSON value with nothing around it.
    Spelling,
    /// A replacement is not within the text, does not start and end on a
    /// character's boundary, or overlaps another.
    Range,
    /// An object to be written canonically has a key more than once. RFC
    /// 8785 asks for each key once, and readers differ on which value of
    /// two they keep.
    Repeated,
    /// A number to be written canonically is past the largest double, so
    /// it has no canonical form.
    Overflow,
    /// A number to be written canonically is an integer the double it reads
    /// as writes otherwise, so its canonical form would be another number.
    /// Written as a string, it is kept as it is.
    Inexact,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::End => "end",
            Self::Unexpected => "unexpected",
            Self::Number => "number",
            Self::Escape => "escape",
            Self::Surrogate => "surrogate",
            Self::Control => "control",
            Self::Trailing => "trailing",
            Self::TooLarge { .. } => "too_large",
            Self::TooDeep { .. } => "too_deep",
            Self::NoPath => "no_path",
            Self::Mismatch => "mismatch",
            Self::KeyExists => "key_exists",
            Self::DuplicateKey => "duplicate_key",
            Self::Spelling => "spelling",
            Self::Range => "range",
            Self::Repeated => "repeated",
            Self::Overflow => "overflow",
            Self::Inexact => "inexact",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::End => f.write_str("the text ends before the value does"),
            Self::Unexpected => f.write_str("a character stands where JSON allows none"),
            Self::Number => f.write_str("a number is not written as JSON writes one"),
            Self::Escape => f.write_str("a string holds a backslash that starts no escape"),
            Self::Surrogate => f.write_str("an escape names half of a character"),
            Self::Control => f.write_str("a string holds a control character unescaped"),
            Self::Trailing => f.write_str("something follows the value"),
            Self::TooLarge { limit } => write!(f, "the text is longer than {limit} bytes"),
            Self::TooDeep { limit } => write!(f, "the text nests deeper than {limit}"),
            Self::NoPath => f.write_str("the path names no value"),
            Self::Mismatch => f.write_str("the path steps into a value of another kind"),
            Self::KeyExists => f.write_str("the object has that key already"),
            Self::DuplicateKey => f.write_str("the object has that key more than once"),
            Self::Spelling => f.write_str("the new value is not spelled as JSON spells one"),
            Self::Range => f.write_str("a replacement does not fit the text"),
            Self::Repeated => f.write_str("an object has a key more than once"),
            Self::Overflow => f.write_str("a number is past the largest double"),
            Self::Inexact => f.write_str("an integer reads as a double written otherwise"),
        }
    }
}

/// Why a text was refused, or an edit not made, and where.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    place: Place,
}

impl Error {
    /// The error of `kind` at byte `at` of `text`.
    pub(crate) fn new(kind: Kind, text: &str, at: usize) -> Self {
        Self {
            kind,
            place: Place::new(text, Ends::All, at),
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Where it is, in bytes from the start of the text: the character that
    /// is wrong, the start of the value that is, the end of a text that ends
    /// too soon, or where the text passes a limit. For an edit, the start of
    /// the value where the path stops, or of the replacement that does not
    /// fit. For a canonical form, the number that has none, or the key that
    /// repeats an earlier one.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.place.offset()
    }

    /// The line [`at`](Self::at) is on, counted from one. A line ends at
    /// `\n`, `\r\n` or `\r`, each of which JSON reads as space.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.place.line()
    }
}

/// `line 3: something follows the value`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.kind)
    }
}

/// The kind, the byte and the line, each a field of its own, as a log reads
/// them.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("at", &self.place.offset())
            .field("line", &self.place.line())
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
