//! Reading a bank's export, with options written as JSON.
//!
//! ```text
//! { "format": "mt940", "year": 2026, "ceilings": { "bytes": 65536 } }
//! ```
//!
//! `format` may be left out, and the file is then read as the format it is
//! detected to be. `year` is the year the file is read in, which settles a
//! two-digit year: a component reads no clock. `ceilings` names only those
//! that are lowered or raised, and the rest are the reader's own.

use lunarlight_statement::{Ceilings, Format, Options, Statement, detect};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};

/// What a file is read with.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    format: Option<String>,
    year: i16,
    #[serde(default)]
    ceilings: Lowered,
}

/// The ceilings that are not the reader's own.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Lowered {
    bytes: Option<usize>,
    line: Option<usize>,
    lines: Option<usize>,
    field: Option<usize>,
    entries: Option<usize>,
    depth: Option<usize>,
}

impl Lowered {
    fn ceilings(&self) -> Ceilings {
        let usual = Ceilings::default();
        Ceilings {
            bytes: self.bytes.unwrap_or(usual.bytes),
            line: self.line.unwrap_or(usual.line),
            lines: self.lines.unwrap_or(usual.lines),
            field: self.field.unwrap_or(usual.field),
            entries: self.entries.unwrap_or(usual.entries),
            depth: self.depth.unwrap_or(usual.depth),
        }
    }
}

/// The format `bytes` are in, by its name, without reading the whole file.
#[must_use]
pub fn detected(bytes: &[u8]) -> Option<String> {
    detect(bytes).map(|format| format.name().to_owned())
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
/// limit and never content of the file, or of kind `request` where `options`
/// cannot be read or names no format there is.
pub fn statements(bytes: &[u8], options: &str) -> Result<String, Failure> {
    let given: Given = read(options)?;
    let options = Options {
        ceilings: given.ceilings.ceilings(),
        year: given.year,
    };
    let (format, statements) = match given.format.as_deref() {
        Some(name) => {
            let format = Format::named(name).ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    format_args!("no format is named {name:?}"),
                )
            })?;
            (format, format.read(bytes, &options))
        }
        None => match lunarlight_statement::read(bytes, &options) {
            Ok((format, statements)) => (format, Ok(statements)),
            Err(error) => return Err(Failure::new(error.kind(), error)),
        },
    };
    let statements = statements.map_err(|error| Failure::new(error.kind(), error))?;
    let checks: Vec<Value> = statements.iter().map(check).collect();
    Ok(written(&json!({
        "format": format,
        "statements": statements,
        "checks": checks,
    })))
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
        assert_eq!(detected(MT940).as_deref(), Some("mt940"));
        assert_eq!(detected(b"hello"), None);
    }

    #[test]
    fn a_file_is_read_as_named_or_as_detected_and_each_statement_is_checked() {
        for options in [
            r#"{ "year": 2026 }"#,
            r#"{ "year": 2026, "format": "mt940" }"#,
        ] {
            let read: Value = serde_json::from_str(&statements(MT940, options).unwrap()).unwrap();
            assert_eq!(read["format"], "mt940");
            let count = read["statements"].as_array().unwrap().len();
            assert!(count > 0);
            assert_eq!(read["checks"].as_array().unwrap().len(), count);
        }
    }

    #[test]
    fn a_ceiling_is_kept_and_a_failure_has_the_readers_kind() {
        let low = r#"{ "year": 2026, "ceilings": { "bytes": 8 } }"#;
        assert_eq!(statements(MT940, low).unwrap_err().kind, "too_large");
        let named = r#"{ "year": 2026, "format": "mt940", "ceilings": { "bytes": 8 } }"#;
        assert_eq!(statements(MT940, named).unwrap_err().kind, "too_large");
        let every = r#"{ "year": 2026, "ceilings": { "line": 1, "lines": 1, "field": 1, "entries": 1, "depth": 1 } }"#;
        assert_ne!(statements(MT940, every).unwrap_err().kind, "request");
    }

    #[test]
    fn options_that_cannot_be_read_are_the_callers_mistake() {
        let kind = |options: &str| statements(MT940, options).unwrap_err().kind;
        assert_eq!(kind(r#"{ "year": 2026, "format": "pdf" }"#), "request");
        assert_eq!(kind(r#"{ "format": "mt940" }"#), "request");
        assert_eq!(kind(r#"{ "year": 2026, "more": 1 }"#), "request");
    }

    #[test]
    fn a_statement_that_does_not_add_up_says_by_how_much() {
        const UNBALANCED: &[u8] =
            include_bytes!("../../../vectors/statement/mt940/unbalanced.mt940");
        let answer = |bytes| -> Value {
            serde_json::from_str(&statements(bytes, r#"{ "year": 2026 }"#).unwrap()).unwrap()
        };
        assert_eq!(answer(MT940)["checks"][0], "balanced");
        assert!(answer(UNBALANCED)["checks"][0]["unbalanced"]["difference"]["minor"].is_i64());
        assert_eq!(
            check(&Statement::default()),
            json!({ "unchecked": "no_opening" })
        );
    }
}
