//! The published schema of a vector, held to the vectors and to the rule
//! `lunarlight-arch` holds them to.
//!
//! An implementation outside this repository reads `schemas/vector.schema.json`
//! with a validator of its own language, so the file has to say what
//! `vectors::problems` says, or the two contracts drift apart. Three things
//! are held here: every vector on disk is valid against the schema; files
//! the rule refuses are refused by the schema too, so it is not passed by a
//! schema that accepts anything; and the schema's word for a kind is the
//! rule's.
//!
//! The validator below knows only the keywords the schema uses and panics
//! on any other, so a keyword that is added is never silently unchecked.

use std::fs;
use std::path::{Path, PathBuf};

use lunarlight_arch::table::TABLE;
use lunarlight_arch::vectors;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../../schemas/vector.schema.json");

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().expect("the workspace's root exists")
}

fn schema() -> Value {
    serde_json::from_str(SCHEMA).expect("the schema is JSON")
}

/// Whether `value` holds to `schema`, for the keywords the vector schema
/// uses.
fn valid(schema: &Value, value: &Value) -> bool {
    let rules = schema.as_object().expect("a schema is an object");
    rules.iter().all(|(keyword, rule)| match keyword.as_str() {
        "$schema" | "title" | "description" => true,
        "type" => match rule.as_str().expect("a type is named") {
            "object" => value.is_object(),
            "string" => value.is_string(),
            "integer" => value.is_i64() || value.is_u64(),
            other => panic!("the validator knows no type {other}"),
        },
        "required" => rule
            .as_array()
            .expect("required is a list")
            .iter()
            .all(|name| value.get(name.as_str().expect("a name")).is_some()),
        "properties" => rule
            .as_object()
            .expect("properties is an object")
            .iter()
            .all(|(name, rule)| value.get(name).is_none_or(|held| valid(rule, held))),
        "additionalProperties" => {
            rule == &Value::Bool(true)
                || value.as_object().is_none_or(|object| {
                    let named = rules.get("properties").and_then(Value::as_object);
                    object
                        .iter()
                        .filter(|(key, _)| !named.is_some_and(|named| named.contains_key(*key)))
                        .all(|(_, held)| rule.is_object() && valid(rule, held))
                })
        }
        "propertyNames" => value.as_object().is_none_or(|object| {
            object
                .keys()
                .all(|key| valid(rule, &Value::from(key.as_str())))
        }),
        "not" => !valid(rule, value),
        "minimum" => value
            .as_i64()
            .is_none_or(|number| number >= rule.as_i64().expect("a minimum")),
        "oneOf" => {
            rule.as_array()
                .expect("oneOf is a list")
                .iter()
                .filter(|one| valid(one, value))
                .count()
                == 1
        }
        "minLength" => value.as_str().is_none_or(|text| {
            u64::try_from(text.chars().count()).unwrap_or(u64::MAX)
                >= rule.as_u64().expect("a length")
        }),
        "pattern" => value
            .as_str()
            .is_none_or(|text| matches(rule.as_str().expect("a pattern"), text)),
        other => panic!("the schema has a keyword the validator does not know, {other}"),
    })
}

/// Whether `text` matches `pattern`, which is one character class repeated,
/// `^[…]+$`, of ranges such as `a-z` and single characters. The schema uses
/// no other form, and any other panics.
fn matches(pattern: &str, text: &str) -> bool {
    let class = pattern
        .strip_prefix("^[")
        .and_then(|rest| rest.strip_suffix("]+$"))
        .unwrap_or_else(|| panic!("the validator reads no pattern but ^[…]+$, not {pattern}"));
    let class: Vec<char> = class.chars().collect();
    let mut allowed: Vec<(char, char)> = Vec::new();
    let mut at = 0;
    while at < class.len() {
        if class.get(at + 1) == Some(&'-') && at + 2 < class.len() {
            allowed.push((class[at], class[at + 2]));
            at += 3;
        } else {
            allowed.push((class[at], class[at]));
            at += 1;
        }
    }
    !text.is_empty()
        && text.chars().all(|character| {
            allowed
                .iter()
                .any(|(low, high)| (*low..=*high).contains(&character))
        })
}

