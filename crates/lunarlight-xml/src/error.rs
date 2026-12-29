//! Why a text is not XML this crate reads.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong with a document. None of them holds a part of it, as no
/// [`Reason`] does: a name or a value may be anything a stranger wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The markup is not written as XML writes it: a tag, a name, an
    /// attribute, a reference, a comment, a CDATA section or an instruction
    /// that is malformed or has no end, or `]]>` in text.
    Syntax,
    /// A document type. What it declares is never read, so a document
    /// cannot define an entity that expands into more than it is, or one
    /// that names a file or an address to fetch. Only one that names its
    /// definition and declares nothing passes, and only when
    /// [`Doctype::Named`](crate::Doctype::Named) allows it.
    Doctype,
    /// A reference to an entity that is not one of the five XML defines.
    /// Any other would have to be declared by a document type. A reader
    /// refuses one unless its [`Entities`](crate::Entities) say otherwise.
    Entity,
    /// A character XML does not allow, such as a control character, written
    /// as it is or by a reference such as `&#0;`, or a character reference
    /// that is not written as a number.
    Character,
    /// An attribute is in its tag twice.
    DuplicateAttribute,
    /// An end tag does not close the element that is open, or no element is
    /// open.
    Mismatched,
    /// The text ends with an element open.
    Unclosed,
    /// There is no element.
    NoRoot,
    /// There is an element after the root element.
    SecondRoot,
    /// There is text or CDATA outside the root element.
    OutsideRoot,
    /// Elements are nested deeper than the caller allows.
    TooDeep {
        /// The deepest the caller allows.
        limit: usize,
    },
    /// An element holds more text directly than the caller allows.
    TooLong {
        /// The most bytes the caller allows.
        limit: usize,
    },
    /// A document holds more nodes than the caller allows.
    TooMany {
        /// The most nodes the caller allows.
        limit: usize,
    },
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Doctype => "doctype",
            Self::Entity => "entity",
            Self::Character => "character",
            Self::DuplicateAttribute => "duplicate_attribute",
            Self::Mismatched => "mismatched",
            Self::Unclosed => "unclosed",
            Self::NoRoot => "no_root",
            Self::SecondRoot => "second_root",
            Self::OutsideRoot => "outside_root",
            Self::TooDeep { .. } => "too_deep",
            Self::TooLong { .. } => "too_long",
            Self::TooMany { .. } => "too_many",
        }
    }
}

impl Kind {
    /// What it says, as a message, for a reader that says it within one of its
    /// own.
    #[must_use]
    pub fn message(self) -> Message<'static> {
        match self {
            Self::Syntax => messages::kind_syntax(),
            Self::Doctype => messages::kind_doctype(),
            Self::Entity => messages::kind_entity(),
            Self::Character => messages::kind_character(),
            Self::DuplicateAttribute => messages::kind_duplicate_attribute(),
            Self::Mismatched => messages::kind_mismatched(),
            Self::Unclosed => messages::kind_unclosed(),
            Self::NoRoot => messages::kind_no_root(),
            Self::SecondRoot => messages::kind_second_root(),
            Self::OutsideRoot => messages::kind_outside_root(),
            Self::TooDeep { limit } => messages::kind_too_deep(limit),
            Self::TooLong { limit } => messages::kind_too_long(limit),
            Self::TooMany { limit } => messages::kind_too_many(limit),
        }
    }
}

lunarlight_said::says!(Kind);

/// A line ends at `\n`.
impl Reason for Kind {
    const ENDS: Ends = Ends::Newline;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Why a text was refused, and where: `line 3: there is no element`.
///
/// [`at`](Refusal::at) is the start of the part that is wrong, or the end
/// of the text for what is missing.
pub type Error = Refusal<Kind>;

#[cfg(test)]
mod tests;
