//! A sitemap's bytes, read.
//!
//! The document is read an event at a time, and each element in its root
//! is read whole as it comes and let go of once its entry is taken, so a
//! sitemap of fifty thousand pages is never held as one tree.

use lunarlight_xml::{Element, Event, Options, Reader};

use super::{Entry, MOST_DEPTH, Sitemap};
use crate::error::{Error, Kind, from_xml};
use crate::limits::Limits;

/// The white space XML trims around a value it reads as a word.
const SPACE: [char; 4] = [' ', '\t', '\n', '\r'];

/// Reads `bytes` as a sitemap or a sitemap index, within `limits`.
pub(super) fn read(bytes: &[u8], limits: Limits) -> Result<Sitemap, Error> {
    let most = limits.most_sitemap_bytes();
    if bytes.len() > most {
        let read = bytes.get(..most).unwrap_or(bytes);
        return Err(Error::in_bytes(Kind::TooLarge { limit: most }, read, most));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|error| Error::in_bytes(Kind::Encoding, bytes, error.valid_up_to()))?;
    let mut reader = Reader::new(text, Options::new(MOST_DEPTH));
    // The XML reader refuses a text that ends with no element, so its end
    // is not read before a root; were it, the text would be no sitemap.
    let rootless = || Error::new(Kind::NotASitemap, text, text.len());
    let root = loop {
        match reader.read() {
            Ok(Event::Start(root)) => break root,
            Ok(event) if !matches!(event, Event::Eof) => {}
            read => {
                return Err(read
                    .err()
                    .map_or_else(rootless, |error| from_xml(error, text)));
            }
        }
    };
    let index = match root.local() {
        "urlset" => false,
        "sitemapindex" => true,
        _ => return Err(Error::new(Kind::NotASitemap, text, root.start_tag().start)),
    };
    let named = if index { "sitemap" } else { "url" };
    let mut sitemap = Sitemap {
        index,
        entries: Vec::new(),
        skipped: 0,
    };
    let mut seen = 0_usize;
    loop {
        match reader.read().map_err(|error| from_xml(error, text))? {
            // Every element the loop is handed is in the root: those within
            // one are read with it.
            Event::Start(element) => {
                let element = reader
                    .complete(element)
                    .map_err(|error| from_xml(error, text))?;
                if element.local() != named {
                    continue;
                }
                seen = seen.saturating_add(1);
                if seen > limits.most_entries() {
                    let limit = limits.most_entries();
                    let at = element.start_tag().start;
                    return Err(Error::new(Kind::TooMany { limit }, text, at));
                }
                match entry(&element, index) {
                    Some(entry) => sitemap.entries.push(entry),
                    None => sitemap.skipped = sitemap.skipped.saturating_add(1),
                }
            }
            Event::Eof => return Ok(sitemap),
            Event::End(_)
            | Event::Text(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::Instruction(_)
            | Event::Doctype(_)
            | Event::Stray(_) => {}
        }
    }
}

/// The entry `element` is, or none where it has no address. An index's
/// entry says where its sitemap is and when it changed, and nothing else.
fn entry(element: &Element<'_>, index: bool) -> Option<Entry> {
    let loc = said(element, "loc")?;
    let page = |name: &str| if index { None } else { said(element, name) };
    let images = if index {
        Vec::new()
    } else {
        element
            .children_named("image")
            .filter_map(|image| said(image, "loc"))
            .collect()
    };
    Some(Entry {
        loc,
        lastmod: said(element, "lastmod"),
        changefreq: page("changefreq"),
        priority: page("priority"),
        images,
    })
}

/// The text of the first element named `name` in `element`, its white space
/// trimmed, or none where there is no such element or it says nothing.
fn said(element: &Element<'_>, name: &str) -> Option<String> {
    let text = element.child(name)?.own_text();
    let trimmed = text.trim_matches(SPACE);
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}
