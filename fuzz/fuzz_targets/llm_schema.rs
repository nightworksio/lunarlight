//! `lunarlight_llm`'s schema reader takes any JSON without stopping the
//! process, and checks any answer against a schema it took.
//!
//! The text up to the first newline is the schema and the rest is the
//! answer; a text that is not JSON is passed over, as the caller hands
//! the reader a value.
//!
//! A schema that is taken is written as RFC 8785 writes it, and that text
//! reads back as the same schema; one that is refused names its place and
//! keyword. An answer checked against it meets it or is off it at a place
//! that is in the answer.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_llm::Schema;
use serde_json::Value;

fuzz_target!(|data: &[u8]| {
    let split = data.iter().position(|byte| *byte == b'\n').unwrap_or(data.len());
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
        assert_eq!(error.kind(), "off_schema", "{error}");
        let at = error.at().unwrap();
        let keyword = error.keyword().unwrap();
        // A property that is missing is named where it would be, so its
        // parent is in the answer; every other place is.
        let held = match keyword {
            "required" => at.rsplit_once('/').map_or("", |(parent, _)| parent),
            _ => at,
        };
        assert!(answer.pointer(held).is_some(), "{at} by {keyword} is not in the answer");
    }
});
