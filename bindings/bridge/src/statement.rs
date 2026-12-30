//! Detecting the format of a bank's export from its bytes, and reading it
//! with options written as JSON.
//!
//! ```text
//! { "format": "mt940", "year": 2026, "limits": { "bytes": 65536 } }
//! ```
//!
//! `format` may be left out, and the file is then read as the format it is
//! detected to be. `year` is the year the file is read in, which settles a
//! two-digit year: a component reads no clock. `limits` names only those
//! that are lowered or raised, and the rest are the reader's own. A year a
//! reader does not read in, a limit that is no whole number of zero or
//! more, and a limit or a format there is not are refused in the words the
//! crate refuses them in, which every language shares: so `year` and each
//! limit are taken as any JSON value, and one of the wrong shape is refused
//! as the year or the limit it is, not as JSON that cannot be read.
//!
//! A host whose options are made apart from the file, before it is read,
//! checks them where they are made with [`check_options`], and names the
//! formats with [`formats`] and [`format()`].

use std::collections::BTreeMap;

use lunarlight_said::{Argument, Says as _};
use lunarlight_statement::{Error, Format, Limits, Options, Statement};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};
use crate::given::never_null;

/// What a file is read with.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    /// Null where it is detected, as the vectors say.
    format: Option<String>,
    /// The year, which is looked at before anything else.
    #[serde(default)]
    year: Value,
    /// The limits that are not the reader's own, by their names.
    #[serde(default, deserialize_with = "never_null")]
    limits: Option<BTreeMap<String, Value>>,
}

/// The format `bytes` are in, by its name, without reading the whole file.
#[must_use]
pub fn detect(bytes: &[u8]) -> Option<String> {
    lunarlight_statement::detect(bytes).map(|format| format.name().to_owned())
}

/// The name of every format, in the order [`detect`] tries them, as JSON.
#[must_use]
pub fn formats() -> String {
    let names: Vec<&str> = Format::ALL.iter().map(|format| format.name()).collect();
    written(&names)
}

/// The format `name` names, by the name it has in every language.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for a format there is not, in the words
/// the crate refuses it in.
pub fn format(name: &str) -> Result<String, Failure> {
    known(name).map(|format| format.name().to_owned())
}

/// The format `name` names.
fn known(name: &str) -> Result<Format, Failure> {
    name.parse()
        .map_err(|refused| Failure::new(Failure::REQUEST, refused))
}

/// The options `options` writes, `{ "year", "limits", "format" }`,
/// checked as [`read_statements`] checks them, without reading a file.
///
/// # Errors
///
/// As [`read_statements`] refuses its options.
pub fn check_options(options: &str) -> Result<(), Failure> {
    let given: Given = read(options)?;
    self::options(&given)?;
    given.format.as_deref().map(known).transpose()?;
    Ok(())
}

/// The options of a reader that `given` names: the year first, and then
/// each limit.
fn options(given: &Given) -> Result<Options, Failure> {
    let mut options = Options::in_given_year(given.year.as_i64())
        .map_err(|refused| Failure::new(Failure::REQUEST, refused))?;
    for (name, limit) in given.limits.iter().flatten() {
        let limit = Limits::limit(limit.as_i64())
            .map_err(|refused| Failure::new(Failure::REQUEST, refused))?;
        options
            .limits
            .set(name, limit)
            .map_err(|refused| Failure::new(Failure::REQUEST, refused))?;
    }
    Ok(options)
}

/// Every statement of the file, and the self-check of each:
/// `{ "format", "statements": [ … ], "checks": [ … ] }`.
///
/// A check is `"balanced"`, `{ "unchecked": "<why>" }`, or
/// `{ "unbalanced": { "difference": { "minor", "currency" } } }`: a statement
/// that does not add up is read all the same, and the difference is part of
/// the answer.
///
/// # Errors
///
/// A [`Failure`] of the kind of the reader's error, which carries a line or a
/// limit, each in its detail too, and never content of the file, or of kind
/// `request` where `options`
/// cannot be read, give a year or a limit no reader takes, or name a
/// limit or a format there is not.
pub fn read_statements(bytes: &[u8], options: &str) -> Result<String, Failure> {
    let given: Given = read(options)?;
    let options = self::options(&given)?;
    let (format, statements) = match given.format.as_deref() {
        Some(name) => {
            let format = known(name)?;
            (format, format.read(bytes, &options))
        }
        None => match lunarlight_statement::read(bytes, &options) {
            Ok((format, statements)) => (format, Ok(statements)),
            Err(error) => return Err(refused(&error)),
        },
    };
    let statements = statements.map_err(|error| refused(&error))?;
    let checks: Vec<Value> = statements.iter().map(check).collect();
    Ok(written(&json!({
        "format": format,
        "statements": statements,
        "checks": checks,
    })))
}

