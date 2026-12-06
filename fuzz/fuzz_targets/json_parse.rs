//! `lunarlight_json::parse` never stops the process, every place it gives
//! is within the text on a character's boundary, and it reads a text as
//! `serde_json` does: the same texts are JSON, and each says the same.
//!
//! The two differ only where this crate says so: it passes over a byte
//! order mark, keeps a number too large for a float as it is written, and
//! stops at its own depth. Such texts are not compared.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{Kind, Node, Options, Value, parse};
use serde_json::Value as Json;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let ours = parse(text, &Options::new());
    let document = match ours {
        Ok(document) => document,
        Err(error) => {
            assert!(error.at() <= text.len(), "{error:?}");
            if matches!(error.reason(), Kind::TooDeep { .. }) {
                return;
            }
            if !text.starts_with('\u{feff}') {
                assert!(serde_json::from_str::<Json>(text).is_err(), "{error:?}");
            }
            return;
        }
    };
    for node in document.nodes() {
        within(text, node.span().start, node.span().end);
        if let Some(key) = node.key() {
            within(text, key.span().start, key.span().end);
            assert_eq!(key.raw(), &text[key.span()]);
        }
        // A value alone is the value it is within the document.
        let alone = parse(node.raw(), &Options::new()).expect("a value reads alone");
        assert_eq!(kind(&alone.root()), kind(&node));
    }
    if text.starts_with('\u{feff}') {
        return;
    }
    let theirs = match serde_json::from_str::<Json>(text) {
        Ok(theirs) => theirs,
        Err(error) => {
            let said = error.to_string();
            assert!(
                said.contains("recursion limit") || said.contains("number out of range"),
                "serde_json refuses what is read: {said}"
            );
            return;
        }
    };
    // A walk of its own, so a deep tree does not overflow the stack here.
    let mut pending = vec![(document.root(), &theirs)];
    while let Some((node, json)) = pending.pop() {
        match (node.value(), json) {
            (Value::Null, Json::Null) | (Value::Number(_), Json::Number(_)) => {}
            (Value::Bool(ours), Json::Bool(theirs)) => assert_eq!(ours, *theirs),
            (Value::String(ours), Json::String(theirs)) => assert_eq!(ours, theirs),
            (Value::Array(array), Json::Array(items)) => {
                assert_eq!(array.len(), items.len());
                pending.extend(array.items().zip(items));
            }
            (Value::Object(object), Json::Object(members)) => {
                let kept: Vec<Node<'_>> =
                    object.members().filter(|member| !member.is_shadowed()).collect();
                assert_eq!(kept.len(), members.len());
                for member in kept {
                    let name = member.key().expect("a member has a key").name();
                    pending.push((member, &members[name]));
                }
            }
            (ours, theirs) => panic!("{ours:?} is read as {theirs}"),
        }
    }
});

fn kind(node: &Node<'_>) -> &'static str {
    match node.value() {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Holds a range to the text: in order, within it, on character boundaries.
fn within(text: &str, start: usize, end: usize) {
    assert!(start <= end && end <= text.len(), "{start}..{end}");
    assert!(text.is_char_boundary(start) && text.is_char_boundary(end), "{start}..{end}");
}
