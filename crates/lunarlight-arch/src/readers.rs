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

use crate::workspace::{ReadError, entries};

/// The largest integer a double holds with every integer below it.
const EXACT: u128 = 1 << 53;

/// What is wrong with one vector for a reader of some language, as
/// sentences without the file's name.
///
/// A number is judged as it is written, and not as one reader reads it:
/// `serde_json` reads `18446744073709551617` as a double, as JavaScript
/// does, where PHP reads it as a string or a float and Python as an integer,
/// so the reading of one language cannot say what the others read.
#[must_use]
pub fn problems(text: &str) -> Vec<String> {
    if serde_json::from_str::<serde_json::Value>(text).is_err() {
        // A file that is not JSON is the format's rule to name.
        return Vec::new();
    }
    let mut found = Vec::new();
    for (under, number) in written_numbers(text) {
        let size = integer(number);
        match under {
            Some("input") if size.is_some_and(|size| !held_exactly(size)) => {
                found.push(format!(
                    "holds {number} in its input, which a double does not hold exactly; write it as a string"
                ));
            }
            Some("expect") => {
                if size.is_some_and(|size| size >= EXACT) {
                    found.push(format!(
                        "expects {number}, past ±(2⁵³ − 1), which a double does not hold apart from its neighbour; write it as a tagged string"
                    ));
                }
                if negative_zero(number) {
                    found.push(format!(
                        "expects {number}, a negative zero, which a runner that compares integers reads as 0; write it as text"
                    ));
                }
            }
            _ => {}
        }
    }
    found
}

/// Every number of a JSON text as it is written, each with the key of the
/// outermost object it is under, if it is under one. The text is JSON.
fn written_numbers(text: &str) -> Vec<(Option<&str>, &str)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    let mut depth = 0_usize;
    let mut under = None;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'"' => {
                let start = at + 1;
                at = start;
                while let Some(&inside) = bytes.get(at) {
                    match inside {
                        b'\\' => at += 2,
                        b'"' => break,
                        _ => at += 1,
                    }
                }
                let string = text.get(start..at);
                at += 1;
                let next = bytes
                    .get(at..)
                    .and_then(|rest| rest.iter().find(|byte| !byte.is_ascii_whitespace()));
                if depth == 1 && next == Some(&b':') {
                    under = string;
                }
            }
            b'{' | b'[' => {
                depth += 1;
                at += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                at += 1;
            }
            b'-' | b'0'..=b'9' => {
                let start = at;
                while bytes
                    .get(at)
                    .is_some_and(|byte| byte.is_ascii_digit() || b"-+.eE".contains(byte))
                {
                    at += 1;
                }
                found.extend(text.get(start..at).map(|number| (under, number)));
            }
            _ => at += 1,
        }
    }
    found
}

/// The size of a number written as an integer, or `None` for one written
/// with a fraction or an exponent, which every reader reads as a double. A
/// size past 2¹²⁸ is `u128::MAX`, which no double holds exactly either.
fn integer(written: &str) -> Option<u128> {
    let digits = written.strip_prefix('-').unwrap_or(written);
    (!digits.contains(['.', 'e', 'E'])).then(|| digits.parse().unwrap_or(u128::MAX))
}

/// Whether a number is written as a negative zero, such as `-0`, `-0.0` or
/// `-0e5`.
fn negative_zero(written: &str) -> bool {
    written.strip_prefix('-').is_some_and(|rest| {
        rest.split(['e', 'E'])
            .next()
            .is_some_and(|mantissa| mantissa.chars().all(|digit| digit == '0' || digit == '.'))
    })
}

/// Whether a double holds the integer of this size exactly: every one up to
/// 2⁵³ and, past it, one whose bits from its highest to its lowest set one
/// are no more than 53, such as 2⁶³, which an input holds to ask that a
/// number past what a reader takes is refused.
fn held_exactly(size: u128) -> bool {
    size.checked_shr(size.trailing_zeros()).unwrap_or(0) <= EXACT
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

    /// The numbers each language reads otherwise, which `serde_json`
    /// reads as doubles.
    #[test]
    fn a_number_is_judged_as_it_is_written_and_not_as_one_reader_reads_it() {
        for written in [
            "18446744073709551617",
            "-9223372036854775809",
            "100000000000000000001",
            "1000000000000000000000000000000000000000001",
        ] {
            assert_eq!(
                with(&format!("[{written}]"), r#"{ "ok": null }"#),
                [format!(
                    "holds {written} in its input, which a double does not hold exactly; write it as a string"
                )]
            );
            assert_eq!(with("null", &format!(r#"{{ "ok": {written} }}"#)).len(), 1);
        }
        assert_eq!(
            with("1e300", r#"{ "ok": [1.5e300, 100000000000000000001.0] }"#),
            Vec::<String>::new(),
            "a number with a fraction or an exponent is a double to every reader"
        );
    }

    #[test]
    fn only_the_numbers_of_the_input_and_the_answer_are_judged_where_they_are() {
        let text = r#"{ "component": "a", "case": "9007199254740993",
            "input": { "expect": "-0", "a\"b": [1, { "input": 2 }], "c": "]" },
            "expect": { "ok": { "input": 9007199254740993 } },
            "other": 9007199254740993 }"#;
        assert_eq!(
            problems(text),
            [
                "expects 9007199254740993, past ±(2⁵³ − 1), which a double does not hold apart from its neighbour; write it as a tagged string"
            ]
        );
        assert_eq!(
            written_numbers(r#"{"a" : 1, "b": [2, -3.5e+2], "c": {"d": 4}}"#),
            [
                (Some("a"), "1"),
                (Some("b"), "2"),
                (Some("b"), "-3.5e+2"),
                (Some("c"), "4")
            ]
        );
        assert_eq!(written_numbers("[1]"), [(None, "1")]);
    }

    #[test]
    fn an_answer_of_negative_zero_is_named() {
        let named = |written: &str| {
            [format!(
                "expects {written}, a negative zero, which a runner that compares integers reads as 0; write it as text"
            )]
        };
        for written in ["-0.0", "-0", "-0e5", "-0.000E-1"] {
            assert_eq!(
                with("null", &format!(r#"{{ "ok": [{written}] }}"#)),
                named(written)
            );
        }
        for written in ["0.0", "0", "-0.5", "-10", "-1e-300"] {
            assert_eq!(
                with("null", &format!(r#"{{ "ok": [{written}] }}"#)),
                Vec::<String>::new(),
                "{written}"
            );
        }
        assert_eq!(
            with("-0.0", r#"{ "ok": null }"#),
            Vec::<String>::new(),
            "an input keeps its sign"
        );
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
                "vectors/a/deep/zero.json expects -0.0, a negative zero, which a runner that compares integers reads as 0; write it as text".to_owned(),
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
