//! Sitemaps and sitemap indexes, read through `lunarlight-xml` and written,
//! as the sitemap protocol writes them.

mod read;
#[cfg(test)]
mod tests;
mod within;
mod write;

use crate::error::{Error, WriteError};
use crate::limits::Limits;

/// The most bytes of a sitemap that is written, as the sitemap protocol has
/// it: 50 MiB, uncompressed.
pub const MOST_SITEMAP_BYTES: usize = 52_428_800;

/// The most entries of a sitemap that is written, as the sitemap protocol
/// has it.
pub const MOST_ENTRIES: usize = 50_000;

/// The most images written for one page: the most a search engine reads of
/// one.
pub const MOST_IMAGES: usize = 1000;

/// How deep a sitemap's elements nest when it is read. A sitemap's own are
/// three deep, `urlset`, `url` and `loc`, and the extensions add two, as an
/// image's `image:image` and `image:loc` do; what nests deeper is no
/// sitemap's.
pub const MOST_DEPTH: usize = 16;

/// The namespace of the sitemap protocol.
pub const NAMESPACE: &str = "http://www.sitemaps.org/schemas/sitemap/0.9";

/// The namespace of the image extension a page's images are written in.
pub const IMAGE_NAMESPACE: &str = "http://www.google.com/schemas/sitemap-image/1.1";

/// A page of a sitemap, or a sitemap of an index: its address, and what the
/// protocol lets a site say of it.
///
/// Each text is as the file writes it, its white space trimmed: when it
/// changed is a W3C datetime, how often it changes is one of the
/// protocol's words, and its priority a number from 0.0 to 1.0, each of
/// which a reader takes as a hint, so none is read further here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Entry {
    loc: String,
    lastmod: Option<String>,
    changefreq: Option<String>,
    priority: Option<String>,
    images: Vec<String>,
}

impl Entry {
    /// The entry of the address `loc`, which says nothing more.
    #[must_use]
    pub fn new(loc: impl Into<String>) -> Self {
        Self {
            loc: loc.into(),
            ..Self::default()
        }
    }

    /// The same entry, saying when its page or sitemap last changed.
    #[must_use]
    pub fn with_lastmod(self, lastmod: impl Into<String>) -> Self {
        Self {
            lastmod: Some(lastmod.into()),
            ..self
        }
    }

    /// The same entry, saying how often its page changes. An index does
    /// not write it.
    #[must_use]
    pub fn with_changefreq(self, changefreq: impl Into<String>) -> Self {
        Self {
            changefreq: Some(changefreq.into()),
            ..self
        }
    }

    /// The same entry, saying how its page ranks among the site's. An
    /// index does not write it.
    #[must_use]
    pub fn with_priority(self, priority: impl Into<String>) -> Self {
        Self {
            priority: Some(priority.into()),
            ..self
        }
    }

    /// The same entry, with the address of an image on its page after the
    /// ones it has. An index does not write it.
    #[must_use]
    pub fn with_image(mut self, image: impl Into<String>) -> Self {
        self.images.push(image.into());
        self
    }

    /// Its address.
    #[must_use]
    pub fn loc(&self) -> &str {
        &self.loc
    }

    /// When its page or sitemap last changed, where it says.
    #[must_use]
    pub fn lastmod(&self) -> Option<&str> {
        self.lastmod.as_deref()
    }

    /// How often its page changes, where it says.
    #[must_use]
    pub fn changefreq(&self) -> Option<&str> {
        self.changefreq.as_deref()
    }

    /// How its page ranks among the site's, where it says.
    #[must_use]
    pub fn priority(&self) -> Option<&str> {
        self.priority.as_deref()
    }

    /// The addresses of the images on its page, in order.
    #[must_use]
    pub fn images(&self) -> &[String] {
        &self.images
    }
}

/// A sitemap, which lists a site's pages, or a sitemap index, which lists
/// its sitemaps.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Sitemap {
    index: bool,
    entries: Vec<Entry>,
    skipped: usize,
}

