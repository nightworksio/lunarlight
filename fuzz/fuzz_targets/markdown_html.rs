//! `lunarlight_markdown::html` never stops the process, in any of its
//! four forms, and refuses HTML only for its size or its depth. Text read
//! flattened is the text, where the text is not refused. One line
//! is one line, with single spaces between its words. The Markdown, read
//! as Markdown, holds no HTML and no link but to the web or to mail,
//! whatever the HTML said. Of text that holds no tag, a reader of the
//! Markdown finds the words the HTML says, so no `&` written in it reads as
//! a reference the HTML did not hold, and none is shown escaped. No form
//! writes a carriage return or a NUL, which a browser shows as a space and
//! as nothing, and Markdown reads as a line's end and as U+FFFD.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::mdast::Node;
use lunarlight_markdown::{Error, Kind, Limits, Options, html, parse};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let limits = Limits::default();
    // Plain text holds no control a terminal acts on: of C0 and C1, a tab
    // and a line feed alone.
    let quiet = |text: &str| {
        !text
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\t' | '\n'))
    };
    let within = |error: &Error| {
        assert!(
            matches!(error.reason(), Kind::TooLarge { .. } | Kind::TooDeep { .. }),
            "{error:?}"
        );
    };
    let flattened = html::text_flattened(text, limits.most_depth());
    assert!(quiet(&flattened), "{flattened:?}");
    let shallow = html::text_flattened(text, 2);
    assert!(quiet(&shallow), "{shallow:?}");
    match html::text(text, limits) {
        Ok(shown) => {
            assert!(quiet(&shown), "{shown:?}");
            assert_eq!(flattened, shown);
        }
        Err(error) => {
            within(&error);
            assert!(error.at() <= text.len(), "{error:?}");
        }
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
    assert!(!markdown.contains(['\r', '\0']), "{markdown:?}");
    let plain = !text.contains('<')
        && text
            .bytes()
            .all(|byte| byte == b' ' || (0x21..0x7f).contains(&byte));
    match parse(&markdown, &Options::new()) {
        Ok(document) => {
            // A walk of its own, so a deep tree does not overflow the
            // stack here.
            let mut pending: Vec<&Node> = vec![document.tree()];
            let mut read = String::new();
            while let Some(node) = pending.pop() {
                if let Node::Text(piece) = node {
                    read.push_str(&piece.value);
                }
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
                // Children in their order, the first popped first.
                pending.extend(node.children().into_iter().flatten().rev());
            }
            if plain && let Ok(line) = html::line(text, limits) {
                let words = |said: &str| said.split_whitespace().collect::<Vec<_>>().join(" ");
                assert_eq!(words(&read), words(&line), "{markdown:?}");
            }
        }
        // Markdown may nest deeper than the HTML it is written from, by
        // the paragraph and the text within each element.
        Err(error) => within(&error),
    }
});
