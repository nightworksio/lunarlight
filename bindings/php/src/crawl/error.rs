//! `Lunarlight\Crawl\SitemapError` and its `Reason`, and `WriteError` and
//! its `WriteReason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::entries::runtime_exception;
use crate::failure;
use crate::php::whole;
use crate::thrown::{Made, made_by_factories};

/// Why a sitemap was refused, by the name each has in every language. An
/// object PHP makes with no constructor holds the first, which PHP never
/// makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crawl\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The bytes are more than the limits read, and none of them was read.
    #[default]
    #[php(value = "too_large")]
    TooLarge,
    /// The bytes are not UTF-8, which the sitemap protocol asks a sitemap
    /// to be written in.
    #[php(value = "encoding")]
    Encoding,
    /// The text is not XML that is read: a document type, an entity XML
    /// does not define, or an element left open among them.
    #[php(value = "xml")]
    Xml,
    /// Elements nest deeper than a sitemap's do.
    #[php(value = "too_deep")]
    TooDeep,
    /// The root element is neither a `urlset` nor a `sitemapindex`: an
    /// HTML page, a feed, or another document a server answered a
    /// sitemap's address with.
    #[php(value = "not_a_sitemap")]
    NotASitemap,
    /// The sitemap holds more entries than the limits read.
    #[php(value = "too_many")]
    TooMany,
}

/// Why a sitemap was refused, and where: the reason, the byte and its line,
/// and the limit it passed. It holds nothing of the sitemap, as an address
/// in one may carry what its site never meant to show.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\SitemapError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct SitemapError {
    reason: Reason,
    at: usize,
    line: usize,
    limit: Option<usize>,
}

#[php_impl]
impl SitemapError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// Where it is, in bytes from the start of the sitemap: the root
    /// element that is no sitemap's, the entry past the limit, the first
    /// byte that is not UTF-8, or the first byte past the limit of bytes.
    /// Where an error of the XML is, is the reader's to say.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.at)
    }

    /// The line of the sitemap `$at` is on, counted from 1. It is no
    /// `$line`, which an exception holds for the line of PHP it was made
    /// on.
    #[php(getter)]
    pub fn get_sitemap_line(&self) -> i64 {
        whole(self.line)
    }

    /// The limit passed: for `Reason::TooLarge`, `Reason::TooDeep` and
    /// `Reason::TooMany` alone.
    #[php(getter)]
    pub fn get_limit(&self) -> Option<i64> {
        self.limit.map(whole)
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl SitemapError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's
    /// own crate makes: it is made before it is known to be needed, as a
    /// closure for it would be code no refusal runs.
    pub(crate) fn thrown(error: lunarlight_crawl::Error) -> PhpException {
        let unknown = failure::failed(
            "the crate refused for a reason PHP has no case for",
            error.kind(),
        );
        let limit = match error.reason() {
            lunarlight_crawl::Kind::TooLarge { limit }
            | lunarlight_crawl::Kind::TooDeep { limit }
            | lunarlight_crawl::Kind::TooMany { limit } => Some(limit),
            _ => None,
        };
        let made = Reason::try_from(error.kind()).ok().map(|reason| {
            let fields = Self {
                reason,
                at: error.at(),
                line: error.line(),
                limit,
            };
            Made::new(fields, error.to_string())
        });
        made.map_or(unknown, Made::thrown)
    }
}

/// Why a sitemap was not written, by the name each has in every language.
/// An object PHP makes with no constructor holds the first, which PHP never
/// makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crawl\\WriteReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WriteReason {
    /// A text of an entry holds a character no spelling makes XML: a
    /// control character other than a tab, a line feed or a carriage
    /// return, or `U+FFFE` or `U+FFFF`.
    #[default]
    #[php(value = "unwritable")]
    Unwritable,
    /// There are more entries than the protocol lets one sitemap hold,
    /// once each address is listed once.
    #[php(value = "too_many")]
    TooMany,
    /// The sitemap would be larger than the protocol lets one be.
    #[php(value = "too_large")]
    TooLarge,
}

/// Why a sitemap was not written: the reason, and the entry at fault or
/// the limit passed. It names the entry by where it is in the list it was
/// handed, and holds nothing of it.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\WriteError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct WriteError {
    reason: WriteReason,
    entry: Option<usize>,
    limit: Option<usize>,
}

#[php_impl]
impl WriteError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> WriteReason {
        self.reason
    }

    /// Where the entry is in the list, counted from 0: for
    /// `WriteReason::Unwritable` alone.
    #[php(getter)]
    pub fn get_entry(&self) -> Option<i64> {
        self.entry.map(whole)
    }

    /// The most entries or bytes of a sitemap: for `WriteReason::TooMany`
    /// and `WriteReason::TooLarge` alone.
    #[php(getter)]
    pub fn get_limit(&self) -> Option<i64> {
        self.limit.map(whole)
    }

    /// What is wrong.
    pub fn reason(&self) -> WriteReason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl WriteError {
    /// The crate's refusal, to be thrown, as `SitemapError::thrown` throws
    /// one.
    pub(crate) fn thrown(error: lunarlight_crawl::WriteError) -> PhpException {
        let unknown = failure::failed(
            "the crate refused for a reason PHP has no case for",
            error.kind(),
        );
        let (entry, limit) = match error {
            lunarlight_crawl::WriteError::Unwritable { entry } => (Some(entry), None),
            lunarlight_crawl::WriteError::TooMany { limit }
            | lunarlight_crawl::WriteError::TooLarge { limit } => (None, Some(limit)),
            _ => (None, None),
        };
        let made = WriteReason::try_from(error.kind()).ok().map(|reason| {
            let fields = Self {
                reason,
                entry,
                limit,
            };
            Made::new(fields, error.to_string())
        });
        made.map_or(unknown, Made::thrown)
    }
}
