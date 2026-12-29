//! Why a text is not JSON, or why an edit cannot be made, and where.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Sentence;

use crate::messages;

/// What is wrong. None of them holds a part of the document, as no
/// [`Reason`] does.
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
    /// An indent is wider than [`MOST_INDENT`](crate::MOST_INDENT) spaces.
    TooWide {
        /// The most spaces an indent is.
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
    /// An object has a key more than once where each key is asked for
    /// once: in a text read by [`parse_unique`](crate::parse_unique), or a
    /// value to be written canonically, as RFC 8785 asks. Readers differ on
    /// which value of two they keep.
    Repeated,
    /// A number to be written canonically is past the largest double, so
    /// it has no canonical form.
    Overflow,
    /// A number to be written canonically is an integer the double it reads
    /// as writes otherwise, so its canonical form would be another number.
    /// Written as a string, it is kept as it is.
    Inexact,
    /// The value of a text read by [`parse_object`](crate::parse_object)
    /// is no object, so it names no member.
    NotAnObject,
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
            Self::TooWide { .. } => "too_wide",
            Self::NoPath => "no_path",
            Self::Mismatch => "mismatch",
            Self::KeyExists => "key_exists",
            Self::DuplicateKey => "duplicate_key",
            Self::Spelling => "spelling",
            Self::Range => "range",
            Self::Repeated => "repeated",
            Self::Overflow => "overflow",
            Self::Inexact => "inexact",
            Self::NotAnObject => "not_an_object",
        }
    }
}

impl Kind {
    /// What it says, with its id, for whoever puts it into another language.
    #[must_use]
    pub fn message(self) -> Sentence<'static> {
        match self {
            Self::End => messages::kind_end(),
            Self::Unexpected => messages::kind_unexpected(),
            Self::Number => messages::kind_number(),
            Self::Escape => messages::kind_escape(),
            Self::Surrogate => messages::kind_surrogate(),
            Self::Control => messages::kind_control(),
            Self::Trailing => messages::kind_trailing(),
            Self::TooLarge { limit } => lunarlight_said::refused::text_too_long(limit),
            Self::TooDeep { limit } => lunarlight_said::refused::too_deep(limit),
            Self::TooWide { limit } => messages::kind_too_wide(limit),
            Self::NoPath => messages::kind_no_path(),
            Self::Mismatch => messages::kind_mismatch(),
            Self::KeyExists => messages::kind_key_exists(),
            Self::DuplicateKey => messages::kind_duplicate_key(),
            Self::Spelling => messages::kind_spelling(),
            Self::Range => messages::kind_range(),
            Self::Repeated => messages::kind_repeated(),
            Self::Overflow => messages::kind_overflow(),
            Self::Inexact => messages::kind_inexact(),
            Self::NotAnObject => messages::kind_not_an_object(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A line of JSON ends at `\n`, `\r\n` or `\r`, each of which JSON reads
/// as space.
impl Reason for Kind {
    const ENDS: Ends = Ends::All;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Why a text was refused, or an edit not made, and where:
/// `line 3: something follows the value`.
///
/// [`at`](Refusal::at) is the character that is wrong, the start of the
/// value that is, the end of a text that ends too soon, or where the text
/// passes a limit. For an edit, it is the start of the value where the path
/// stops, or of the replacement that does not fit. For a canonical form,
/// the number that has none; for it and for a text read by
/// [`parse_unique`](crate::parse_unique), the key that repeats an earlier
/// one. For bytes read by [`parse_object`](crate::parse_object), the first
/// that is no part of a UTF-8 character, and the value that is no object.
pub type Error = Refusal<Kind>;

#[cfg(test)]
mod tests;
