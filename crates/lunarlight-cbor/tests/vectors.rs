//! The shared vectors of `vectors/cbor/`, run through this crate.
//!
//! They hold what CBOR in deterministic form reads as, and why
//! anything else is refused: RFC 8949's own examples, each rule of the
//! deterministic form, each bound, and a credential's key and an attestation
//! object from the Web Authentication specification's test vectors.
//!
//! # The shapes
//!
//! `input` is `{ "hex", "limits" }`: the bytes in lower-case hex, and
//! where it is given, `{ "bytes", "depth", "items" }`, any of which left
//! out is the reader's own (65 536, 16 and 4096).
//!
//! - `read/…`: one item, with nothing after it.
//! - `prefix/…`: the item the bytes begin with, whatever follows it.
//!
//! `expect` is `{ "ok": { "value", "length" } }`: the item, and how many
//! bytes it is written in. A value is one of `{ "integer": "<decimal>" }`
//! (a string, since an integer runs from −2⁶⁴ to 2⁶⁴ − 1),
//! `{ "bytes": "<hex>" }`, `{ "text": <string> }`, `{ "array": [ … ] }`,
//! `{ "map": [ [ <key>, <value> ], … ] }` in the order written,
//! `{ "bool": <bool> }` or `{ "null": true }`.
//!
//! A refusal is `{ "error": <kind>, "at": <byte> }`, the byte counted from
//! 0, and `too_long` names none. One of a limit, `too_long`, `depth` and
//! `items`, has `most` beside it, what the limit was. The kinds are `too_long`, `truncated`,
//! `reserved`, `indefinite`, `not_minimal`, `tag`, `float`, `simple`,
//! `utf8`, `depth`, `items`, `unsorted`, `duplicate_key` and `trailing`.
//! Each item is asked in this order, and the first fault is the answer:
//! its head is read whole (`truncated`, then `reserved` for additional
//! information 28 to 30 and `indefinite` for 31); what it is is asked
//! (of major type 7, `float`, and `simple` for all but `false`, `true` and
//! `null`; of the others, `not_minimal`, and then `tag`); it is counted
//! (`items`); a map or an array is held to the depth (`depth`, the
//! outermost at depth 0 against the limit) and its count of items, a key
//! and a value two, to the bytes after its head (`truncated`); a string's
//! length is held to them too (`truncated`), and a text to UTF-8 (`utf8`).
//! A key is compared with the one before it once it is read whole
//! (`unsorted`, `duplicate_key`). `at` is the byte the item at fault
//! begins at, and where the bytes end before an item a map or an array
//! holds, the end. Before anything, bytes past the limit are `too_long`;
//! after the item, for `read/`, anything left is `trailing`, at the first
//! byte left.

#[cfg(test)]
mod runner {
    use lunarlight_cbor::{Document, Item, Limits, Value};
    use lunarlight_testkit::vectors::{Vector, hex, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        hex: String,
        #[serde(default)]
        limits: Bounds,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: Option<usize>,
        depth: Option<usize>,
        items: Option<usize>,
    }

    fn value(item: Item<'_>) -> Json {
        match item.value() {
            Value::Integer(integer) => json!({ "integer": integer.to_string() }),
            Value::Bytes(bytes) => json!({ "bytes": hex(bytes) }),
            Value::Text(text) => json!({ "text": text }),
            Value::Array(items) => json!({ "array": items.map(value).collect::<Vec<_>>() }),
            Value::Map(entries) => json!({
                "map": entries.map(|(key, item)| json!([value(key), value(item)])).collect::<Vec<_>>()
            }),
            Value::Bool(boolean) => json!({ "bool": boolean }),
            Value::Null => json!({ "null": true }),
        }
    }

    fn answer(case: &str, given: Json) -> Json {
        let Input {
            hex: written,
            limits,
        } = serde_json::from_value(given).unwrap();
        let bytes = unhex(&written).unwrap();
        let mut set = Limits::new();
        if let Some(bytes) = limits.bytes {
            set = set.bytes(bytes);
        }
        if let Some(depth) = limits.depth {
            set = set.depth(depth);
        }
        if let Some(items) = limits.items {
            set = set.items(items);
        }
        let read = match case.split('/').next() {
            Some("read") => Document::read(&bytes, set),
            Some("prefix") => Document::read_prefix(&bytes, set),
            _ => panic!("{case}: no such kind of case"),
        };
        match read {
            Ok(document) => json!({ "ok": {
                "value": value(document.root()),
                "length": document.length(),
            } }),
            Err(error) => {
                let mut refusal = json!({ "error": error.kind() });
                if let Some(at) = error.position() {
                    refusal["at"] = json!(at);
                }
                if let Some(most) = error.reason().most() {
                    refusal["most"] = json!(most);
                }
                refusal
            }
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/cbor"),
            "cbor",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
