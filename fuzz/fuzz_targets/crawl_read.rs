//! `lunarlight_crawl` reads any text as a robots.txt and any bytes as a
//! sitemap without stopping the process, within its bounds, and writes
//! what it reads back as itself.
//!
//! The first byte of the input chooses limits that are the defaults or
//! small; the rest is the file, up to the first blank pair of lines,
//! `\n\n\n`, and after it the paths asked about, one a line.
//!
//! A robots.txt read is cut only where the text is past its bytes, and
//! skips no more rules than it has lines. Every path is answered: a rule
//! that decides is on a line the text has, allows only where the verdict
//! does, and a path is too long only where it is past a third of its
//! bound before it is encoded. A crawler no group names is answered the
//! same whichever way the groups are gathered. A 4xx allows every path,
//! and a 5xx none.
//!
//! A sitemap read holds no more entries than the limits, each with an
//! address, every text trimmed and none empty; it writes without a
//! refusal and reads back as its entries, each address once and its
//! images once each. A refusal is at a byte within the input.

#![no_main]

use std::collections::HashSet;

use libfuzzer_sys::fuzz_target;
use lunarlight_crawl::{Entry, Grouping, Limits, MOST_IMAGES, Robots, Sitemap, Verdict};

/// What a value that is read is trimmed of.
const SPACE: [char; 4] = [' ', '\t', '\n', '\r'];

/// The entries a sitemap read is written as: each address once, the first
/// kept, and each image once, at most `MOST_IMAGES` of them.
fn written(entries: &[Entry], index: bool) -> Vec<Entry> {
    let mut seen = HashSet::new();
    entries
        .iter()
        .filter(|entry| seen.insert(entry.loc().to_owned()))
        .map(|entry| {
            let mut kept = Entry::new(entry.loc());
            if let Some(lastmod) = entry.lastmod() {
                kept = kept.with_lastmod(lastmod);
            }
            if index {
                return kept;
            }
            if let Some(changefreq) = entry.changefreq() {
                kept = kept.with_changefreq(changefreq);
            }
            if let Some(priority) = entry.priority() {
                kept = kept.with_priority(priority);
            }
            let mut shown = HashSet::new();
            entry
                .images()
                .iter()
                .filter(|image| shown.insert(image.as_str()))
                .take(MOST_IMAGES)
                .fold(kept, |kept, image| kept.with_image(image.as_str()))
        })
        .collect()
}

fn robots(text: &str, paths: &str, limits: Limits) {
    let robots = Robots::read(text, limits);
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    assert_eq!(robots.cut(), body.len() > limits.most_bytes());
    let lines = text.split(['\n', '\r']).count();
    assert!(robots.skipped() <= lines);
    for name in ["examplebot/1.0", "*", ""] {
        let named = robots.agent(name, Grouping::Named);
        let merged = robots.agent(name, Grouping::Merged);
        assert_eq!(named.named(), merged.named());
        if !named.named() {
            assert_eq!(named.crawl_delay(), merged.crawl_delay());
        }
        for path in paths.lines() {
            let verdict = named.check(path);
            if let Some(rule) = verdict.rule() {
                assert!((1..=lines).contains(&rule.line()));
                assert!(!rule.pattern().is_empty());
                assert_eq!(rule.allows(), verdict.allowed());
            }
            // A byte is written as three at most once it is encoded.
            if matches!(verdict, Verdict::TooLong) {
                assert!(path.len() > limits.most_path_bytes() / 3);
            }
            if !named.named() {
                assert_eq!(merged.check(path), verdict);
            }
        }
    }
    let unavailable = Robots::answered(404, text, limits);
    let unreachable = Robots::answered(503, text, limits);
    for path in paths.lines() {
        assert!(unavailable.allows("examplebot", path));
        assert!(!unreachable.allows("examplebot", path));
    }
}

fn sitemap(bytes: &[u8], limits: Limits) {
    let read = match Sitemap::read(bytes, limits) {
        Ok(read) => read,
        Err(error) => {
            assert!(error.at() <= bytes.len());
            return;
        }
    };
    assert!(read.entries().len() <= limits.most_entries());
    for entry in read.entries() {
        let texts = [entry.loc()]
            .into_iter()
            .chain(entry.lastmod())
            .chain(entry.changefreq())
            .chain(entry.priority())
            .chain(entry.images().iter().map(String::as_str));
        for text in texts {
            assert!(!text.is_empty());
            assert_eq!(text.trim_matches(SPACE), text);
        }
        if read.is_index() {
            assert!(entry.changefreq().is_none() && entry.priority().is_none());
            assert!(entry.images().is_empty());
        }
    }
    let text = read.write().expect("a sitemap read writes");
    let again = Sitemap::read(text.as_bytes(), Limits::new()).expect("a sitemap written reads");
    assert_eq!(again.is_index(), read.is_index());
    assert_eq!(again.skipped(), 0);
    assert_eq!(again.entries(), written(read.entries(), read.is_index()));
}

fuzz_target!(|data: &[u8]| {
    let Some((&choices, bytes)) = data.split_first() else {
        return;
    };
    let limits = if choices & 1 != 0 {
        Limits::new()
            .bytes(256)
            .rules(8)
            .rule_bytes(24)
            .wildcards(2)
            .path_bytes(32)
            .steps(64)
            .sitemap_bytes(512)
            .entries(4)
    } else {
        Limits::new()
    };
    sitemap(bytes, limits);
    if let Ok(text) = std::str::from_utf8(bytes) {
        let (file, paths) = text.split_once("\n\n\n").unwrap_or((text, ""));
        robots(file, paths, limits);
    }
});
