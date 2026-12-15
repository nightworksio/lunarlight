//! Why a text is not a feed this crate reads, and where.

use std::fmt;

use lunarlight_lines::{Ends, Reason, Refusal};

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
    /// The text is not UTF-8. A feed declared in another encoding is not
    /// read, because no table of other encodings is carried.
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
        limit: usize,
    },
    /// The text nests deeper than the caller allows.
    TooDeep {
        /// The deepest the caller allows.
        limit: usize,
    },
    /// The feed holds more entries than the caller allows.
    TooMany {
        /// The most entries the caller allows.
        limit: usize,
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

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAFeed => f.write_str("the text is no RSS, Atom or JSON Feed"),
            Self::Encoding => f.write_str("the text is not UTF-8"),
            Self::Xml(kind) => write!(f, "the XML is not whole: {kind}"),
            Self::Json(kind) => write!(f, "the JSON is not whole: {kind}"),
            Self::TooLarge { limit: 1 } => f.write_str("the text is longer than 1 byte"),
            Self::TooLarge { limit } => write!(f, "the text is longer than {limit} bytes"),
            Self::TooDeep { limit } => write!(f, "the text nests deeper than {limit}"),
            Self::TooMany { limit } => write!(f, "the feed holds more than {limit} entries"),
        }
    }
}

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
/// text passes a limit, or the first byte that is not UTF-8.
pub type Error = Refusal<Kind>;

/// The XML reader's `error`, of `text`, as one of this crate. A depth the
/// reader stops at is this crate's limit.
pub(crate) fn from_xml(error: lunarlight_xml::Error, text: &str) -> Error {
    let kind = match error.reason() {
        lunarlight_xml::Kind::TooDeep { limit } => Kind::TooDeep { limit },
        other => Kind::Xml(other),
    };
    Error::new(kind, text, error.at())
}

/// The JSON reader's `error`, of `text`, as one of this crate. A depth the
/// reader stops at is this crate's limit. The size is held to it before
/// either reader starts.
pub(crate) fn from_json(error: lunarlight_json::Error, text: &str) -> Error {
    let kind = match error.reason() {
        lunarlight_json::Kind::TooDeep { limit } => Kind::TooDeep { limit },
        other => Kind::Json(other),
    };
    Error::new(kind, text, error.at())
}

#[cfg(test)]
mod tests;
