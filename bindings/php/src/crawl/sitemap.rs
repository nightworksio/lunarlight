//! `Lunarlight\Crawl\Sitemap` and each `Entry` of it.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::{Limits, SitemapError, WriteError};
use crate::failure;
use crate::number::whole;
use crate::thrown::made_by_factories;

/// An entry of a sitemap, a page, or of a sitemap index, a sitemap: its
/// address and what the file says of it. Each text is as the file writes
/// it, its white space trimmed; nothing is checked of what it says.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\Entry")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Entry(lunarlight_crawl::Entry);

#[php_impl]
impl Entry {
    /// The entry of the address `loc`, which says nothing more.
    pub fn __construct(loc: &str) -> Self {
        Self(lunarlight_crawl::Entry::new(loc))
    }

    /// The same entry, saying when its page or sitemap last changed.
    pub fn with_lastmod(&self, lastmod: &str) -> Self {
        Self(self.0.clone().with_lastmod(lastmod))
    }

    /// The same entry, saying how often its page changes.
    pub fn with_changefreq(&self, changefreq: &str) -> Self {
        Self(self.0.clone().with_changefreq(changefreq))
    }

    /// The same entry, saying how its page ranks among the site's.
    pub fn with_priority(&self, priority: &str) -> Self {
        Self(self.0.clone().with_priority(priority))
    }

    /// The same entry, with the address of an image on its page after the
    /// ones it has.
    pub fn with_image(&self, image: &str) -> Self {
        Self(self.0.clone().with_image(image))
    }

    /// Its address.
    #[php(getter)]
    pub fn get_loc(&self) -> String {
        self.0.loc().to_owned()
    }

    /// When its page or sitemap last changed, where it says.
    #[php(getter)]
    pub fn get_lastmod(&self) -> Option<String> {
        self.0.lastmod().map(str::to_owned)
    }

    /// How often its page changes, where it says. An index does not write
    /// it.
    #[php(getter)]
    pub fn get_changefreq(&self) -> Option<String> {
        self.0.changefreq().map(str::to_owned)
    }

    /// How its page ranks among the site's, where it says. An index does
    /// not write it.
    #[php(getter)]
    pub fn get_priority(&self) -> Option<String> {
        self.0.priority().map(str::to_owned)
    }

    /// The addresses of the images on its page, in order. An index does
    /// not write them.
    #[php(getter)]
    pub fn get_images(&self) -> Vec<String> {
        self.0.images().to_vec()
    }
}

/// A sitemap of pages, or a sitemap index of sitemaps, read from a site or
/// to be written for one. Only its factories make one.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\Sitemap")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Sitemap(lunarlight_crawl::Sitemap);

#[php_impl]
impl Sitemap {
    /// The most entries of a sitemap that is written, as the protocol has it.
    const MOST_ENTRIES: i64 = 50_000;

    /// The most bytes of a sitemap that is written, as the protocol has it:
    /// 50 MiB.
    const MOST_SITEMAP_BYTES: i64 = 52_428_800;

    /// The sitemap the bytes `bytes` are, read within `limits`, or the
    /// reader's own: a `urlset`, whose entries are its `url`s, or a
    /// `sitemapindex`, whose entries are its `sitemap`s. Elements are told
    /// by their local names, an entry with no `loc` is counted in
    /// `$skipped`, and no document type is read.
    ///
    /// # Errors
    ///
    /// A `SitemapError` of `Reason::TooLarge` for bytes past
    /// `Limits::mostSitemapBytes()`, `Reason::Encoding` for bytes that are
    /// not UTF-8, `Reason::Xml` for a text that is not XML,
    /// `Reason::TooDeep` for elements nested too deep,
    /// `Reason::NotASitemap` for a root that is neither, and
    /// `Reason::TooMany` for more entries than `Limits::mostEntries()`.
    pub fn read(bytes: BinarySlice<u8>, limits: Option<&Limits>) -> Result<Self, PhpException> {
        lunarlight_crawl::Sitemap::read(bytes.into(), Limits::or_own(limits))
            .map(Self)
            .map_err(SitemapError::thrown)
    }

    /// A sitemap of the pages `entries`, to be written.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry is not an `Entry`.
    pub fn urls(entries: &ZendHashTable) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_crawl::Sitemap::urls(listed(entries)?)))
    }

    /// A sitemap index of the sitemaps `entries`, to be written.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry is not an `Entry`.
    pub fn index(entries: &ZendHashTable) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_crawl::Sitemap::index(listed(entries)?)))
    }

    /// Whether it is a sitemap index, rather than a sitemap of pages.
    #[php(getter)]
    pub fn get_is_index(&self) -> bool {
        self.0.is_index()
    }

    /// Its entries, in order.
    #[php(getter)]
    pub fn get_entries(&self) -> Vec<Entry> {
        self.0.entries().iter().cloned().map(Entry).collect()
    }

    /// How many entries of the file had no address, and are none.
    #[php(getter)]
    pub fn get_skipped(&self) -> i64 {
        whole(self.0.skipped())
    }

    /// Whether `entry`'s address is within the site of this sitemap, read
    /// from `url`, as the sitemap protocol holds it: the same scheme, host
    /// and port, and for a page, a path under the directory the sitemap is
    /// in; an index lists sitemaps anywhere on its site. An address or a
    /// `url` that is no URL is within nothing. Reading keeps every entry,
    /// since a site's robots.txt may name another's sitemap, so whoever
    /// fetches what it lists asks this first and decides.
    pub fn within(&self, url: &str, entry: &Entry) -> bool {
        self.0.within(url, &entry.0)
    }

    /// It, written as the sitemap protocol writes it: UTF-8, with its
    /// declaration, its namespace, and each entry on a line of its own.
    /// Each address is listed once, the first time it is given; an entry
    /// with an empty address is none. A page's images are written with the
    /// image extension, each once, and every text is escaped so that it
    /// reads back as it was given and closes no element.
    ///
    /// # Errors
    ///
    /// A `WriteError` of `WriteReason::Unwritable` for an entry with a
    /// character no spelling makes XML, `WriteReason::TooMany` for more
    /// addresses than one sitemap holds, and `WriteReason::TooLarge` for
    /// more bytes: the caller splits the entries over several sitemaps and
    /// lists those in an index.
    pub fn write(&self) -> Result<String, PhpException> {
        self.0.write().map_err(WriteError::thrown)
    }
}

/// The crate's entries of the `Entry` objects `entries`, in order.
fn listed(entries: &ZendHashTable) -> Result<Vec<lunarlight_crawl::Entry>, PhpException> {
    entries
        .values()
        .map(|value| {
            value
                .extract::<ClassRef<Entry>>()
                .map(|entry| entry.0.clone())
                .ok_or_else(|| failure::type_error("an Entry was expected"))
        })
        .collect()
}
