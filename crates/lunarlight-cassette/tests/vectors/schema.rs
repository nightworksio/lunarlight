//! What the published schema says of a cassette.
//!
//! It knows the keywords the schema uses and panics on any other, so one that
//! is added is never silently unchecked.

use regex::Regex;
use serde_json::{Value, json};

const SCHEMA: &str = include_str!("../../../../schemas/cassette.schema.json");

/// Whether the schema refuses `cassette`.
pub(crate) fn refuses(cassette: &Value) -> bool {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    !valid(&schema, &schema, cassette)
}

fn valid(root: &Value, schema: &Value, value: &Value) -> bool {
    let holds = |schema: &Value| valid(root, schema, value);
    schema.as_object().unwrap().iter().all(|(keyword, rule)| {
        let list = || rule.as_array().unwrap().iter();
        match keyword.as_str() {
            "$schema" | "$defs" | "title" | "description" | "format" | "contentEncoding"
            | "then" => true,
            "additionalProperties" => rule == true,
            "$ref" => holds(root.pointer(&rule.as_str().unwrap()[1..]).unwrap()),
            "type" => match rule.as_str().unwrap() {
                "object" => value.is_object(),
                "array" => value.is_array(),
                "string" => value.is_string(),
                "integer" => value.is_i64() || value.is_u64(),
                other => panic!("the schema has no type {other}"),
            },
            "const" => value == rule,
            "enum" => list().any(|one| one == value),
            "not" => !holds(rule),
            "allOf" => list().all(holds),
            "oneOf" => list().filter(|one| holds(one)).count() == 1,
            "if" => !holds(rule) || holds(&schema["then"]),
            "required" => list().all(|name| value.get(name.as_str().unwrap()).is_some()),
            "properties" => rule
                .as_object()
                .unwrap()
                .iter()
                .all(|(name, rule)| value.get(name).is_none_or(|held| valid(root, rule, held))),
            "items" => value
                .as_array()
                .is_none_or(|items| items.iter().all(|item| valid(root, rule, item))),
            "contains" => value
                .as_array()
                .is_none_or(|items| items.iter().any(|item| valid(root, rule, item))),
            "maxItems" => value
                .as_array()
                .is_none_or(|items| json!(items.len()).as_u64() <= rule.as_u64()),
            "minLength" => value
                .as_str()
                .is_none_or(|text| json!(text.len()).as_u64() >= rule.as_u64()),
            "minimum" => value.as_i64() >= rule.as_i64(),
            "maximum" => value.as_i64() <= rule.as_i64(),
            "pattern" => value
                .as_str()
                .is_none_or(|text| Regex::new(rule.as_str().unwrap()).unwrap().is_match(text)),
            other => panic!("the schema has a keyword this does not know, {other}"),
        }
    })
}

#[test]
fn the_schema_is_of_the_version_that_is_written() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    assert_eq!(
        schema["properties"]["version"]["const"],
        lunarlight_cassette::VERSION
    );
}
