//! `lunarlight_markdown::html` never stops the process, in any of its
//! three forms, and refuses HTML only for its size or its depth. One line
//! is one line, with single spaces between its words. The Markdown, read
//! as Markdown, holds no HTML and no link but to the web or to mail,
//! whatever the HTML said.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::mdast::Node;
use lunarlight_markdown::{Error, Kind, Limits, Options, html, parse};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let limits = Limits::default();
    let within = |error: &Error| {
        assert!(
            matches!(error.reason(), Kind::TooLarge { .. } | Kind::TooDeep { .. }),
            "{error:?}"
        );
    };
    if let Err(error) = html::text(text, limits) {
        within(&error);
        assert!(error.at() <= text.len(), "{error:?}");
    }
    match html::line(text, limits) {
        Ok(line) => {
            let words: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(line, words.join(" "));
        }
        Err(error) => within(&error),
    }
    let markdown = match html::markdown(text, limits) {
        Ok(markdown) => markdown,
        Err(error) => return within(&error),
    };
    match parse(&markdown, &Options::new()) {
        Ok(document) => {
            // A walk of its own, so a deep tree does not overflow the
            // stack here.
            let mut pending: Vec<&Node> = vec![document.tree()];
            while let Some(node) = pending.pop() {
                match node {
                    Node::Html(_) => panic!("HTML in {markdown:?}"),
                    Node::Link(link) => assert!(
                        ["https://", "http://", "mailto:"]
                            .iter()
                            .any(|scheme| link.url.starts_with(scheme)),
                        "{:?} in {markdown:?}",
                        link.url
                    ),
                    _ => {}
                }
                pending.extend(node.children().into_iter().flatten());
            }
        }
        // Markdown may nest deeper than the HTML it is written from, by
        // the paragraph and the text within each element.
        Err(error) => within(&error),
    }
});
