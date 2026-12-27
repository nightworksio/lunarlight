//! Why a sitemap is not read, or not written.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong with a sitemap. None of them holds a part of it, as no
/// [`Reason`] does: an address in a sitemap may carry what its site never
/// meant to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The bytes are more than the limits read, and none of them was read.
    TooLarge {
        /// The most bytes the limits read.
        limit: usize,
    },
    /// The bytes are not UTF-8, which the sitemap protocol asks a sitemap
    /// to be written in.
    Encoding,
    /// The text is not XML this crate reads. The kind of XML error is the
    /// reader's: see `lunarlight_xml::Kind`.
    Xml(lunarlight_xml::Kind),
    /// Elements nest deeper than a sitemap's do.
    TooDeep {
        /// The deepest that is read.
        limit: usize,
    },
    /// The root element is neither a `urlset` nor a `sitemapindex`: an HTML
    /// page, a feed, or another document a server answered a sitemap's
    /// address with.
    NotASitemap,
    /// The sitemap holds more entries than the limits read.
    TooMany {
        /// The most entries the limits read.
        limit: usize,
    },
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects. An XML
    /// error is named by the language alone, since a reader in another
    /// language has its own words for what is wrong inside it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::Encoding => "encoding",
            Self::Xml(_) => "xml",
            Self::TooDeep { .. } => "too_deep",
            Self::NotASitemap => "not_a_sitemap",
            Self::TooMany { .. } => "too_many",
        }
    }
}

impl Kind {
    /// What the kind says, the same in every language: the limit it passed
    /// is a field of its own, and the words of an XML error are the reader's.
    const fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge { .. } => messages::kind_too_large(),
            Self::Encoding => messages::kind_encoding(),
            Self::Xml(_) => messages::kind_xml(),
            Self::TooDeep { .. } => messages::kind_too_deep(),
            Self::NotASitemap => messages::kind_not_a_sitemap(),
            Self::TooMany { .. } => messages::kind_too_many(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A line ends at `\n`, as the XML reader counts lines.
impl Reason for Kind {
    const ENDS: Ends = Ends::Newline;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Why a sitemap was refused, and where: `line 3: the document is no
/// sitemap or sitemap index`.
///
/// [`at`](Refusal::at) is the start of the part that is wrong: the root
/// element that is no sitemap's, the entry past the limit, the first byte
/// that is not UTF-8, or the first byte past the limit of bytes.
pub type Error = Refusal<Kind>;

/// The XML reader's `error`, of `text`, as one of this crate: a text with
/// no element is no sitemap, and a depth the reader stops at is this
/// crate's.
pub(crate) fn from_xml(error: lunarlight_xml::Error, text: &str) -> Error {
    let kind = match error.reason() {
        lunarlight_xml::Kind::TooDeep { limit } => Kind::TooDeep { limit },
        lunarlight_xml::Kind::NoRoot => Kind::NotASitemap,
        other => Kind::Xml(other),
    };
    Error::new(kind, text, error.at())
}

/// Why a sitemap was not written. It names the entry at fault by where it
/// is in the list it was handed, and holds nothing of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WriteError {
    /// A text of the entry holds a character no spelling makes XML: a
    /// control character other than a tab, a line feed or a carriage
    /// return, or `U+FFFE` or `U+FFFF`. No reader would take the sitemap.
    Unwritable {
        /// Where the entry is in the list, counted from 0.
        entry: usize,
    },
    /// There are more entries than the protocol lets one sitemap hold, once
    /// each address is listed once: split them over several, and list
    /// those in an index.
    TooMany {
        /// The most entries of a sitemap.
        limit: usize,
    },
    /// The sitemap would be larger than the protocol lets one be.
    TooLarge {
        /// The most bytes of a sitemap.
        limit: usize,
    },
}

impl WriteError {
    /// The kind's name, in `snake_case`, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unwritable { .. } => "unwritable",
            Self::TooMany { .. } => "too_many",
            Self::TooLarge { .. } => "too_large",
        }
    }
}

impl WriteError {
    /// What went wrong, without the entry's text.
    fn message(&self) -> Message<'static> {
        match self {
            Self::Unwritable { entry } => messages::write_unwritable(*entry),
            Self::TooMany { limit } => messages::write_too_many(*limit),
            Self::TooLarge { limit } => messages::write_too_large(*limit),
        }
    }
}

lunarlight_said::says!(WriteError);

impl std::error::Error for WriteError {}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn each_kind_has_its_name() {
        let names = [
            (Kind::TooLarge { limit: 1 }, "too_large"),
            (Kind::Encoding, "encoding"),
            (Kind::Xml(lunarlight_xml::Kind::Syntax), "xml"),
            (Kind::TooDeep { limit: 1 }, "too_deep"),
            (Kind::NotASitemap, "not_a_sitemap"),
            (Kind::TooMany { limit: 1 }, "too_many"),
        ];
        for (kind, name) in names {
            assert_eq!(kind.name(), name);
            assert_eq!(kind.said().id(), format!("crawl.kind.{name}"));
            assert_eq!(Reason::name(kind), name);
        }
    }

    #[test]
    fn a_refusal_says_its_kind_and_its_line() {
        let error = Error::new(Kind::NotASitemap, "\n\n<rss/>", 2);
        assert_eq!(error.kind(), "not_a_sitemap");
        assert_eq!(error.line(), 3);
        assert_eq!(
            error.to_string(),
            "line 3: the document is no sitemap or sitemap index"
        );
    }

    #[test]
    fn an_xml_error_keeps_its_place_and_names_the_language() {
        let text = "<urlset><url></urlset>";
        let refused = lunarlight_xml::parse(text, lunarlight_xml::Options::new(4)).unwrap_err();
        let error = from_xml(refused, text);
        assert_eq!(error.kind(), "xml");
        assert_eq!(error.at(), refused.at());
        assert!(matches!(error.reason(), Kind::Xml(_)));
    }

    #[test]
    fn a_depth_and_a_missing_root_are_this_crate_s() {
        let deep = "<a><b><c/></b></a>";
        let refused = lunarlight_xml::parse(deep, lunarlight_xml::Options::new(2)).unwrap_err();
        assert_eq!(from_xml(refused, deep).reason(), Kind::TooDeep { limit: 2 });
        let empty = " ";
        let refused = lunarlight_xml::parse(empty, lunarlight_xml::Options::new(2)).unwrap_err();
        assert_eq!(from_xml(refused, empty).reason(), Kind::NotASitemap);
    }

    #[test]
    fn a_write_error_names_its_entry_and_its_limit() {
        let cases = [
            (
                WriteError::Unwritable { entry: 3 },
                "unwritable",
                "entry 3 holds a character XML cannot hold",
            ),
            (
                WriteError::TooMany { limit: 5 },
                "too_many",
                "a sitemap holds at most 5 entries",
            ),
            (
                WriteError::TooLarge { limit: 9 },
                "too_large",
                "a sitemap is at most 9 bytes",
            ),
        ];
        for (error, kind, said) in cases {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), said);
            assert_eq!(error.said().id(), format!("crawl.write.{kind}"));
        }
    }
}