/// Every `.json` file below `directory`.
fn files(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("the directory can be read") {
        let path = entry.expect("the entry can be read").path();
        if path.is_dir() {
            files(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            found.push(path);
        }
    }
}

/// AGENTS.md rule 4, for an implementation outside this repository: every
/// vector is valid against the schema it is handed.
#[test]
fn every_vector_is_valid_against_the_published_schema() {
    let schema = schema();
    let vectors = root().join("vectors");
    let mut found = Vec::new();
    for component in fs::read_dir(&vectors).expect("vectors/ can be read") {
        let component = component.expect("the entry can be read").path();
        if component.is_dir() {
            files(&component, &mut found);
        }
    }
    found.sort();
    assert!(!found.is_empty(), "there are vectors to check");
    let refused: Vec<String> = found
        .iter()
        .filter(|file| {
            let text = fs::read_to_string(file).expect("a vector is UTF-8");
            let vector: Value = serde_json::from_str(&text).expect("a vector is JSON");
            !valid(&schema, &vector)
        })
        .map(|file| {
            file.strip_prefix(&vectors)
                .unwrap_or(file)
                .display()
                .to_string()
        })
        .collect();
    assert!(
        refused.is_empty(),
        "these vectors are not valid against schemas/vector.schema.json:\n  {}",
        refused.join("\n  ")
    );
}

/// The files the rule refuses for their shape, and the one it accepts.
const CASES: &[(&str, bool)] = &[
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "ok": null } }"#,
        true,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": null, "expect": { "error": "wrong_signature_2" } }"#,
        true,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "Wrong" } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "" } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": 3 } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "ok": 1, "error": "a" } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "value", "field": "minute", "at": 0 } }"#,
        true,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "value", "Field": "minute" } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "value", "field": "" } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "value", "at": -1 } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "value", "at": 1.5 } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "value", "at": [1] } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "field": "minute" } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": {} }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": "ok" }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "fails": "a" } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "expect": { "ok": 1 } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {} }"#,
        false,
    ),
    (
        r#"{ "case": "a", "input": {}, "expect": { "ok": 1 } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "input": {}, "expect": { "ok": 1 } }"#,
        false,
    ),
    (
        r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "ok": 1 }, "note": "" }"#,
        false,
    ),
    ("[]", false),
];

/// The schema refuses what the rule refuses, so a vector an outside
/// implementation accepts is one `lunarlight-arch` accepts.
#[test]
fn the_schema_refuses_what_the_rule_refuses() {
    let schema = schema();
    for (text, good) in CASES {
        let vector: Value = serde_json::from_str(text).expect("a case is JSON");
        let ruled = vectors::problems(&TABLE, "webhook", "a", text).is_empty();
        assert_eq!(ruled, *good, "the rule over {text}");
        assert_eq!(valid(&schema, &vector), *good, "the schema over {text}");
    }
}

#[test]
fn a_pattern_is_one_class_repeated() {
    assert!(matches("^[a-z0-9_]+$", "wrong_signature_2"));
    assert!(!matches("^[a-z0-9_]+$", "wrong-signature"));
    assert!(!matches("^[a-z0-9_]+$", ""));
    assert!(matches("^[a-z-]+$", "shown-lines"));
}

#[test]
#[should_panic(expected = "the validator reads no pattern but")]
fn a_pattern_of_another_form_is_not_passed_over() {
    matches("^a+$", "a");
}

#[test]
#[should_panic(expected = "a keyword the validator does not know, maxLength")]
fn a_keyword_that_is_added_is_not_passed_over() {
    valid(&serde_json::json!({ "maxLength": 3 }), &Value::Null);
}
