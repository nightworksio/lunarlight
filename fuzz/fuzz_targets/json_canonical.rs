//! What `lunarlight_json` writes in RFC 8785's one way keeps its promises,
//! whatever text it was read from.
//!
//! The first byte says what becomes of an integer no double holds, and the
//! rest is the document. What is written says the value that was read: the
//! same members in the order of their UTF-16 code units, and the double each
//! number reads as. It is the same when it is read and written again, and
//! holds the canonical text of each value of the document's own. The value
//! handed over as `serde_json`'s is written alike where it holds no number
//! `serde_json` reads apart. A refusal is at a byte of
//! the text and for what has no canonical form: a key an object has twice, a
//! number past the largest double, or an integer that would change.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{Integers, Kind, Limits, Node, Options, Value, canonical, parse};

/// The members of an object in the order of their keys' UTF-16 code units,
/// which is the order RFC 8785 writes them in.
fn in_order(node: Node<'_>) -> Vec<Node<'_>> {
    let mut children: Vec<Node<'_>> = node.children().collect();
    if matches!(node.value(), Value::Object(_)) {
        children.sort_by_key(|member| member.name().encode_utf16().collect::<Vec<u16>>());
    }
    children
}

/// The double a number reads as, with one zero, as ECMAScript writes one.
fn double(raw: &str) -> f64 {
    raw.parse::<f64>()
        .expect("JSON spells a number as Rust does")
        + 0.0
}

fuzz_target!(|data: &[u8]| {
    let Some((&choice, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let integers = if choice & 1 == 0 {
        Integers::Exact
    } else {
        Integers::Rounded
    };
    let options = Options::new().limits(Limits::default().bytes(4096).depth(32));
    let Ok(document) = parse(text, &options) else {
        return;
    };
    let written = match document.canonical(integers) {
        Ok(written) => written,
        Err(error) => {
            assert!(error.at() <= text.len(), "{error:?}");
            match error.reason() {
                Kind::Repeated => assert!(document.duplicates().next().is_some()),
                Kind::Overflow => {}
                Kind::Inexact => assert_eq!(integers, Integers::Exact),
                other => panic!("{other:?} says nothing of a canonical form"),
            }
            return;
        }
    };

    // It may be longer than the text: `1e20` is written whole.
    let again = Options::new().limits(Limits::default().bytes(written.len()).depth(32));
    let read = parse(&written, &again).expect("what is canonical is JSON");
    assert_eq!(read.canonical(integers).as_ref(), Ok(&written));

    let mut pending = vec![(document.root(), read.root())];
    while let Some((before, after)) = pending.pop() {
        assert_eq!(before.name(), after.name());
        match (before.value(), after.value()) {
            (Value::Null, Value::Null) => {}
            (Value::Bool(before), Value::Bool(after)) => assert_eq!(before, after),
            (Value::String(before), Value::String(after)) => assert_eq!(before, after),
            (Value::Number(before), Value::Number(after)) => {
                assert_eq!(
                    double(before).to_bits(),
                    double(after).to_bits(),
                    "{before}"
                );
            }
            (Value::Array(_), Value::Array(_)) | (Value::Object(_), Value::Object(_)) => {
                let (before, after) = (in_order(before), after.children().collect::<Vec<_>>());
                assert_eq!(before.len(), after.len());
                pending.extend(before.into_iter().zip(after));
            }
            (before, after) => panic!("{before:?} is written as {after:?}"),
        }
    }
    for child in document.root().children() {
        let alone = child
            .canonical(integers)
            .expect("a part of what is written");
        assert!(written.contains(&alone), "{alone}");
    }

    let held = document
        .root()
        .to_serde()
        .expect("no number is past a double");
    let again = canonical(&held, integers);
    // `serde_json` reads a fraction and an integer past 64 bits as a double
    // beside the nearest, so a document with either is written otherwise.
    let whole = document.nodes().all(|node| match node.value() {
        Value::Number(raw) => raw.parse::<u64>().is_ok() || raw.parse::<i64>().is_ok(),
        _ => true,
    });
    if whole {
        assert_eq!(again.as_ref(), Ok(&written));
    }
});
