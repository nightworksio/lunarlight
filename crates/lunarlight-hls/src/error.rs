//! Why a text is not a playlist this crate reads, or an address not
//! rewritten, and where.

use std::fmt;

use lunarlight_lines::{Ends, Place};

/// What is wrong with a playlist, or with an address it was to be
/// rewritten with.
///
/// None of them holds a part of the playlist. Its addresses often carry a
/// token, and an error is the thing most often printed. [`Error::at`] says
/// where to look instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The text is longer than the caller allows, or a rewrite would make
    /// it so.
    TooLarge {
        /// The most bytes the caller allows.
        limit: usize,
    },
    /// The text has more lines than the caller allows.
    TooManyLines {
        /// The most lines the caller allows.
        limit: usize,
    },
    /// The variables a playlist refers to would add more bytes to it than
    /// the caller allows. A short definition used many times is how a small
    /// playlist asks for a large one.
    TooExpanded {
        /// The most bytes the caller allows to be added.
        limit: usize,
    },
    /// The text is not UTF-8, which RFC 8216 §4.1 asks a client to refuse.
    Encoding,
    /// The text opens with a byte order mark, which RFC 8216 §4.1 asks a
    /// client to refuse.
    ByteOrderMark,
    /// The text holds a control character other than a line end, which a
    /// playlist must not (RFC 8216 §4.1). A carriage return is a line end
    /// only before a line feed.
    ControlCharacter,
    /// The first line is not `#EXTM3U`, so the text is no playlist (RFC
    /// 8216 §4.3.1.1).
    NotAPlaylist,
    /// A tag this crate knows has a value that is not in the form its
    /// section gives it, or a value where it takes none.
    BadTag,
    /// A tag's attribute list is not written as RFC 8216 §4.2 writes one:
    /// a name of capitals, digits and `-`, `=`, and a value, quoted or with
    /// no quote, comma or space in it, the pairs parted by single commas.
    BadAttributes,
    /// An attribute is named twice in one tag (RFC 8216 §4.2).
    RepeatedAttribute,
    /// A tag that may appear once in a playlist appears again.
    RepeatedTag,
    /// The playlist holds both tags of a multivariant playlist and tags of a
    /// media playlist or its segments (RFC 8216 §4.1).
    MixedKinds,
    /// An `EXT-X-STREAM-INF` is not followed by the address of its variant.
    VariantWithoutAddress,
    /// An attribute that is an address is not a quoted string.
    UnquotedAddress,
    /// An address is empty once its variables are replaced.
    EmptyAddress,
    /// An `EXT-X-DEFINE` does not name one variable as its section asks:
    /// one of `NAME`, `IMPORT` and `QUERYPARAM`, a name of letters, digits,
    /// `-` and `_`, and a `VALUE` beside `NAME` alone; or it imports into a
    /// multivariant playlist.
    BadDefine,
    /// A variable is defined twice.
    RepeatedVariable,
    /// A reference names a variable no `EXT-X-DEFINE` before it defined.
    UndefinedVariable,
    /// An `IMPORT` names a variable the multivariant playlist did not
    /// define, or the playlist was read without one.
    UnimportedVariable,
    /// A `QUERYPARAM` names a parameter the playlist's address does not
    /// have, or has with no value, or the playlist was read without an
    /// address.
    MissingQueryParameter,
    /// A `QUERYPARAM`'s value is not percent-encoded UTF-8, or holds what a
    /// quoted string cannot: a line end or a double quote.
    BadQueryParameter,
    /// The address the playlist was fetched from has no scheme, so nothing
    /// can be resolved against it.
    RelativeBase,
    /// An address handed to [`rewrite`](crate::Playlist::rewrite) would not
    /// read back as itself in its place: it is empty, holds a control
    /// character or a variable reference, holds a double quote inside a
    /// quoted string, or as a line of its own starts with `#` or with or
    /// ends in a space.
    BadReplacement,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::TooManyLines { .. } => "too_many_lines",
            Self::TooExpanded { .. } => "too_expanded",
            Self::Encoding => "encoding",
            Self::ByteOrderMark => "byte_order_mark",
            Self::ControlCharacter => "control_character",
            Self::NotAPlaylist => "not_a_playlist",
            Self::BadTag => "bad_tag",
            Self::BadAttributes => "bad_attributes",
            Self::RepeatedAttribute => "repeated_attribute",
            Self::RepeatedTag => "repeated_tag",
            Self::MixedKinds => "mixed_kinds",
            Self::VariantWithoutAddress => "variant_without_address",
            Self::UnquotedAddress => "unquoted_address",
            Self::EmptyAddress => "empty_address",
            Self::BadDefine => "bad_define",
            Self::RepeatedVariable => "repeated_variable",
            Self::UndefinedVariable => "undefined_variable",
            Self::UnimportedVariable => "unimported_variable",
            Self::MissingQueryParameter => "missing_query_parameter",
            Self::BadQueryParameter => "bad_query_parameter",
            Self::RelativeBase => "relative_base",
            Self::BadReplacement => "bad_replacement",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { limit } => write!(f, "the playlist is longer than {limit} bytes"),
            Self::TooManyLines { limit } => {
                write!(f, "the playlist has more than {limit} lines")
            }
            Self::TooExpanded { limit } => write!(
                f,
                "the playlist's variables add more than {limit} bytes to it"
            ),
            Self::Encoding => f.write_str("the playlist is not UTF-8"),
            Self::ByteOrderMark => f.write_str("the playlist opens with a byte order mark"),
            Self::ControlCharacter => f.write_str("the playlist holds a control character"),
            Self::NotAPlaylist => f.write_str("the text does not open with #EXTM3U"),
            Self::BadTag => f.write_str("the tag's value is not in its form"),
            Self::BadAttributes => f.write_str("the tag's attribute list is not well formed"),
            Self::RepeatedAttribute => f.write_str("the tag names an attribute twice"),
            Self::RepeatedTag => f.write_str("the tag may appear only once"),
            Self::MixedKinds => {
                f.write_str("the playlist mixes multivariant and media playlist tags")
            }
            Self::VariantWithoutAddress => {
                f.write_str("the variant is not followed by its address")
            }
            Self::UnquotedAddress => f.write_str("the address is not a quoted string"),
            Self::EmptyAddress => f.write_str("the address is empty"),
            Self::BadDefine => f.write_str("the variable is not defined as RFC 8216 asks"),
            Self::RepeatedVariable => f.write_str("the variable is defined twice"),
            Self::UndefinedVariable => f.write_str("the variable is not defined before it"),
            Self::UnimportedVariable => {
                f.write_str("the variable is not in the multivariant playlist")
            }
            Self::MissingQueryParameter => {
                f.write_str("the playlist's address has no value for the parameter")
            }
            Self::BadQueryParameter => f.write_str("the parameter's value cannot be a variable's"),
            Self::RelativeBase => f.write_str("the playlist's address has no scheme"),
            Self::BadReplacement => f.write_str("the new address would not read back as itself"),
        }
    }
}

/// Why a text was refused, or an address not written, and where.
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
    /// line, tag, value or reference that is wrong, where the text passes a
    /// limit, or the first byte that is not UTF-8. A base that has no
    /// scheme is at 0.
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

/// `line 3: the address is empty`.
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
