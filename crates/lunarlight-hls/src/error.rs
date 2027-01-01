//! Why a text is not a playlist this crate reads, or an address not
//! rewritten, and where.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong with a playlist, or with an address it was to be
/// rewritten with. None of them holds a part of the playlist, as no
/// [`Reason`] does: its addresses often carry a token.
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
    /// quoted string, or as a line of its own or the whole value of a tag
    /// starts with `#` or with or ends in a space.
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

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge { limit } => messages::kind_too_large(limit),
            Self::TooManyLines { limit } => messages::kind_too_many_lines(limit),
            Self::TooExpanded { limit } => messages::kind_too_expanded(limit),
            Self::Encoding => messages::kind_encoding(),
            Self::ByteOrderMark => messages::kind_byte_order_mark(),
            Self::ControlCharacter => messages::kind_control_character(),
            Self::NotAPlaylist => messages::kind_not_a_playlist(),
            Self::BadTag => messages::kind_bad_tag(),
            Self::BadAttributes => messages::kind_bad_attributes(),
            Self::RepeatedAttribute => messages::kind_repeated_attribute(),
            Self::RepeatedTag => messages::kind_repeated_tag(),
            Self::MixedKinds => messages::kind_mixed_kinds(),
            Self::VariantWithoutAddress => messages::kind_variant_without_address(),
            Self::UnquotedAddress => messages::kind_unquoted_address(),
            Self::EmptyAddress => messages::kind_empty_address(),
            Self::BadDefine => messages::kind_bad_define(),
            Self::RepeatedVariable => messages::kind_repeated_variable(),
            Self::UndefinedVariable => messages::kind_undefined_variable(),
            Self::UnimportedVariable => messages::kind_unimported_variable(),
            Self::MissingQueryParameter => messages::kind_missing_query_parameter(),
            Self::BadQueryParameter => messages::kind_bad_query_parameter(),
            Self::RelativeBase => messages::kind_relative_base(),
            Self::BadReplacement => messages::kind_bad_replacement(),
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

/// Why a text was refused, or an address not written, and where:
/// `line 3: the address is empty`.
///
/// [`at`](Refusal::at) is the start of the line, tag, value or reference
/// that is wrong, where the text passes a limit, or the first byte that is
/// not UTF-8. A base that has no scheme is at 0.
pub type Error = Refusal<Kind>;

#[cfg(test)]
mod tests;
