//! `lunarlight_schema` reads any text as a schema, holds any text to one it
//! took, and reads its types, without stopping the process and within the
//! limits it is given.
//!
//! The text up to the first newline is the schema and the rest is the value.
//!
//! A schema refused is refused for what a schema can be refused for, at a
//! place of its document, named by the keyword where it names one. A value
//! checked meets the schema, or is off it at a keyword the schema has, with
//! a span within the value; a check that is not finished is refused for
//! its depth or its work, and two checks of one value answer alike. A
//! model read from a schema is read again the same, and compared with
//! itself changes nothing.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_schema::{Bound, KEYWORDS, Kind, Limits, Schema, compare};
use serde_json::Value;

/// Whether `at` is a JSON Pointer to a value of `text`, where `serde_json`
/// reads the text: it reads no number past a double, which the schema does.
fn within(text: &str, at: &str) -> bool {
    serde_json::from_str::<Value>(text).map_or(true, |value| value.pointer(at).is_some())
}

/// Whether the JSON Pointer `at` has the token `keyword`.
fn names(at: &str, keyword: &str) -> bool {
    at.split('/')
        .any(|token| token.replace("~1", "/").replace("~0", "~") == keyword)
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let (schema, value) = text.split_once('\n').unwrap_or((text, ""));
    // Small enough that every input is checked in a moment.
    let limits = Limits::new().schemas(1_000).nesting(64).work(100_000);
    let read = match Schema::read_all("", &[("", schema)], &limits) {
        Ok(read) => read,
        Err(error) => {
            assert!(
                matches!(
                    error.reason(),
                    Kind::Json(_)
                        | Kind::Untaken
                        | Kind::Dialect
                        | Kind::Invalid
                        | Kind::Pattern
                        | Kind::Remote
                        | Kind::Unresolved
                        | Kind::Duplicate
                        | Kind::Cycle
                        | Kind::TooLarge { .. }
                        | Kind::TooDeep {
                            what: Bound::Depth,
                            ..
                        }
                ),
                "{error}"
            );
            assert_eq!(error.document(), Some(""), "{error}");
            // What the JSON reader refuses is placed by its byte, which is
            // in the text, and anything else by its pointer.
            match error.offset() {
                Some(offset) => assert!(offset <= schema.len(), "{error}"),
                None => assert!(within(schema, error.at()), "{error}"),
            }
            if let Some(keyword) = error.keyword() {
                assert!(names(error.at(), keyword), "{error}");
            }
            return;
        }
    };
    let answer = read.check(value);
    match &answer {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let span = failure.span();
            assert!(
                span.start <= span.end && span.end <= value.len(),
                "{failure}"
            );
            assert_eq!(failure.document(), "");
            assert!(
                failure.keyword() == "false" || KEYWORDS.contains(&failure.keyword()),
                "{failure}"
            );
            assert!(within(schema, failure.at()), "{failure}");
        }
        Err(error) => {
            assert!(
                matches!(
                    error.reason(),
                    Kind::Json(_)
                        | Kind::TooLarge {
                            what: Bound::Bytes,
                            ..
                        }
                        | Kind::TooDeep { .. }
                        | Kind::TooMuch { .. }
                ),
                "{error}"
            );
            assert_eq!(error.document(), None, "{error}");
        }
    }
    assert_eq!(read.check(value), answer);
    match read.model() {
        Ok(model) => {
            assert_eq!(read.model().ok(), Some(model.clone()));
            assert!(compare(&model, &model).is_empty());
        }
        Err(error) => {
            assert!(
                ["unmodelled", "duplicate", "too_deep"].contains(&error.kind()),
                "{error}"
            );
            assert!(within(schema, error.at()), "{error}");
        }
    }
});