impl Sitemap {
    /// The sitemap the bytes `bytes` are, read within `limits`: a `urlset`,
    /// whose entries are its `url`s, or a `sitemapindex`, whose entries are
    /// its `sitemap`s.
    ///
    /// The bytes are UTF-8, as the protocol asks, with a byte order mark or
    /// without. Elements are told by their local names, whatever prefix or
    /// namespace they are written with, as the readers a site writes for
    /// read them. An entry with no `loc`, or an empty one, is no entry, and
    /// [`skipped`](Self::skipped) counts it. No document type is read, and
    /// no entity XML does not define. White space before the XML declaration
    /// and `--` in a comment, which XML does not allow and real sitemaps
    /// have, are read past.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`](crate::Kind::TooLarge) for bytes past
    /// [`Limits::most_sitemap_bytes`], before any is read;
    /// [`Kind::Encoding`](crate::Kind::Encoding) for bytes that are not
    /// UTF-8; [`Kind::Xml`](crate::Kind::Xml) for a text that is not XML;
    /// [`Kind::TooDeep`](crate::Kind::TooDeep) for elements nested past
    /// [`MOST_DEPTH`]; [`Kind::NotASitemap`](crate::Kind::NotASitemap) for
    /// a root element that is neither; and
    /// [`Kind::TooMany`](crate::Kind::TooMany) for more entries than
    /// [`Limits::most_entries`].
    pub fn read(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        read::read(bytes, limits)
    }

    /// A sitemap of the pages `entries`, to be written.
    #[must_use]
    pub fn urls(entries: Vec<Entry>) -> Self {
        Self {
            index: false,
            entries,
            skipped: 0,
        }
    }

    /// A sitemap index of the sitemaps `entries`, to be written.
    #[must_use]
    pub fn index(entries: Vec<Entry>) -> Self {
        Self {
            index: true,
            entries,
            skipped: 0,
        }
    }

    /// Whether it is an index, listing sitemaps, rather than a sitemap
    /// listing pages.
    #[must_use]
    pub const fn is_index(&self) -> bool {
        self.index
    }

    /// Its entries, in order.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// How many entries a sitemap that was read had with no address.
    #[must_use]
    pub const fn skipped(&self) -> usize {
        self.skipped
    }

    /// Whether `entry`'s address is within the site of this sitemap, read
    /// from `url`, as the sitemap protocol holds an address to it: the same
    /// scheme, host and port, and for a page, a path under the directory
    /// the sitemap is in, so that one at `https://shop.example/catalog/sitemap.xml`
    /// lists `https://shop.example/catalog/` and what is under it. An index
    /// lists sitemaps anywhere on its site. An address or a `url` that is
    /// no URL is within nothing.
    ///
    /// Reading keeps every entry, since a site may list another's pages
    /// where that site's robots.txt names the sitemap. Whoever fetches what
    /// a sitemap lists asks this first, and decides what to do with an
    /// address that is not within: otherwise a sitemap points the crawler
    /// at any host it names.
    #[must_use]
    pub fn within(&self, url: &str, entry: &Entry) -> bool {
        within::within(url, entry.loc(), self.index)
    }

    /// It, written as the sitemap protocol writes it: UTF-8, with its
    /// declaration, its namespace, and each entry on a line of its own.
    ///
    /// Each address is listed once, the first time it is given; an entry
    /// with an empty address is none. A page's images are written with the
    /// image extension, each once and at most [`MOST_IMAGES`], and its
    /// namespace is declared only in a sitemap that has one. A text is
    /// escaped so that it reads back as it was given and can close no
    /// element: `&`, `<`, `>` and a carriage return are written as
    /// references. An empty text of an entry is not written.
    ///
    /// # Errors
    ///
    /// [`WriteError::Unwritable`] for an entry with a character no spelling
    /// makes XML, [`WriteError::TooMany`] for more than [`MOST_ENTRIES`]
    /// addresses, and [`WriteError::TooLarge`] for more than
    /// [`MOST_SITEMAP_BYTES`] written: the caller splits the entries over
    /// several sitemaps and lists those in an index.
    pub fn write(&self) -> Result<String, WriteError> {
        write::write(self)
    }
}
