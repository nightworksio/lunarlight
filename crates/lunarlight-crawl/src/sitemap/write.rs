//! A sitemap, written.

use std::collections::HashSet;

use lunarlight_xml::Escape;

use super::{IMAGE_NAMESPACE, MOST_ENTRIES, MOST_IMAGES, MOST_SITEMAP_BYTES, NAMESPACE, Sitemap};
use crate::error::WriteError;

/// What every sitemap starts with.
const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

/// Writes `sitemap` as the protocol writes it.
pub(super) fn write(sitemap: &Sitemap) -> Result<String, WriteError> {
    let (root, item) = if sitemap.index {
        ("sitemapindex", "sitemap")
    } else {
        ("urlset", "url")
    };
    let mut seen = HashSet::new();
    let mut lines = String::new();
    let mut written = 0_usize;
    let mut pictured = false;
    for (at, entry) in sitemap.entries.iter().enumerate() {
        if entry.loc.is_empty() || !seen.insert(entry.loc.as_str()) {
            continue;
        }
        written = written.saturating_add(1);
        if written > MOST_ENTRIES {
            return Err(WriteError::TooMany {
                limit: MOST_ENTRIES,
            });
        }
        let mut line = Line {
            written: String::new(),
            entry: at,
        };
        line.tag("", item);
        line.element("loc", &entry.loc)?;
        line.optional("lastmod", entry.lastmod.as_deref())?;
        if !sitemap.index {
            line.optional("changefreq", entry.changefreq.as_deref())?;
            line.optional("priority", entry.priority.as_deref())?;
            let mut shown = HashSet::new();
            let images = entry
                .images
                .iter()
                .filter(|image| !image.is_empty() && shown.insert(image.as_str()))
                .take(MOST_IMAGES);
            for image in images {
                pictured = true;
                line.written.push_str("<image:image>");
                line.element("image:loc", image)?;
                line.written.push_str("</image:image>");
            }
        }
        line.tag("/", item);
        lines.push_str("  ");
        lines.push_str(&line.written);
        lines.push('\n');
    }
    let images = if pictured {
        format!(" xmlns:image=\"{IMAGE_NAMESPACE}\"")
    } else {
        String::new()
    };
    let text = format!("{DECLARATION}<{root} xmlns=\"{NAMESPACE}\"{images}>\n{lines}</{root}>\n");
    if text.len() > MOST_SITEMAP_BYTES {
        return Err(WriteError::TooLarge {
            limit: MOST_SITEMAP_BYTES,
        });
    }
    Ok(text)
}

/// The line of one entry, being written.
struct Line {
    written: String,
    /// Where the entry is in the list, which a refusal names.
    entry: usize,
}

impl Line {
    /// Writes the element `name` that holds `text`, escaped so that it
    /// reads back as it is and closes nothing: `>` is written as a
    /// reference too, as a sitemap's readers that are not XML readers look
    /// for its tags in the text.
    fn element(&mut self, name: &str, text: &str) -> Result<(), WriteError> {
        let escaped = Escape::new()
            .greater(true)
            .text(text)
            .map_err(|_| WriteError::Unwritable { entry: self.entry })?;
        self.tag("", name);
        self.written.push_str(&escaped);
        self.tag("/", name);
        Ok(())
    }

    /// Writes the tag that opens the element `name`, or with `close` `/`
    /// the one that closes it.
    fn tag(&mut self, close: &str, name: &str) {
        self.written.push('<');
        self.written.push_str(close);
        self.written.push_str(name);
        self.written.push('>');
    }

    /// Writes the element `name` where `text` is there and says something.
    fn optional(&mut self, name: &str, text: Option<&str>) -> Result<(), WriteError> {
        match text {
            Some(text) if !text.is_empty() => self.element(name, text),
            _ => Ok(()),
        }
    }
}
