//! Why bytes are not read as text.

use std::fmt;

use lunarlight_said::Sentence;

use crate::messages;
use crate::place::Place;

/// Why bytes are not text in an encoding a [`Decoding`](crate::Decoding)
/// reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecodeKind {
    /// There are more bytes than the decoding reads, counted before one of
    /// them is decoded.
    TooLarge {
        /// The most bytes it reads.
        most: usize,
    },
    /// Bytes read as UTF-8 are not: a byte that begins no character, a
    /// character cut short, or one written in more bytes than it takes.
    NotUtf8,
    /// A code unit of UTF-16 is half of a surrogate pair, and the other
    /// half is not next to it. It names no character, so it is refused
    /// rather than read as the replacement character.
    LoneSurrogate,
    /// The last byte of UTF-16 is half of a code unit: the text was cut
    /// short.
    OddLength,
}

impl DecodeKind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::NotUtf8 => "not_utf8",
            Self::LoneSurrogate => "lone_surrogate",
            Self::OddLength => "odd_length",
        }
    }
}

/// Why bytes were not read as text, and where.
///
/// It holds numbers and nothing of the bytes, so it may be printed: the
/// bytes may hold anything their author wrote, a credential included.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecodeError {
    kind: DecodeKind,
    place: Option<Place>,
}

impl DecodeError {
    pub(crate) const fn new(kind: DecodeKind, place: Option<Place>) -> Self {
        Self { kind, place }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> DecodeKind {
        self.kind
    }

    /// Why, in `snake_case`: the [`name`](DecodeKind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Where the fault is: the byte of the bytes, its mark counted, and the
    /// line the text read before it ends on. `None` for bytes refused
    /// before any was read.
    #[must_use]
    pub const fn place(&self) -> Option<Place> {
        self.place
    }

    /// The byte the fault is at, from the start of the bytes: the first
    /// byte of a character that is not UTF-8, of a lone surrogate, or of
    /// half a code unit.
    #[must_use]
    pub const fn at(&self) -> Option<usize> {
        match self.place {
            Some(place) => Some(place.offset()),
            None => None,
        }
    }

    /// The line the fault is on, counted from one in the text read before
    /// it, by the line ends the decoding counts.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        match self.place {
            Some(place) => Some(place.line()),
            None => None,
        }
    }
}

impl DecodeError {
    /// What it says, with its id and its numbers, for whoever puts it into
    /// another language.
    #[must_use]
    pub fn message(&self) -> Sentence<'static> {
        let at = self.at().unwrap_or_default();
        let fault = match self.kind {
            DecodeKind::TooLarge { most } => messages::decode_too_large(most),
            DecodeKind::NotUtf8 => messages::decode_not_utf8(at),
            DecodeKind::LoneSurrogate => messages::decode_lone_surrogate(at),
            DecodeKind::OddLength => messages::decode_odd_length(at),
        };
        match self.line() {
            Some(line) => messages::placed(line, &fault).into_owned(),
            None => fault,
        }
    }
}

lunarlight_said::says!(DecodeError);

/// The kind, the byte and the line, each a field of its own, as a log
/// reads them.
impl fmt::Debug for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecodeError")
            .field("kind", &self.kind)
            .field("at", &self.place.map(Place::offset))
            .field("line", &self.place.map(Place::line))
            .finish()
    }
}

impl std::error::Error for DecodeError {}
