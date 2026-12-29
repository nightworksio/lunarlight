//! Values a vector describes rather than writes out, and the answers to
//! them described the same way.
//!
//! A value too deep or too large to write out, as `redact`'s `nested` and
//! `repeated` are, is written as what it stands for: `{ "levels",
//! "within", "value", "under" }` for `levels` lists or objects of one item
//! around `value`, and `{ "times", "value" }` for a list of `times` equal
//! items. Every runner that answers such a vector reads its answer back
//! into the same description, and does it here, the one way. So do the
//! bytes a vector writes as base64 where they are not text. Each answers
//! nothing where what it is given is not what a vector writes, and the
//! runner fails the case then.

use lunarlight_encoding::decode_base64;
use serde_json::{Value, json};

/// The bytes of `input` under `key`: its text, or where it is left out,
/// the base64 under `<key>_base64`, as `webhook`'s `body` and
/// `body_base64` are written.
#[must_use]
pub fn bytes(input: &Value, key: &str) -> Option<Vec<u8>> {
    if let Some(text) = input.get(key).and_then(Value::as_str) {
        return Some(text.as_bytes().to_vec());
    }
    let written = input.get(format!("{key}_base64"))?.as_str()?;
    decode_base64(written)
}

/// The bytes of the base64 `written`, which may be broken over lines and
/// indented, as a fixture and an armoured block write a key: its white
/// space is passed over, and nothing is answered where the rest is not
/// base64.
///
/// ```
/// use lunarlight_testkit::vectors::described::unbase64;
///
/// assert_eq!(unbase64("aGVs\n  bG8=\n"), Some(b"hello".to_vec()));
/// assert_eq!(unbase64("aGVs!"), None);
/// ```
#[must_use]
pub fn unbase64(written: &str) -> Option<Vec<u8>> {
    let joined: String = written.split_whitespace().collect();
    decode_base64(&joined)
}

/// The texts of the JSON list `value`: none where it is left out (`null`),
/// and nothing where it is neither a list nor left out, or an item is not
/// a text. A key written with a value of another kind is a mistake in the
/// vector, and read as no texts it would let a case pass for the wrong
/// reason.
#[must_use]
pub fn texts(value: &Value) -> Option<Vec<&str>> {
    match value {
        Value::Null => Some(Vec::new()),
        Value::Array(items) => items.iter().map(Value::as_str).collect(),
        _ => None,
    }
}

/// Whether a described value is nested in lists, and not in objects, or
/// nothing where `within` is neither `list` nor `object`.
#[must_use]
pub fn in_lists(described: &Value) -> Option<bool> {
    match described.get("within").and_then(Value::as_str) {
        Some("list") => Some(true),
        Some("object") => Some(false),
        _ => None,
    }
}

/// `answer`, a list of equal items, described as `{ "times", "value" }`, or
/// nothing where it is no list, is empty, or its items differ.
#[must_use]
pub fn repeated(answer: &Value) -> Option<Value> {
    let items = answer.as_array()?;
    let first = items.first()?;
    items
        .iter()
        .all(|item| item == first)
        .then(|| json!({ "times": items.len(), "value": first }))
}

