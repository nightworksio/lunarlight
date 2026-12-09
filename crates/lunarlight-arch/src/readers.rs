//! The rule that every language reads a vector alike.
//!
//! The format leaves to JSON what JSON says, and JSON leaves a number to its
//! reader: JavaScript holds every number as a double, PHP and Python hold an
//! integer as an integer, and Rust holds what its type asks for. An integer
//! no double holds exactly is one number to one runner and another to the
//! next, and `-0` in an answer is `0` to a runner that compares integers and
//! not to one that compares doubles. A runner also passes over a name that
//! begins with a dot, as the test kit and Node's glob do, where PHP's
//! iterator reads it. So `vectors/README.md` keeps all three out of the
//! vectors, and this rule holds them to it.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::workspace::{ReadError, entries};

/// The largest integer a double holds with every integer below it.
const EXACT: u64 = 1 << 53;

/// What is wrong with one vector for a reader of some language, as
/// sentences without the file's name.
#[must_use]
pub fn problems(text: &str) -> Vec<String> {
    let Ok(vector) = serde_json::from_str::<Value>(text) else {
        // A file that is not JSON is the format's rule to name.
        return Vec::new();
    };
    let mut found = Vec::new();
    if let Some(input) = vector.get("input") {
        numbers(input, &mut |number| {
            if magnitude(number).is_some_and(|size| !held_exactly(size)) {
                found.push(format!(
                    "holds {number} in its input, which a double does not hold exactly; write it as a string"
                ));
            }
        });
    }
    if let Some(expect) = vector.get("expect") {
        numbers(expect, &mut |number| {
            if magnitude(number).is_some_and(|size| size >= EXACT) {
                found.push(format!(
                    "expects {number}, past ±(2⁵³ − 1), which a double does not hold apart from its neighbour; write it as a tagged string"
                ));
            }
            let negative_zero = (-0.0_f64).to_bits();
            if number.is_f64() && number.as_f64().map(f64::to_bits) == Some(negative_zero) {
                found.push(
                    "expects -0, which a runner that compares integers reads as 0; write it as text"
                        .to_owned(),
                );
            }
        });
    }
    found
}

/// The size of an integer, or `None` for a number with a fraction or an
/// exponent, which is a double.
fn magnitude(number: &serde_json::Number) -> Option<u64> {
    number
        .as_u64()
        .or_else(|| number.as_i64().map(i64::unsigned_abs))
}

/// Whether a double holds the integer of this size exactly: every one up to
/// 2⁵³ and, past it, one whose bits from its highest to its lowest set one
/// are no more than 53, such as 2⁶³, which an input holds to ask that a
/// number past what a reader takes is refused.
fn held_exactly(size: u64) -> bool {
    size.checked_shr(size.trailing_zeros()).unwrap_or(0) <= EXACT
}

/// Hands every number in `value` to `each`, wherever it is nested.
fn numbers(value: &Value, each: &mut impl FnMut(&serde_json::Number)) {
    match value {
        Value::Number(number) => each(number),
        Value::Array(items) => items.iter().for_each(|item| numbers(item, each)),
        Value::Object(fields) => fields.values().for_each(|item| numbers(item, each)),
        Value::Null | Value::Bool(_) | Value::String(_) => {}
    }
}

/// What is wrong with the vectors under `root/vectors` for a reader of some
/// language, each sentence led by its file.
///
/// # Errors
///
/// When `vectors/` or anything in it cannot be read.
pub fn check(root: &Path) -> Result<Vec<String>, ReadError> {
    let mut found = Vec::new();
    for directory in entries(&root.join("vectors"))? {
        if !directory.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect(&directory, false, &mut files)?;
        for (file, dotted) in files {
            let label = file
                .strip_prefix(root)
                .unwrap_or(&file)
                .display()
                .to_string();
            if dotted {
                found.push(format!(
                    "{label} has a name, or is in a directory, that begins with `.`, which one runner reads and another passes over"
                ));
                continue;
            }
            let text = std::fs::read_to_string(&file).map_err(|source| ReadError::Io {
                path: file.clone(),
                source,
            })?;
            found.extend(
                problems(&text)
                    .into_iter()
                    .map(|problem| format!("{label} {problem}")),
            );
        }
    }
    Ok(found)
}

