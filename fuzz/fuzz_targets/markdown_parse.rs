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
                    within(text, front.whole().start, front.whole().end);
                    within(text, front.inner().start, front.inner().end);
                }
                // A walk of its own, so a deep tree does not overflow the
                // stack here either.
                let mut pending: Vec<&Node> = vec![document.tree()];
                while let Some(node) = pending.pop() {
                    let at = node.position().expect("every node has a place");
                    within(text, at.start.offset, at.end.offset);
                    pending.extend(node.children().into_iter().flatten());
                }
            }
            Err(error) => assert!(error.at() <= text.len(), "{error:?}"),
        }
    }
});

/// Holds a range to the text: in order, within it, on character boundaries.
fn within(text: &str, start: usize, end: usize) {
    assert!(start <= end && end <= text.len(), "{start}..{end}");
    assert!(text.is_char_boundary(start) && text.is_char_boundary(end), "{start}..{end}");
}
