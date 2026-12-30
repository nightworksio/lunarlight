//! `lunarlight_markdown::parse` never stops the process, in any combination
//! of its syntaxes and front matter, and every place it gives is within the
//! text, on a character's boundary.
//!
//! A panic the parser would reach that `parse` does not refuse first is a
//! finding: it becomes a guarded case with a test in the crate. `parse`
//! catches such a panic where it unwinds, but libfuzzer's panic hook aborts
//! the process before it unwinds, so none is caught here and each is found.
//!
//! `lunarlight_markdown::links` reads what `parse` reads and refuses what it
//! refuses, and lists each link, image and reference of the tree once, in
//! the order they start, each within the text on a character's boundary
//! with its text within it, none starting in code or HTML, and each
//! reference leading where the first definition of its label says.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::mdast::Node;
use lunarlight_markdown::{Linked, Options, links, parse};

/// Holds the links read from `text` to the tree read from it: `starts` is
/// where each link, image and reference of the tree starts, in the order
/// they are written, and `closed` is where each code span, code block and
/// piece of HTML is.
fn check(text: &str, linked: &Linked, starts: &[usize], closed: &[std::ops::Range<usize>]) {
    let found: Vec<usize> = linked
        .links()
        .iter()
        .map(|link| link.span().start)
        .collect();
    assert_eq!(found, starts, "each link of the tree is listed once");
    assert!(
        found.is_sorted_by(|before, after| before < after),
        "{found:?}"
    );
    for link in linked.links() {
        let span = link.span();
        // A span is in order, within the text and on character boundaries,
        // which is what `str::get` asks of a range.
        assert!(text.get(span.clone()).is_some(), "{span:?}");
        if let Some(inner) = link.text() {
            assert!(text.get(inner.clone()).is_some(), "{inner:?}");
            assert!(
                span.start <= inner.start && inner.end <= span.end,
                "{inner:?} in {span:?}"
            );
        }
        let within = closed.iter().find(|code| code.contains(&span.start));
        assert!(within.is_none(), "{span:?} starts in {within:?}");
        assert_eq!(
            link.label().is_some(),
            link.kind().is_reference(),
            "{link:?}"
        );
        if let Some(label) = link.label() {
            let first = linked
                .definitions()
                .iter()
                .find(|defined| defined.label() == label);
            let leads = first.map(|defined| (defined.destination(), defined.title()));
            assert_eq!(leads, Some((link.destination(), link.title())), "{link:?}");
        }
    }
    for defined in linked.definitions() {
        assert!(text.get(defined.span()).is_some(), "{defined:?}");
    }
}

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
                // stack here either. The last child is pushed first, so
                // the nodes are met in the order they are written.
                let mut starts = Vec::new();
                let mut closed = Vec::new();
                let mut pending: Vec<&Node> = vec![document.tree()];
                while let Some(node) = pending.pop() {
                    let at = node.position().expect("every node has a place");
                    let span = at.start.offset..at.end.offset;
                    assert!(text.get(span.clone()).is_some(), "{span:?}");
                    match node {
                        Node::Link(_)
                        | Node::Image(_)
                        | Node::LinkReference(_)
                        | Node::ImageReference(_) => starts.push(span.start),
                        Node::InlineCode(_) | Node::Code(_) | Node::Html(_) => closed.push(span),
                        _ => {}
                    }
                    pending.extend(node.children().into_iter().flatten().rev());
                }
                let linked = links(text, &options).expect("what is parsed has its links read");
                check(text, &linked, &starts, &closed);
            }
            Err(error) => {
                assert!(error.at() <= text.len(), "{error:?}");
                let refused = links(text, &options).expect_err("what is refused has no links");
                assert_eq!(refused.reason(), error.reason());
            }
        }
    }
});
