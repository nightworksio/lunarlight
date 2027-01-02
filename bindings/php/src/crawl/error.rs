//! `Lunarlight\Crawl\SitemapError` and its `Reason`, and `WriteError` and
//! its `WriteReason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_crawl::{Error, Kind};

use crate::entries::runtime_exception;
use crate::failure;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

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
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crawl\\SitemapError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct SitemapError {
    reason: Reason,
    refusal: Error,
}

/// A refusal of a sitemap too large, which PHP never makes of a final class
/// of an extension with no constructor.
impl Default for SitemapError {
    fn default() -> Self {
        Self {
            reason: Reason::default(),
            refusal: Error::new(
                Kind::TooLarge {
                    most: lunarlight_crawl::SITEMAP_BYTES,
                },
                "",
                0,
            ),
        }
    }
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
        whole(self.refusal.at())
    }

    /// The line of the sitemap `$at` is on, counted from 1. It is no
    /// `$line`, which an exception holds for the line of PHP it was made
    /// on.
    #[php(getter)]
    pub fn get_sitemap_line(&self) -> i64 {
        whole(self.refusal.line())
    }

    /// The limit passed: for `Reason::TooLarge`, `Reason::TooDeep` and
    /// `Reason::TooMany` alone.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        match self.refusal.reason() {
            Kind::TooLarge { most: limit }
            | Kind::TooDeep { most: limit }
            | Kind::TooMany { most: limit } => Some(whole(limit)),
            _ => None,
        }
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
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    pub(crate) fn thrown(error: Error) -> PhpException {
        let unknown = error.kind();
        let made = Reason::try_from(error.kind()).ok().map(|reason| {
            let fields = Self {
                reason,
                refusal: error,
            };
            Made::of(fields, &error)
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it, with its line as the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for SitemapError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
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
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crawl\\WriteError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct WriteError {
    reason: WriteReason,
    refusal: lunarlight_crawl::WriteError,
}

/// An entry that cannot be written, which PHP never makes of a final class
/// of an extension with no constructor.
impl Default for WriteError {
    fn default() -> Self {
        Self {
            reason: WriteReason::default(),
            refusal: lunarlight_crawl::WriteError::Unwritable { entry: 0 },
        }
    }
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
        match self.refusal {
            lunarlight_crawl::WriteError::Unwritable { entry } => Some(whole(entry)),
            _ => None,
        }
    }

    /// The most entries or bytes of a sitemap: for `WriteReason::TooMany`
    /// and `WriteReason::TooLarge` alone.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        match self.refusal {
            lunarlight_crawl::WriteError::TooMany { most: limit }
            | lunarlight_crawl::WriteError::TooLarge { most: limit } => Some(whole(limit)),
            _ => None,
        }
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
        let unknown = error.kind();
        let made = WriteReason::try_from(error.kind()).ok().map(|reason| {
            let fields = Self {
                reason,
                refusal: error,
            };
            Made::of(fields, &error)
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A sitemap not written turns into the problem its reader sees, under the
/// code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for WriteError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
