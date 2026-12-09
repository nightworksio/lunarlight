//! `lunarlight_markdown::parse` never stops the process, in any combination
//! of its syntaxes and front matter, and every place it gives is within the
//! text, on a character's boundary.
//!
//! A panic the parser would reach that `parse` does not refuse first is a
//! finding: it becomes a guarded case with a test in the crate.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::mdast::Node;
use lunarlight_markdown::{Options, parse};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    for every in 0..8 {
        let mut options = Options::new();
        if every & 1 != 0 {
            options = options.gfm();
        }
        if every & 2 != 0 {
            options = options.mdx();
        }
        if every & 4 != 0 {
            options = options.front_matter();
        }
        match parse(text, &options) {
            Ok(document) => {
                if let Some(front) = document.front_matter() {
                    // A span is in order, within the text and on character
                    // boundaries, which is what `str::get` asks of a range.
                    assert!(text.get(front.whole()).is_some(), "{:?}", front.whole());
                    assert!(text.get(front.inner()).is_some(), "{:?}", front.inner());
                }
                // A walk of its own, so a deep tree does not overflow the
                // stack here either.
                let mut pending: Vec<&Node> = vec![document.tree()];
                while let Some(node) = pending.pop() {
                    let at = node.position().expect("every node has a place");
                    let span = at.start.offset..at.end.offset;
                    assert!(text.get(span.clone()).is_some(), "{span:?}");
                    pending.extend(node.children().into_iter().flatten());
                }
            }
            Err(error) => assert!(error.at() <= text.len(), "{error:?}"),
        }
    }
});
