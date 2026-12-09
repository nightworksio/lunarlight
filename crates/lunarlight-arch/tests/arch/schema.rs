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
        "$ref" => {
            assert_eq!(
                rule, "../vector.schema.json",
                "the one schema a schema refers to"
            );
            valid(&self::schema(), value)
        }
        "allOf" => rule
            .as_array()
            .expect("allOf is a list")
            .iter()
            .all(|one| valid(one, value)),
        "const" => value == rule,
        "enum" => rule.as_array().expect("enum is a list").contains(value),
        "type" => match rule.as_str().expect("a type is named") {
            "object" => value.is_object(),
            "string" => value.is_string(),
            // JSON Schema's integer is any number whose fraction is zero,
            // `1.0` and `1e2` among them, whatever its text.
            "integer" => value.as_f64().is_some_and(|number| number.fract() == 0.0),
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
            .as_f64()
            .is_none_or(|number| number >= rule.as_f64().expect("a minimum")),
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
/// `^[…]+$`, of ranges such as `a-z` and single characters, or texts one of
/// which the text begins with, `^(?:a/|b/)`, each character of which is
/// itself or escaped. The schemas use no other form, and any other panics.
fn matches(pattern: &str, text: &str) -> bool {
    if let Some(either) = pattern
        .strip_prefix("^(?:")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return either
            .split('|')
            .any(|start| text.starts_with(&start.replace('\\', "")));
    }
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

/// What the rule refuses and no JSON Schema can: a whole number written
/// with a fraction or an exponent, which JSON Schema's data model holds as
/// the same number as the integer, and PHP and Rust read as a float that
/// is not equal to it. The schema's description says so, and this keeps
/// the list of such files to the one form.
const GAPS: &[&str] = &[
    r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "value", "at": 1.0 } }"#,
    r#"{ "component": "webhook", "case": "a", "input": {}, "expect": { "error": "value", "at": 1e2 } }"#,
];

#[test]
fn a_whole_number_written_as_a_float_is_the_one_gap_between_the_rule_and_the_schema() {
    let schema = schema();
    for text in GAPS {
        let vector: Value = serde_json::from_str(text).expect("a case is JSON");
        assert!(
            !vectors::problems(&TABLE, "webhook", "a", text).is_empty(),
            "the rule refuses {text}"
        );
        assert!(valid(&schema, &vector), "JSON Schema accepts {text}");
    }
    let description =
        schema["properties"]["expect"]["oneOf"][1]["additionalProperties"]["description"]
            .as_str()
            .expect("the place is described");
    assert!(
        description.contains("never `3.0`"),
        "the schema says what it cannot hold: {description}"
    );
}

#[test]
fn an_integer_is_a_number_whose_fraction_is_zero() {
    let integer = serde_json::json!({ "type": "integer", "minimum": 0 });
    for number in ["0", "3", "3.0", "1e2", "18446744073709551615"] {
        let value: Value = serde_json::from_str(number).expect("a number");
        assert!(valid(&integer, &value), "{number}");
    }
    for number in ["1.5", "-1", "-1.0", "\"3\""] {
        let value: Value = serde_json::from_str(number).expect("a value");
        assert!(!valid(&integer, &value), "{number}");
    }
}

/// Every schema of `schemas/vectors/`, by its component.
fn component_schemas() -> Vec<(String, Value)> {
    let directory = root().join("schemas/vectors");
    let mut found: Vec<(String, Value)> = fs::read_dir(&directory)
        .expect("schemas/vectors/ can be read")
        .map(|entry| {
            let path = entry.expect("the entry can be read").path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".schema.json"))
                .expect("a schema is named for its component")
                .to_owned();
            let text = fs::read_to_string(&path).expect("a schema is UTF-8");
            (name, serde_json::from_str(&text).expect("a schema is JSON"))
        })
        .collect();
    found.sort_by(|one, other| one.0.cmp(&other.0));
    found
}

/// AGENTS.md rule 4, for an implementation outside this repository: every
/// vector is valid against the schema of its component, which names the
/// component's kinds of case.
#[test]
fn every_vector_is_valid_against_its_component_s_schema() {
    let schemas = component_schemas();
    assert!(!schemas.is_empty(), "there are schemas to check");
    let mut refused = Vec::new();
    for (component, schema) in &schemas {
        let mut found = Vec::new();
        files(&root().join("vectors").join(component), &mut found);
        assert!(!found.is_empty(), "{component} has vectors");
        for file in found {
            let text = fs::read_to_string(&file).expect("a vector is UTF-8");
            let vector: Value = serde_json::from_str(&text).expect("a vector is JSON");
            if !valid(schema, &vector) {
                refused.push(file.display().to_string());
            }
        }
    }
    assert!(
        refused.is_empty(),
        "these vectors are not valid against their component's schema:\n  {}",
        refused.join("\n  ")
    );
}

/// A component's schema refuses a case of a kind its row does not name, as
/// the table's rule does, and what the format refuses.
#[test]
fn a_component_s_schema_refuses_a_kind_its_row_does_not_name() {
    let schemas = component_schemas();
    let of = |component: &str| {
        schemas
            .iter()
            .find(|(name, _)| name == component)
            .map(|(_, schema)| schema)
            .expect("the component has a schema")
    };
    let vector = |component: &str, case: &str, input: Value| serde_json::json!({ "component": component, "case": case, "input": input, "expect": { "ok": null } });
    let backoff = of("backoff");
    assert!(valid(backoff, &vector("backoff", "wait/a", Value::Null)));
    assert!(!valid(
        backoff,
        &vector("backoff", "waiting/a", Value::Null)
    ));
    assert!(!valid(backoff, &vector("lines", "wait/a", Value::Null)));
    assert!(!valid(
        backoff,
        &serde_json::json!({ "component": "backoff", "case": "wait/a", "input": 1 })
    ));
    let aws = of("aws");
    assert!(valid(
        aws,
        &vector("aws", "a", serde_json::json!({ "sign": {} }))
    ));
    assert!(!valid(
        aws,
        &vector(
            "aws",
            "a",
            serde_json::json!({ "sign": {}, "endpoint": {} })
        )
    ));
    assert!(!valid(
        aws,
        &vector("aws", "a", serde_json::json!({ "now": 1 }))
    ));
    assert!(!valid(aws, &vector("aws", "a", serde_json::json!("sign"))));
    let statement = of("statement");
    assert!(valid(
        statement,
        &vector("statement", "a", serde_json::json!({ "op": "read" }))
    ));
    assert!(!valid(
        statement,
        &vector("statement", "a", serde_json::json!({ "op": "write" }))
    ));
    assert!(!valid(
        statement,
        &vector("statement", "a", serde_json::json!({}))
    ));
}

#[test]
fn a_pattern_is_one_class_repeated_or_texts_to_begin_with() {
    assert!(matches("^(?:wait/|a\\.b/)", "a.b/c"));
    assert!(matches("^(?:wait/|a\\.b/)", "wait/"));
    assert!(!matches("^(?:wait/|a\\.b/)", "await/"));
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
