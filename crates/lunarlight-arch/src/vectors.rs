//! The rules over the shared test vectors.
//!
//! Five implementations read `vectors/<component>/`: the Rust crate, the PHP
//! package, the PHP extension, the TypeScript package and the wasm build. A
//! file only one of them can read is not a shared vector, so the format is
//! held here, once, before any of them sees a file. `vectors/README.md` is
//! the prose form of [`problems`], and the two change together.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::layout::{Facts, Table};
use crate::workspace::{ReadError, entries};

/// The keys of a vector, all required.
const KEYS: [&str; 4] = ["component", "case", "input", "expect"];

/// What is wrong with one vector file, as sentences without the file's name.
///
/// `component` is the directory under `vectors/` the file is in, which is
/// a crate of `table` once the table's prefix is put before it, and `case`
/// is its path below that directory, without `.json`.
#[must_use]
pub fn problems<L>(table: &Table<L>, component: &str, case: &str, text: &str) -> Vec<String> {
    problems_by(&table.facts(), component, case, text)
}

/// [`problems`], over the table's facts.
fn problems_by(table: &Facts, component: &str, case: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let crate_name = format!("{}{component}", table.prefix);
    if table.row(&crate_name).is_none() {
        found.push(format!(
            "is under vectors/{component}, and {crate_name} is no component"
        ));
    }
    let object = match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(object)) => object,
        Ok(_) => {
            found.push("is not a JSON object".to_owned());
            return found;
        }
        Err(error) => {
            found.push(format!("is not JSON ({error})"));
            return found;
        }
    };
    for key in KEYS {
        if !object.contains_key(key) {
            found.push(format!("has no `{key}`"));
        }
    }
    for key in object.keys() {
        if !KEYS.contains(&key.as_str()) {
            found.push(format!("has a key the format does not define, `{key}`"));
        }
    }
    if object
        .get("component")
        .is_some_and(|named| named != component)
    {
        found.push(format!(
            "names another component than its directory, `{component}`"
        ));
    }
    if object.get("case").is_some_and(|named| named != case) {
        found.push(format!("names another case than its path, `{case}`"));
    }
    if let Some(expect) = object.get("expect") {
        found.extend(expectation(expect));
    }
    found
}

/// What is wrong with a vector's `expect`: it is `{ "ok": … }` with any
/// value, or `{ "error": "<kind>" }` with a kind in `snake_case`, beside
/// which an error may name the places it is about, each under a key in
/// `snake_case` and each a word or a whole number, as `schedule` names the
/// field of an expression.
fn expectation(expect: &Value) -> Option<String> {
    let wrong = || {
        Some(
            "has an `expect` that is neither { \"ok\": … } nor { \"error\": \"<kind>\" }"
                .to_owned(),
        )
    };
    let Value::Object(expect) = expect else {
        return wrong();
    };
    if expect.contains_key("ok") {
        return (expect.len() != 1).then(wrong).flatten();
    }
    match expect.get("error") {
        Some(Value::String(kind)) if snake_case(kind) => {}
        Some(_) => {
            return Some(
                "has an error kind that is not snake_case, such as `wrong_signature`".to_owned(),
            );
        }
        None => return wrong(),
    }
    let place = |(key, value): (&String, &Value)| {
        key == "error"
            || (snake_case(key)
                && match value {
                    Value::String(word) => !word.is_empty(),
                    Value::Number(number) => number.is_u64(),
                    _ => false,
                })
    };
    (!expect.iter().all(place)).then(|| {
        "has a place beside its error kind that is not a word or a whole number under a snake_case key".to_owned()
    })
}

fn snake_case(kind: &str) -> bool {
    !kind.is_empty()
        && kind.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}

/// What is wrong with the vectors under `root/vectors`, each sentence led by
/// its file. `table` says which directories name a component.
///
/// A file directly in `vectors/` is not a vector. Under a component's
/// directory every `.json` file is one, and a file of another kind is input
/// that a vector names.
///
/// # Errors
///
/// When `vectors/` or anything in it cannot be read.
pub fn check<L>(table: &Table<L>, root: &Path) -> Result<Vec<String>, ReadError> {
    check_by(&table.facts(), root)
}

/// [`check`], over the table's facts, which are made once for every file.
fn check_by(table: &Facts, root: &Path) -> Result<Vec<String>, ReadError> {
    let vectors = root.join("vectors");
    let mut found = Vec::new();
    for directory in entries(&vectors)? {
        if !directory.is_dir() {
            continue;
        }
        let component = name(&directory);
        let mut files = Vec::new();
        collect(&directory, &mut files)?;
        files.sort();
        for file in files {
            let case = file
                .strip_prefix(&directory)
                .unwrap_or(&file)
                .with_extension("")
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let text = std::fs::read_to_string(&file).map_err(|source| ReadError::Io {
                path: file.clone(),
                source,
            })?;
            let label = file
                .strip_prefix(root)
                .unwrap_or(&file)
                .display()
                .to_string();
            found.extend(
                problems_by(table, &component, &case, &text)
                    .into_iter()
                    .map(|problem| format!("{label} {problem}")),
            );
        }
    }
    Ok(found)
}

