//! `lunarlight_feed::read` never stops the process, every place an error
//! gives is within the text, and what it gives keeps its promises: every
//! link is a whole web address as the URL parser writes it, every link as
//! written says something, is trimmed, and is there wherever the link is,
//! and every text says something and starts and ends with no space, tab or
//! line end.
//!
//! The first byte chooses whether the feed has an address to read its links
//! against, so both ways are explored.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_feed::{Limits, Options, Text, read};
use lunarlight_url::Url;

fuzz_target!(|data: &[u8]| {
    let Some((choice, bytes)) = data.split_first() else {
        return;
    };
    let mut options = Options::new().limits(Limits::default().bytes(64 * 1024).depth(64));
    if choice & 1 == 1 {
        options = options.address("https://reader:pass@notes.example/blog/feed?token=hush");
    }
    let feed = match read(bytes, &options) {
        Ok(feed) => feed,
        Err(error) => {
            assert!(error.at() <= bytes.len(), "{error:?}");
            assert!(error.line() >= 1, "{error:?}");
            return;
        }
    };
    let links = feed
        .link()
        .into_iter()
        .chain(feed.entries().iter().filter_map(|entry| entry.link()));
    for link in links {
        let url = Url::parse(link).expect("a link is a whole URL");
        assert!(matches!(url.scheme(), "http" | "https"), "{link}");
        assert_eq!(url.expose_href(), link);
    }
    let texts = feed
        .title()
        .into_iter()
        .chain(feed.entries().iter().flat_map(|entry| {
            [entry.title(), entry.summary(), entry.content()]
                .into_iter()
                .flatten()
        }));
    for text in texts {
        held(text);
    }
    for entry in feed.entries() {
        if let Some(id) = entry.id() {
            assert!(!id.is_empty() && id.trim_ascii() == id, "{id:?}");
        }
        if let Some(written) = entry.written_link() {
            assert!(
                !written.is_empty() && written.trim() == written,
                "{written:?}"
            );
        }
        assert!(entry.link().is_none() || entry.written_link().is_some());
    }
});

/// A text says something, and is trimmed.
fn held(text: &Text) {
    let value = text.as_str();
    assert!(!value.is_empty());
    assert_eq!(value.trim_ascii(), value);
}
