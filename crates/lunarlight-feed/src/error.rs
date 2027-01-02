//! Why a text is not a feed this crate reads, and where.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong with a feed. None of them holds a part of it, as no
/// [`Reason`] does: a private feed holds a credential in its links.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The text is no RSS 2.0, RSS 1.0, Atom or JSON Feed: an HTML page,
    /// a JSON document of another kind, or nothing at all. A server that
    /// answers a feed's address with its home page or an error page sends
    /// this.
    NotAFeed,
    /// The bytes are in no encoding a feed is read in: not UTF-8, not
    /// UTF-16, and not Windows-1252 where the XML declaration names it,
    /// ISO-8859-1 or US-ASCII. Or the text is JSON and not UTF-8, as RFC
    /// 8259 has JSON sent. [`read`](crate::read) says how each is told.
    Encoding,
    /// The text starts as XML and is not well formed. The kind of XML
    /// error is the reader's: see `lunarlight_xml::Kind`.
    Xml(lunarlight_xml::Kind),
    /// The text starts as JSON and is not JSON. The kind of JSON error is
    /// the reader's: see `lunarlight_json::Kind`.
    Json(lunarlight_json::Kind),
    /// The text is longer than the caller allows.
    TooLarge {
        /// The most bytes the caller allows.
        most: usize,
    },
    /// The text nests deeper than the caller allows.
    TooDeep {
        /// The deepest the caller allows.
        most: usize,
    },
    /// The feed holds more entries than the caller allows.
    TooMany {
        /// The most entries the caller allows.
        most: usize,
    },
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects. An XML
    /// or a JSON error is named by the language alone, since a reader in
    /// another language has its own words for what is wrong inside it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NotAFeed => "not_a_feed",
            Self::Encoding => "encoding",
            Self::Xml(_) => "xml",
            Self::Json(_) => "json",
            Self::TooLarge { .. } => "too_large",
            Self::TooDeep { .. } => "too_deep",
            Self::TooMany { .. } => "too_many",
        }
    }
}

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::NotAFeed => messages::kind_not_a_feed(),
            Self::Encoding => messages::kind_encoding(),
            Self::Xml(kind) => messages::kind_xml(&kind.message()).into_owned(),
            Self::Json(kind) => messages::kind_json(&kind.message()).into_owned(),
            Self::TooLarge { most } => lunarlight_said::refused::text_too_long(most).into(),
            Self::TooDeep { most } => lunarlight_said::refused::too_deep(most).into(),
            Self::TooMany { most } => messages::kind_too_many(most),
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

/// Why a text was refused, and where:
/// `line 3: the feed holds more than 100 entries`.
///
/// [`at`](Refusal::at) is the start of the part that is wrong, where the
/// text passes a limit, or the first byte that is in no encoding a feed is
/// read in. It counts in the bytes given, whatever they decode into.
pub type Error = Refusal<Kind>;

/// The XML reader's `error`, of `text`, as one of this crate. A depth the
/// reader stops at is this crate's limit.
pub(crate) fn from_xml(error: lunarlight_xml::Error, text: &str) -> Error {
    let kind = match error.reason() {
        lunarlight_xml::Kind::TooDeep { most: limit } => Kind::TooDeep { most: limit },
        other => Kind::Xml(other),
    };
    Error::new(kind, text, error.at())
}

/// The JSON reader's `error`, of `text`, as one of this crate. A depth the
/// reader stops at is this crate's limit. The size is held to it before
/// either reader starts.
pub(crate) fn from_json(error: lunarlight_json::Error, text: &str) -> Error {
    let kind = match error.reason() {
        lunarlight_json::Kind::TooDeep { most: limit } => Kind::TooDeep { most: limit },
        other => Kind::Json(other),
    };
    Error::new(kind, text, error.at())
}

#[cfg(test)]
mod tests;
