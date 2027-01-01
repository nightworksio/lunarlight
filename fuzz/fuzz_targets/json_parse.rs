//! `lunarlight_json::parse` never stops the process, every place it gives
//! is within the text on a character's boundary, and it reads a text as
//! `serde_json` does: the same texts are JSON, and each says the same.
//!
//! The two differ only where this crate says so: it passes over a byte
//! order mark, keeps a number too large for a float as it is written, and
//! stops at its own depth. Such texts are not compared.
//!
//! Any bytes are read item by item as well, as a list and as an object whose
//! members are lists: what the whole reader reads, each item of it reads,
//! and each refusal is placed within what it is of.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{Itemised, Kind, Limits, Node, Options, Toward, Value, parse, parse_unique};
use serde_json::Value as Json;

fuzz_target!(|data: &[u8]| {
    itemised(data);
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
        // A span is in order, within the text and on character boundaries,
        // which is what `str::get` asks of a range.
        assert!(text.get(node.span()).is_some(), "{:?}", node.span());
        if let Some(key) = node.key() {
            assert!(text.get(key.span()).is_some(), "{:?}", key.span());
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
                let kept: Vec<Node<'_>> = object
                    .members()
                    .filter(|member| !member.is_shadowed())
                    .collect();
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

/// The bytes read item by item, as `Itemised` reads them.
fn itemised(data: &[u8]) {
    let small = Options::new().limits(Limits::default().bytes(4096).depth(16));
    for way in [&[][..], &[Toward::Each], &[Toward::Named("a")]] {
        let read = Itemised::of(data, &small, way, &["b"]);
        let outer = read
            .as_ref()
            .map_err(|error| *error)
            .and_then(Itemised::outer);
        let whole = std::str::from_utf8(data)
            .ok()
            .and_then(|text| parse_unique(text, &small).ok());
        match &outer {
            Ok(outer) => {
                for node in outer.nodes() {
                    assert!(outer.text().get(node.span()).is_some());
                }
            }
            Err(error) => {
                assert!(error.at() <= data.len(), "{error:?}");
                assert!(whole.is_none(), "{error:?}");
            }
        }
        for item in read.iter().flat_map(Itemised::items) {
            match item.read() {
                Ok(item) => assert!(matches!(item.root().value(), Value::Object(_))),
                Err(error) => {
                    assert!(error.at() <= item.bytes().len(), "{error:?}");
                    let list = error.reason() == Kind::NotAnObject;
                    assert!(list || whole.is_none(), "{error:?}");
                }
            }
        }
    }
}
