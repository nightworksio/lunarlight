//! Why a text is not XML this crate reads.

use std::fmt;

use lunarlight_lines::{Ends, Place};

/// What is wrong with a document.
///
/// None of them holds a part of the document. A name or a value may be
/// anything a stranger wrote, a credential included, and an error is the
/// thing most often printed. [`Error::at`] says where to look instead.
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
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax => f.write_str("the markup is not written as XML writes it"),
            Self::Doctype => f.write_str("a document type is not read"),
            Self::Entity => f.write_str("an entity is not one of the five XML defines"),
            Self::Character => f.write_str("a character is one XML does not allow"),
            Self::DuplicateAttribute => f.write_str("an attribute is in its tag twice"),
            Self::Mismatched => f.write_str("an end tag does not close the element that is open"),
            Self::Unclosed => f.write_str("the text ends with an element open"),
            Self::NoRoot => f.write_str("there is no element"),
            Self::SecondRoot => f.write_str("there is an element after the root element"),
            Self::OutsideRoot => f.write_str("there is text outside the root element"),
            Self::TooDeep { limit } => write!(f, "elements are nested deeper than {limit}"),
            Self::TooLong { limit } => {
                write!(f, "an element holds more than {limit} bytes of text")
            }
        }
    }
}

/// Why a text was refused, and where.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    place: Place,
}

impl Error {
    /// The error of `kind` at byte `at` of `text`.
    pub(crate) fn new(kind: Kind, text: &str, at: usize) -> Self {
        Self {
            kind,
            place: Place::new(text, Ends::Newline, at),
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

    /// Where it is, in bytes from the start of the text: the start of the
    /// part that is wrong, or the end of the text for what is missing.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.place.offset()
    }

    /// The line [`at`](Self::at) is on, counted from one. A line ends at
    /// `\n`.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.place.line()
    }
}

/// `line 3: there is no element`.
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