/// `answer`, described as `given` was: after the object of `under`,
/// `levels` counts the lists of one item, or the objects of the one field
/// `a`, as `vectors/redact/README.md` writes them, that hold one another,
/// and `value` is what the innermost holds. Nothing where `given` says no
/// kind of nesting, or `answer` is not the one field `under` names.
#[must_use]
pub fn described(given: &Value, answer: &Value) -> Option<Value> {
    let lists = in_lists(given)?;
    let mut value = match given.get("under").and_then(Value::as_str) {
        Some(key) => match answer.as_object() {
            Some(fields) if fields.len() == 1 => fields.get(key)?,
            _ => return None,
        },
        None => answer,
    };
    let mut levels = 0_u64;
    loop {
        let inner = match value {
            Value::Array(items) if lists && items.len() == 1 => items.first(),
            Value::Object(fields) if !lists && fields.len() == 1 => fields.get("a"),
            _ => None,
        };
        let Some(inner) = inner else { break };
        value = inner;
        levels = levels.saturating_add(1);
    }
    let mut described = given.as_object()?.clone();
    described.insert("levels".to_owned(), levels.into());
    described.insert("value".to_owned(), value.clone());
    Some(Value::Object(described))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_read_across_lines_and_nothing_else_is() {
        assert_eq!(unbase64("aGVsbG8="), Some(b"hello".to_vec()));
        assert_eq!(unbase64(" aGVs\r\n\tbG8=\n"), Some(b"hello".to_vec()));
        assert_eq!(unbase64(""), Some(Vec::new()));
        assert_eq!(unbase64("aGVsbG8"), None, "unpadded");
        assert_eq!(unbase64("aGVs_G8="), None, "base64url");
    }

    #[test]
    fn an_answer_is_described_as_the_value_it_answers_was() {
        let given = json!({ "levels": 9, "within": "list", "value": 0, "under": "k" });
        assert_eq!(
            described(&given, &json!({ "k": [[["x"]]] })),
            Some(json!({ "levels": 3, "within": "list", "value": "x", "under": "k" }))
        );
        assert_eq!(described(&given, &json!({ "k": 1, "j": 2 })), None);
        assert_eq!(described(&given, &json!({ "j": 1 })), None);
        let objects = json!({ "levels": 1, "within": "object", "value": 0 });
        let answer = described(&objects, &json!({ "a": { "a": 1, "b": 2 } }));
        assert_eq!(
            answer.map(|answer| answer["levels"].clone()),
            Some(json!(1))
        );
        // Only what its kind nests in, one item at a time, is counted.
        let within = |given: &Value, answer: Value| {
            described(given, &answer)
                .map(|answer| (answer["levels"].clone(), answer["value"].clone()))
        };
        assert_eq!(
            within(&objects, json!({ "a": [1] })),
            Some((json!(1), json!([1])))
        );
        assert_eq!(
            within(&given, json!({ "k": [[1, 2]] })),
            Some((json!(1), json!([1, 2])))
        );
        assert_eq!(described(&json!({ "within": "set" }), &json!(1)), None);
        assert_eq!(
            (in_lists(&given), in_lists(&objects)),
            (Some(true), Some(false))
        );
    }

    #[test]
    fn a_list_of_equal_items_is_described_by_how_many_there_are() {
        assert_eq!(
            repeated(&json!([1, 1])),
            Some(json!({ "times": 2, "value": 1 }))
        );
        assert_eq!(repeated(&json!([1, 2])), None);
        assert_eq!(repeated(&json!([])), None);
        assert_eq!(repeated(&json!(1)), None);
    }

    #[test]
    fn texts_are_a_list_of_them_or_none_where_the_list_is_left_out() {
        assert_eq!(texts(&json!(["a", "b"])), Some(vec!["a", "b"]));
        assert_eq!(texts(&Value::Null), Some(vec![]));
        assert_eq!(texts(&json!(["a", 1])), None);
        assert_eq!(texts(&json!([])), Some(vec![]));
        assert_eq!(texts(&json!("credentials")), None);
        assert_eq!(texts(&json!({ "a": "b" })), None);
        assert_eq!(texts(&json!(false)), None);
    }

    #[test]
    fn bytes_are_read_as_text_or_as_base64_beside_it() {
        assert_eq!(bytes(&json!({ "body": "a" }), "body"), Some(b"a".to_vec()));
        let written = json!({ "body_base64": "/w==" });
        assert_eq!(bytes(&written, "body"), Some(vec![0xff]));
        assert_eq!(bytes(&json!({ "body_base64": "!" }), "body"), None);
        assert_eq!(bytes(&json!({}), "body"), None);
    }
}
