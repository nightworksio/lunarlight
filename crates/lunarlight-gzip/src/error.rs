//! Why bytes are not gzip this reader takes.

use lunarlight_said::Message;

use crate::messages;

/// What is wrong with the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// More bytes come out than the limit.
    TooLarge {
        /// The limit.
        most: u64,
    },
    /// More bytes come out, for each that went in, than the limit: what a
    /// decompression bomb is.
    Ratio {
        /// The limit.
        most: u64,
    },
    /// There are more members than the limit.
    TooManyMembers {
        /// The limit.
        most: usize,
    },
    /// More blocks hold nothing than the limit.
    TooManyEmptyBlocks {
        /// The limit.
        most: usize,
    },
    /// A member's name is longer than the limit.
    NameTooLong {
        /// The limit.
        most: usize,
    },
    /// A member's comment is longer than the limit.
    CommentTooLong {
        /// The limit.
        most: usize,
    },
    /// A member's extra field is longer than the limit.
    ExtraTooLong {
        /// The limit.
        most: usize,
    },
    /// A member does not start with the two bytes gzip starts with.
    Magic,
    /// A member is packed by a method that is not deflate.
    Method,
    /// A member's header has a flag set that gzip keeps for later.
    Flags,
    /// A member's header says its own checksum, and it is another.
    HeaderChecksum,
    /// A block is of the type deflate keeps for later.
    BlockType,
    /// A stored block's length and its complement do not agree.
    StoredLength,
    /// A block's code lengths are not written as deflate writes them:
    /// more codes than there are symbols, a repeat of nothing or past the
    /// last length, or no code for the end of the block.
    Lengths,
    /// A block's code lengths give more codes than their bits hold.
    OverSubscribed,
    /// A block's code lengths leave codes that are no symbol's, in a code
    /// of more than one symbol.
    Incomplete,
    /// The bits read are the code of no symbol, or of one deflate keeps
    /// for later.
    Symbol,
    /// A match starts before the first byte of its member.
    Distance,
    /// The bytes read out are not the ones the member's CRC-32 is of.
    Checksum,
    /// The bytes read out are not as many as the member says.
    Size,
    /// The bytes end before the member does.
    Truncated,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::Ratio { .. } => "ratio",
            Self::TooManyMembers { .. } => "too_many_members",
            Self::TooManyEmptyBlocks { .. } => "too_many_empty_blocks",
            Self::NameTooLong { .. } => "name_too_long",
            Self::CommentTooLong { .. } => "comment_too_long",
            Self::ExtraTooLong { .. } => "extra_too_long",
            Self::Magic => "magic",
            Self::Method => "method",
            Self::Flags => "flags",
            Self::HeaderChecksum => "header_checksum",
            Self::BlockType => "block_type",
            Self::StoredLength => "stored_length",
            Self::Lengths => "lengths",
            Self::OverSubscribed => "over_subscribed",
            Self::Incomplete => "incomplete",
            Self::Symbol => "symbol",
            Self::Distance => "distance",
            Self::Checksum => "checksum",
            Self::Size => "size",
            Self::Truncated => "truncated",
        }
    }
}

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge { most } => messages::kind_too_large(most),
            Self::Ratio { most } => messages::kind_ratio(most),
            Self::TooManyMembers { most } => messages::kind_too_many_members(most),
            Self::TooManyEmptyBlocks { most } => messages::kind_too_many_empty_blocks(most),
            Self::NameTooLong { most } => messages::kind_name_too_long(most),
            Self::CommentTooLong { most } => messages::kind_comment_too_long(most),
            Self::ExtraTooLong { most } => messages::kind_extra_too_long(most),
            Self::Magic => messages::kind_magic(),
            Self::Method => messages::kind_method(),
            Self::Flags => messages::kind_flags(),
            Self::HeaderChecksum => messages::kind_header_checksum(),
            Self::BlockType => messages::kind_block_type(),
            Self::StoredLength => messages::kind_stored_length(),
            Self::Lengths => messages::kind_lengths(),
            Self::OverSubscribed => messages::kind_over_subscribed(),
            Self::Incomplete => messages::kind_incomplete(),
            Self::Symbol => messages::kind_symbol(),
            Self::Distance => messages::kind_distance(),
            Self::Checksum => messages::kind_checksum(),
            Self::Size => messages::kind_size(),
            Self::Truncated => messages::kind_truncated(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Why bytes are not gzip this reader takes, and where.
///
/// It holds nothing of the bytes, so it may be printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    at: usize,
}

