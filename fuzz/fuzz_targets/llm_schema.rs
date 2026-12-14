//! `lunarlight_llm`'s schema reader takes any JSON without stopping the
//! process, and checks any answer against a schema it took.
//!
//! The text up to the first newline is the schema and the rest is the
//! answer; a text that is not JSON is passed over, as the caller hands
//! the reader a value.
//!
//! A schema that is taken is written as RFC 8785 writes it, and that text
//! reads back as the same schema; one that is refused names its place and
//! keyword. An answer checked against it meets it, takes more steps than a
//! check has, or is off it at a place that is in the answer, made of the
//! schema's property names and indexes alone, never of a key the answer
//! wrote.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_llm::Schema;
use serde_json::Value;

/// Every property name `schema` writes, at any depth.
fn names(schema: &Value, found: &mut Vec<String>) {
    match schema {
        Value::Object(map) => {
            if let Some(Value::Object(properties)) = map.get("properties") {
                found.extend(properties.keys().cloned());
            }
            map.values().for_each(|value| names(value, found));
        }
        Value::Array(values) => values.iter().for_each(|value| names(value, found)),
        _ => {}
    }
}

fuzz_target!(|data: &[u8]| {
    let split = data
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(data.len());
    let (schema, answer) = data.split_at(split);
    let Ok(schema) = serde_json::from_slice::<Value>(schema) else {
        return;
    };
    let schema = match Schema::new(schema.clone()) {
        Ok(taken) => taken,
        Err(error) => {
            assert_eq!(error.kind(), "bad_schema", "{error}");
            let at = error.at().unwrap();
            assert!(schema.pointer(at).is_some(), "{at} is not in the schema");
            assert!(error.keyword().is_some());
            return;
        }
    };
    let written: Value = serde_json::from_str(schema.canonical()).unwrap();
    assert_eq!(&written, schema.value());
    let Ok(answer) = serde_json::from_slice::<Value>(answer.get(1..).unwrap_or_default()) else {
        return;
    };
    if let Err(error) = schema.check(&answer) {
        // A check holds each value to every member of each union, each
        // string looked up in its `enum` at once and every other value
        // compared with each value listed, so an answer of many values
        // other than strings, against unions of long lists, may take more
        // steps than a check has.
        if error.kind() == "too_costly" {
            return;
        }
        assert_eq!(error.kind(), "off_schema", "{error}");
        let at = error.at().unwrap();
        let keyword = error.keyword().unwrap();
        // A property that is missing is named where it would be, so its
        // parent is in the answer; every other place is, a property the
        // schema does not name at the object that holds it.
        let held = match keyword {
            "required" => at.rsplit_once('/').map_or("", |(parent, _)| parent),
            _ => at,
        };
        assert!(
            answer.pointer(held).is_some(),
            "{at} by {keyword} is not in the answer"
        );
        let mut known = Vec::new();
        names(schema.value(), &mut known);
        for step in at.split('/').skip(1) {
            let step = step.replace("~1", "/").replace("~0", "~");
            let index = !step.is_empty() && step.bytes().all(|byte| byte.is_ascii_digit());
            assert!(
                index || known.contains(&step),
                "{at}: `{step}` is no name of the schema"
            );
        }
    }
});
