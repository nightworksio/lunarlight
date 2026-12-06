//! Why a text is not a feed this crate reads, and where.

use std::fmt;

use lunarlight_lines::{Ends, Place};

/// What is wrong with a feed.
///
/// None of them holds a part of the feed. A feed may hold anything its
/// author wrote, and a private one a credential in its links, and an error
/// is the thing most often printed. [`Error::at`] says where to look
/// instead.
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
            Self::TooLarge { limit } => write!(f, "the text is longer than {limit} bytes"),
            Self::TooDeep { limit } => write!(f, "the text nests deeper than {limit}"),
            Self::TooMany { limit } => write!(f, "the feed holds more than {limit} entries"),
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

    /// The XML reader's `error`, of `text`, as one of this crate. A depth
    /// the reader stops at is this crate's limit.
    pub(crate) fn xml(error: lunarlight_xml::Error, text: &str) -> Self {
        let kind = match error.reason() {
            lunarlight_xml::Kind::TooDeep { limit } => Kind::TooDeep { limit },
            other => Kind::Xml(other),
        };
        Self::new(kind, text, error.at())
    }

    /// The JSON reader's `error`, of `text`, as one of this crate. A depth
    /// the reader stops at is this crate's limit. The size is held to it
    /// before either reader starts.
    pub(crate) fn json(error: &lunarlight_json::Error, text: &str) -> Self {
        let kind = match error.reason() {
            lunarlight_json::Kind::TooDeep { limit } => Kind::TooDeep { limit },
            other => Kind::Json(other),
        };
        Self::new(kind, text, error.at())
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
    /// part that is wrong, where the text passes a limit, or the first byte
    /// that is not UTF-8.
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

/// `line 3: the feed holds more than 100 entries`.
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