fn name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Every `.json` file under `directory`.
fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), ReadError> {
    for path in entries(directory)? {
        if path.is_dir() {
            collect(&path, files)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::table::TABLE;

    fn problems(component: &str, case: &str, text: &str) -> Vec<String> {
        super::problems(&TABLE, component, case, text)
    }

    const GOOD: &str = r#"{ "component": "webhook", "case": "stripe/valid", "input": { "body": "{}" }, "expect": { "ok": { "id": "evt_1" } } }"#;

    #[test]
    fn a_vector_in_the_format_has_no_problem() {
        assert_eq!(
            problems("webhook", "stripe/valid", GOOD),
            Vec::<String>::new()
        );
        let refused = r#"{ "component": "webhook", "case": "a", "input": null, "expect": { "error": "wrong_signature" } }"#;
        assert_eq!(problems("webhook", "a", refused), Vec::<String>::new());
    }

    #[test]
    fn a_vector_names_its_own_directory_and_path() {
        assert_eq!(
            problems("redact", "stripe/valid", GOOD),
            ["names another component than its directory, `redact`"]
        );
        assert_eq!(
            problems("webhook", "stripe/other", GOOD),
            ["names another case than its path, `stripe/other`"]
        );
    }

    #[test]
    fn a_directory_that_is_no_component_holds_no_vectors() {
        let text = GOOD.replace("webhook", "payments");
        assert_eq!(
            problems("payments", "stripe/valid", &text),
            ["is under vectors/payments, and lunarlight-payments is no component"]
        );
    }

    #[test]
    fn every_key_is_required_and_no_other_is_read() {
        let text = r#"{ "component": "webhook", "case": "a", "expects": { "ok": 1 } }"#;
        assert_eq!(
            problems("webhook", "a", text),
            [
                "has no `input`",
                "has no `expect`",
                "has a key the format does not define, `expects`"
            ]
        );
    }

    #[test]
    fn an_expectation_is_one_answer_or_one_error_kind() {
        let with = |expect: &str| {
            let text = format!(
                r#"{{ "component": "webhook", "case": "a", "input": 1, "expect": {expect} }}"#
            );
            problems("webhook", "a", &text).len()
        };
        assert_eq!(with(r#"{ "ok": null }"#), 0);
        assert_eq!(with(r#"{ "error": "outside_tolerance" }"#), 0);
        assert_eq!(with(r#""ok""#), 1);
        assert_eq!(with("{}"), 1);
        assert_eq!(with(r#"{ "ok": 1, "error": "a" }"#), 1);
        assert_eq!(with(r#"{ "error": "Wrong Signature" }"#), 1);
        assert_eq!(with(r#"{ "error": "" }"#), 1);
        assert_eq!(with(r#"{ "error": 3 }"#), 1);
        let said = |expect: &str| {
            let text = format!(
                r#"{{ "component": "webhook", "case": "a", "input": 1, "expect": {expect} }}"#
            );
            problems("webhook", "a", &text)
        };
        assert_eq!(
            said(r#"{ "error": "Wrong Signature" }"#),
            ["has an error kind that is not snake_case, such as `wrong_signature`"]
        );
        assert_eq!(
            said(r#"{ "failed": "wrong_signature" }"#),
            ["has an `expect` that is neither { \"ok\": … } nor { \"error\": \"<kind>\" }"]
        );
        assert_eq!(with(r#"{ "fails": "a" }"#), 1);
    }

    #[test]
    fn an_error_may_name_the_places_it_is_about_beside_its_kind() {
        let said = |expect: &str| {
            let text = format!(
                r#"{{ "component": "schedule", "case": "a", "input": 1, "expect": {expect} }}"#
            );
            problems("schedule", "a", &text)
        };
        let nothing: [&str; 0] = [];
        assert_eq!(said(r#"{ "error": "value", "field": "minute" }"#), nothing);
        assert_eq!(
            said(r#"{ "error": "too_large", "at": 0, "line": 1 }"#),
            nothing
        );
        let wrong = [
            "has a place beside its error kind that is not a word or a whole number under a snake_case key",
        ];
        for expect in [
            r#"{ "error": "value", "Field": "minute" }"#,
            r#"{ "error": "value", "field": "" }"#,
            r#"{ "error": "value", "at": -1 }"#,
            r#"{ "error": "value", "at": 1.5 }"#,
            r#"{ "error": "value", "at": null }"#,
            r#"{ "error": "value", "at": [1] }"#,
        ] {
            assert_eq!(said(expect), wrong, "{expect}");
        }
        assert_eq!(
            said(r#"{ "field": "minute" }"#),
            ["has an `expect` that is neither { \"ok\": … } nor { \"error\": \"<kind>\" }"]
        );
        assert_eq!(
            said(r#"{ "ok": 1, "field": "minute" }"#),
            ["has an `expect` that is neither { \"ok\": … } nor { \"error\": \"<kind>\" }"]
        );
        assert_eq!(
            said(r#"{ "error": 3, "field": "minute" }"#),
            ["has an error kind that is not snake_case, such as `wrong_signature`"]
        );
    }

    #[test]
    fn a_file_that_is_not_a_json_object_is_named() {
        assert_eq!(problems("webhook", "a", "[]"), ["is not a JSON object"]);
        assert_eq!(problems("webhook", "a", "{").len(), 1);
    }
}