impl Error {
    /// A refusal at the byte `at`.
    pub(crate) const fn at(kind: Kind, at: usize) -> Self {
        Self { kind, at }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// The name of what is wrong, as [`Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Where the reader stood when it refused: the place, counted from 0,
    /// of the first byte of the input it had not read every bit of. Where
    /// the input ends early that is the start of the field cut short, or
    /// the input's length where it ends within a run of bits.
    #[must_use]
    pub const fn place(&self) -> usize {
        self.at
    }
}

impl Error {
    fn message(&self) -> Message<'_> {
        messages::at_byte(self.at, &self.kind)
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each of `cases` is a kind, the name it has and what it says, and
    /// an error of it says the same at its place.
    fn told(cases: &[(Kind, &str, &str)]) {
        for (kind, name, message) in cases {
            let error = Error::at(*kind, 9);
            assert_eq!(kind.name(), *name);
            assert_eq!(kind.to_string(), *message);
            assert_eq!(
                (error.reason(), error.kind(), error.place()),
                (*kind, *name, 9)
            );
            assert_eq!(error.to_string(), format!("byte 9: {message}"));
        }
    }

    #[test]
    fn each_refusal_at_a_limit_has_a_kind_a_place_and_a_message() {
        told(&[
            (
                Kind::TooLarge { most: 2 },
                "too_large",
                "more bytes come out than 2",
            ),
            (
                Kind::Ratio { most: 3 },
                "ratio",
                "more than 3 bytes come out for each that went in",
            ),
            (
                Kind::TooManyMembers { most: 4 },
                "too_many_members",
                "there are more members than 4",
            ),
            (
                Kind::TooManyEmptyBlocks { most: 8 },
                "too_many_empty_blocks",
                "more blocks hold nothing than 8",
            ),
            (
                Kind::NameTooLong { most: 5 },
                "name_too_long",
                "a name is longer in bytes than 5",
            ),
            (
                Kind::CommentTooLong { most: 6 },
                "comment_too_long",
                "a comment is longer in bytes than 6",
            ),
            (
                Kind::ExtraTooLong { most: 7 },
                "extra_too_long",
                "an extra field is longer in bytes than 7",
            ),
        ]);
    }

    #[test]
    fn each_refusal_of_what_is_no_gzip_has_a_kind_a_place_and_a_message() {
        told(&[
            (Kind::Magic, "magic", "a member does not start as gzip does"),
            (Kind::Method, "method", "a member is not packed by deflate"),
            (
                Kind::Flags,
                "flags",
                "a header has a flag set that means nothing",
            ),
            (
                Kind::HeaderChecksum,
                "header_checksum",
                "a header's checksum is not its own",
            ),
            (
                Kind::BlockType,
                "block_type",
                "a block is of no type deflate has",
            ),
            (
                Kind::StoredLength,
                "stored_length",
                "a stored block's length and its complement do not agree",
            ),
            (
                Kind::Lengths,
                "lengths",
                "a block's code lengths are not written as deflate's",
            ),
            (
                Kind::OverSubscribed,
                "over_subscribed",
                "a block's code lengths give more codes than their bits hold",
            ),
            (
                Kind::Incomplete,
                "incomplete",
                "a block's code lengths leave codes of no symbol",
            ),
            (Kind::Symbol, "symbol", "the bits are the code of no symbol"),
            (
                Kind::Distance,
                "distance",
                "a match starts before its member does",
            ),
            (
                Kind::Checksum,
                "checksum",
                "the bytes are not the ones the CRC-32 is of",
            ),
            (
                Kind::Size,
                "size",
                "the bytes are not as many as the member says",
            ),
            (
                Kind::Truncated,
                "truncated",
                "the bytes end before the member does",
            ),
        ]);
    }
}
