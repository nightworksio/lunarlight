//! `vectors/statement/`, through the bridge's `statement` module.

#![cfg(feature = "statement")]

use std::collections::BTreeSet;

use lunarlight_bridge::statement::{detect, read_statements};
use lunarlight_testkit::vectors::answer_every;
use serde_json::{Value, json};

/// Every file of `vectors/statement/`, by its path below it.
fn files() -> Vec<(String, Vec<u8>)> {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/statement");
    lunarlight_testkit::vectors::files(directory).unwrap()
}

/// The options of `input`, as the bridge reads them: a year left out is
/// the year 0, as the crate's runner reads it.
fn options(input: &Value) -> String {
    let mut options = json!({ "year": input.get("year").cloned().unwrap_or(json!(0)) });
    for name in ["format", "ceilings"] {
        if let Some(given) = input.get(name) {
            options[name] = given.clone();
        }
    }
    options.to_string()
}

/// The answer the bridge gives `input` about `bytes`, in the shape of its
/// `expect`.
fn answer(input: &Value, bytes: &[u8]) -> Value {
    match input["op"].as_str().unwrap() {
        "detect" => json!({ "ok": detect(bytes) }),
        // The options alone: what they are refused with, or nothing where
        // they are taken and the file is what fails.
        "options" => {
            let refused = read_statements(&[], &options(input))
                .err()
                .filter(|failure| failure.kind == "request")
                .map(|failure| failure.message);
            json!({ "ok": refused })
        }
        op => match read_statements(bytes, &options(input)) {
            Ok(read) => {
                let mut read: Value = serde_json::from_str(&read).unwrap();
                if let Some(format) = input["format"].as_str() {
                    assert_eq!(read["format"], format);
                    assert_eq!(detect(bytes).as_deref(), Some(format));
                }
                let asked = if op == "read" { "statements" } else { "checks" };
                json!({ "ok": read[asked].take() })
            }
            Err(failure) => json!({ "error": failure.kind }),
        },
    }
}

#[test]
fn every_statement_vector_is_answered_through_the_bridge() {
    let files = files();
    let mut inputs = BTreeSet::new();
    let vectors = files.iter().filter_map(|(path, text)| {
        let case = path.strip_suffix(".json")?;
        Some((case, (case, text.as_slice())))
    });
    let ran = answer_every(vectors, |(case, text)| {
        let mut vector: Value = serde_json::from_slice(text).unwrap();
        let input = &vector["input"];
        let answer = match input["file"].as_str() {
            None => answer(input, &[]),
            Some(file) => {
                let directory = case.rsplit_once('/').map_or("", |(directory, _)| directory);
                let named = format!("{directory}/{file}");
                let found = files.iter().find(|(path, _)| *path == named);
                let (_, bytes) = found.unwrap_or_else(|| panic!("{named} is no file"));
                inputs.insert(named);
                answer(input, bytes)
            }
        };
        (vector["expect"].take(), answer)
    })
    .unwrap();
    assert!(ran > 0, "vectors/statement holds no vector");
    assert!(!inputs.is_empty(), "no vector read a file");
}
