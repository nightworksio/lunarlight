//! `lunarlight_json::Pointer` reads any text without stopping the process,
//! and every value of any document is found by the pointer that names it.
//!
//! The first line is the pointer and the rest is the document. A text is a
//! pointer where RFC 6901 says so, within the limits, and is written as it
//! was read, as it has one spelling; a refusal is at a byte of the text. A
//! value a pointer finds is named by that pointer. The pointer of every
//! value, written and read again, finds that value, unless a later member of
//! the same key hides it or what holds it, and then finds another or none.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{Limits, Node, Options, Pointer, PointerKind, parse};

/// How many values of a document are looked for: each is looked for among
/// the members of everything that holds it.
const MOST: usize = 256;

/// Whether RFC 6901 reads `text` as a pointer of at most `depth` tokens.
fn is_pointer(text: &str, depth: usize) -> bool {
    (text.is_empty() || text.starts_with('/'))
        && text.matches('/').count() <= depth
        && text
            .split('~')
            .skip(1)
            .all(|after| after.starts_with(['0', '1']))
}

fn read(text: &str, limits: &Limits) -> Option<Pointer> {
    match Pointer::parse_within(text, limits) {
        Ok(pointer) => {
            assert!(is_pointer(text, limits.most_depth()), "{text:?}");
            assert_eq!(pointer.to_string(), text);
            assert_eq!(pointer.is_root(), text.is_empty());
            assert_eq!(pointer.tokens().count(), text.matches('/').count());
            Some(pointer)
        }
        Err(error) => {
            assert!(error.at() <= text.len(), "{error:?}");
            if error.reason() == PointerKind::TooLong {
                assert!(text.len() > limits.most_bytes());
            } else {
                assert!(!is_pointer(text, limits.most_depth()), "{text:?}");
            }
            None
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let (named, text) = text.split_once('\n').unwrap_or((text, ""));
    // Small limits, so the fuzzer reaches them.
    read(named, &Limits::default().bytes(16).depth(3));
    let limits = Limits::default().bytes(4096).depth(32);
    let pointer = read(named, &limits);
    let Ok(document) = parse(text, &Options::new().limits(limits)) else {
        return;
    };
    let found = pointer
        .as_ref()
        .and_then(|pointer| document.pointed(pointer));
    if let Some(found) = found {
        assert_eq!(Some(found.pointer()), pointer);
    }
    for node in document.nodes().take(MOST) {
        let pointer = node.pointer();
        let written = pointer.to_string();
        assert_eq!(Pointer::parse(&written).as_ref(), Ok(&pointer), "{written}");
        let found = document.pointed(&pointer).map(|found| found.span());
        let hidden = std::iter::successors(Some(node), Node::parent).any(|node| node.is_shadowed());
        assert_eq!(found == Some(node.span()), !hidden, "{written}");
    }
});