/// The failure `error` is, with each value its sentence holds in the detail
/// by its name there, such as `line`, each as a text: a package that says it
/// in another language makes the message of them anew.
fn refused(error: &Error) -> Failure {
    let mut failure = Failure::new(error.kind(), error)
        .explained_by(error)
        .said_by(error);
    for given in error.said().arguments() {
        if let Argument::Whole(number) = given.argument() {
            failure = failure.with(given.name(), number.to_string());
        }
        if let Argument::Text(text) = given.argument() {
            failure = failure.with(given.name(), text.as_ref());
        }
    }
    failure
}

fn check(statement: &Statement) -> Value {
    match statement.check() {
        Ok(verdict) => json!(verdict),
        Err(unbalanced) => json!({ "unbalanced": unbalanced }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MT940: &[u8] = include_bytes!("../../../vectors/statement/mt940/swift-envelope.mt940");

    #[test]
    fn a_file_is_detected_by_the_name_of_its_format() {
        assert_eq!(detect(MT940).as_deref(), Some("mt940"));
        assert_eq!(detect(b"hello"), None);
    }

    #[test]
    fn a_file_is_read_as_named_or_as_detected_and_each_statement_is_checked() {
        for options in [
            r#"{ "year": 2026 }"#,
            r#"{ "year": 2026, "format": "mt940" }"#,
        ] {
            let read: Value =
                serde_json::from_str(&read_statements(MT940, options).unwrap()).unwrap();
            assert_eq!(read["format"], "mt940");
            let count = read["statements"].as_array().unwrap().len();
            assert!(count > 0);
            assert_eq!(read["checks"].as_array().unwrap().len(), count);
        }
    }

    #[test]
    fn a_limit_is_kept_and_a_failure_has_the_readers_kind() {
        let low = r#"{ "year": 2026, "limits": { "bytes": 8 } }"#;
        assert_eq!(read_statements(MT940, low).unwrap_err().kind, "too_large");
        let named = r#"{ "year": 2026, "format": "mt940", "limits": { "bytes": 8 } }"#;
        assert_eq!(read_statements(MT940, named).unwrap_err().kind, "too_large");
        let every = r#"{ "year": 2026, "limits": { "line": 1, "lines": 1, "field": 1, "entries": 1, "depth": 1 } }"#;
        assert_ne!(read_statements(MT940, every).unwrap_err().kind, "request");
    }

    #[test]
    fn a_refused_file_says_each_value_of_its_sentence_by_name() {
        let refused = |bytes: &[u8], options: &str| {
            let failure = read_statements(bytes, options).unwrap_err();
            (failure.kind, Value::Object(failure.detail))
        };
        let short = r#"{ "year": 2026, "format": "mt940", "limits": { "line": 20 } }"#;
        assert_eq!(
            refused(MT940, short),
            ("line_too_long", json!({ "line": "1", "limit": "20" }))
        );
        let lacking =
            include_bytes!("../../../vectors/statement/csv/ing-nl/without-mededelingen.csv");
        assert_eq!(
            refused(lacking, r#"{ "year": 2026, "format": "ing-nl-csv" }"#),
            ("missing_column", json!({ "name": "Mededelingen" }))
        );
        assert_eq!(
            refused(b"hello", r#"{ "year": 2026 }"#),
            ("not_this_format", json!({}))
        );
    }

    #[test]
    fn options_that_cannot_be_read_are_the_callers_mistake() {
        let kind = |options: &str| read_statements(MT940, options).unwrap_err().kind;
        assert_eq!(kind(r#"{ "year": 2026, "format": "pdf" }"#), "request");
        assert_eq!(kind(r#"{ "year": 2026, "more": 1 }"#), "request");
        let said = |options: &str| read_statements(MT940, options).unwrap_err().message;
        assert_eq!(
            said(r#"{ "year": 2026, "format": "MT940\u0007" }"#),
            r#"there is no format "MT940\u{7}"; did you mean "mt940"?"#
        );
        assert_eq!(
            said(r#"{ "year": 2026, "limits": { "pages": 1 } }"#),
            r#"there is no limit "pages""#
        );
    }

    #[test]
    fn a_year_or_a_limit_of_any_shape_is_refused_in_the_crates_words() {
        let refused = |options: &str| {
            let failure = read_statements(MT940, options).unwrap_err();
            assert_eq!(failure.kind, "request");
            failure.message
        };
        for year in [
            "",
            r#", "year": "2026""#,
            r#", "year": 2026.5"#,
            r#", "year": 32768"#,
            r#", "year": null"#,
        ] {
            assert_eq!(
                refused(&format!(r#"{{ "format": "mt940"{year} }}"#)),
                "the year is outside what a reader reads"
            );
        }
        for limit in ["-1", "1.5", r#""1""#, "null", "true", "9223372036854775808"] {
            assert_eq!(
                refused(&format!(
                    r#"{{ "year": 2026, "limits": {{ "pages": {limit} }} }}"#
                )),
                "a limit is a whole number of zero or more"
            );
        }
        assert_eq!(
            refused(r#"{ "year": -32769, "limits": { "bytes": -1 }, "format": "pdf" }"#),
            "the year is outside what a reader reads"
        );
        assert_eq!(
            refused(r#"{ "year": 2026, "limits": { "bytes": -1 }, "format": "pdf" }"#),
            "a limit is a whole number of zero or more"
        );
        let nulled = read_statements(MT940, r#"{ "year": 2026, "limits": null }"#);
        assert_eq!(nulled.unwrap_err().kind, Failure::REQUEST);
    }

    #[test]
    fn the_formats_are_named_and_options_are_checked_without_a_file() {
        let names: Vec<String> = serde_json::from_str(&formats()).unwrap();
        assert_eq!(names.len(), Format::ALL.len());
        assert!(names.contains(&"mt940".to_owned()));
        assert_eq!(format("mt940").as_deref(), Ok("mt940"));
        assert_eq!(
            format("pdf").unwrap_err().message,
            r#"there is no format "pdf""#
        );
        assert_eq!(check_options(r#"{ "year": 2026 }"#), Ok(()));
        let limit = r#"{ "year": 2026, "limits": { "bytes": 8 }, "format": "mt940" }"#;
        assert_eq!(check_options(limit), Ok(()));
        let refused = |options: &str| check_options(options).unwrap_err().message;
        assert_eq!(refused("{}"), "the year is outside what a reader reads");
        assert_eq!(
            refused(r#"{ "year": 2026, "limits": { "bytes": -1 } }"#),
            "a limit is a whole number of zero or more"
        );
        assert_eq!(
            refused(r#"{ "year": 2026, "limits": { "pages": 1 } }"#),
            r#"there is no limit "pages""#
        );
        assert_eq!(
            refused(r#"{ "year": 2026, "format": "pdf" }"#),
            r#"there is no format "pdf""#
        );
        assert_eq!(check_options("[]").unwrap_err().kind, "request");
    }

    #[test]
    fn a_statement_that_does_not_add_up_says_by_how_much() {
        const UNBALANCED: &[u8] =
            include_bytes!("../../../vectors/statement/mt940/unbalanced.mt940");
        let answer = |bytes| -> Value {
            serde_json::from_str(&read_statements(bytes, r#"{ "year": 2026 }"#).unwrap()).unwrap()
        };
        assert_eq!(answer(MT940)["checks"][0], "balanced");
        assert!(answer(UNBALANCED)["checks"][0]["unbalanced"]["difference"]["minor"].is_i64());
        assert_eq!(
            check(&Statement::default()),
            json!({ "unchecked": "no_opening" })
        );
    }
}