/// Every `.json` file under `directory`, and whether its name or a
/// directory's on the way to it begins with a dot.
fn collect(
    directory: &Path,
    dotted: bool,
    files: &mut Vec<(PathBuf, bool)>,
) -> Result<(), ReadError> {
    for path in entries(directory)? {
        let dot = dotted
            || path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if path.is_dir() {
            collect(&path, dot, files)?;
        } else if path.extension().is_some_and(|kind| kind == "json") {
            files.push((path, dot));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn with(input: &str, expect: &str) -> Vec<String> {
        problems(&format!(
            r#"{{ "component": "a", "case": "b", "input": {input}, "expect": {expect} }}"#
        ))
    }

    #[test]
    fn a_number_every_reader_holds_alike_has_no_problem() {
        let none = Vec::<String>::new();
        assert_eq!(
            with(
                "[9007199254740992, -9007199254740992, 9223372036854775808, 18446744073709549568, 0, 1.5, -0.0, 1e300]",
                r#"{ "ok": [9007199254740991, -9007199254740991, 0, 0.5, 1e21] }"#
            ),
            none
        );
        assert_eq!(with("null", r#"{ "error": "a" }"#), none);
        assert_eq!(problems("not JSON"), none, "the format's rule names it");
        assert_eq!(problems("{}"), none);
    }

    #[test]
    fn an_integer_past_what_a_double_holds_is_named() {
        assert_eq!(
            with(r#"{ "a": [9007199254740993] }"#, r#"{ "ok": null }"#),
            [
                "holds 9007199254740993 in its input, which a double does not hold exactly; write it as a string"
            ]
        );
        assert_eq!(with("-9007199254740993", r#"{ "ok": null }"#).len(), 1);
        assert_eq!(with("18446744073709551615", r#"{ "ok": null }"#).len(), 1);
        assert_eq!(
            with("null", r#"{ "ok": { "a": 9007199254740992 } }"#),
            [
                "expects 9007199254740992, past ±(2⁵³ − 1), which a double does not hold apart from its neighbour; write it as a tagged string"
            ]
        );
        assert_eq!(with("null", r#"{ "ok": -9007199254740992 }"#).len(), 1);
    }

    #[test]
    fn an_answer_of_negative_zero_is_named() {
        let named =
            ["expects -0, which a runner that compares integers reads as 0; write it as text"];
        assert_eq!(with("null", r#"{ "ok": -0.0 }"#), named);
        assert_eq!(with("null", r#"{ "ok": [-0] }"#), named);
        assert_eq!(with("null", r#"{ "ok": 0.0 }"#), Vec::<String>::new());
    }

    /// A directory of this test's own, removed when the test ends however it
    /// ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "lunarlight-arch-readers-{}-{name}",
                std::process::id()
            ));
            std::fs::create_dir_all(&root).expect("the directory is made");
            Self(root)
        }

        fn write(&self, path: &str, contents: &[u8]) {
            let path = self.0.join(path);
            std::fs::create_dir_all(path.parent().expect("a file is in a directory"))
                .expect("the directory is made");
            std::fs::write(path, contents).expect("the file is written");
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            // A directory that is left behind is the system's to clear.
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn every_vector_is_read_and_each_problem_led_by_its_file() {
        let scratch = Scratch::new("read");
        scratch.write("vectors/README.md", b"Not a vector.\n");
        scratch.write(
            "vectors/a/ok.json",
            br#"{ "input": 1, "expect": { "ok": 1 } }"#,
        );
        scratch.write(
            "vectors/a/deep/zero.json",
            br#"{ "input": 1, "expect": { "ok": -0.0 } }"#,
        );
        scratch.write("vectors/a/.hidden.json", b"{}");
        scratch.write("vectors/a/.kept/b.json", b"{}");
        scratch.write("vectors/a/.DS_Store", b"");
        scratch.write("vectors/a/data.xml", b"<a/>");
        assert_eq!(
            check(&scratch.0).map_err(|error| error.to_string()),
            Ok(vec![
                "vectors/a/.hidden.json has a name, or is in a directory, that begins with `.`, which one runner reads and another passes over".to_owned(),
                "vectors/a/.kept/b.json has a name, or is in a directory, that begins with `.`, which one runner reads and another passes over".to_owned(),
                "vectors/a/deep/zero.json expects -0, which a runner that compares integers reads as 0; write it as text".to_owned(),
            ])
        );
    }

    #[test]
    fn what_cannot_be_read_is_an_error() {
        let scratch = Scratch::new("unread");
        assert!(check(&scratch.0).is_err(), "there is no vectors directory");
        scratch.write("vectors/a/b.json", &[0xff]);
        assert!(check(&scratch.0).is_err(), "a vector that is not text");
    }
}
