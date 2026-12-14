//! The `range/` cases: a `Range` and a `Content-Range` read and written,
//! a whole's answer to a range, and what came back held to what was
//! asked, as the head of `vectors.rs` describes them.

use lunarlight_http::range::{self, Answer, Received};
use lunarlight_http::{ByteRange, ByteRangeError, ByteRanges, ContentRange, Headers, Method};
use lunarlight_http::{PartError, Response};
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The answer to a vector below `range/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    if case.starts_with("range/read/") {
        let field = input.field.as_deref().expect("the vector names a field");
        return match ByteRanges::read(field) {
            Ok(ranges) => json!({ "ok": {
                "ranges": ranges.ranges().iter().map(shown).collect::<Vec<_>>(),
                "written": ranges.to_string(),
            } }),
            Err(refused) => refusal(refused),
        };
    }
    if case.starts_with("range/content/") {
        let field = input.field.as_deref().expect("the vector names a field");
        return match ContentRange::read(field) {
            Ok(range) => json!({ "ok": content(range) }),
            Err(refused) => refusal(refused),
        };
    }
    let headers = Headers::received(input.headers.clone().expect("the vector names headers"));
    if case.starts_with("range/answer/") {
        let method = match input.method.as_deref().expect("the vector names a method") {
            "GET" => Method::Get,
            "HEAD" => Method::Head,
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "PATCH" => Method::Patch,
            "DELETE" => Method::Delete,
            other => panic!("{other} is no method a vector names"),
        };
        let length = input.length.as_deref().expect("the vector names a length");
        let length = length
            .parse()
            .expect("a whole's length is its decimal digits");
        let answer = range::answer(method, &headers, length);
        let content_range = answer.content_range().map(|range| range.to_string());
        let part = match answer {
            Answer::Part(range) => range.part(),
            Answer::Whole | Answer::Unsatisfiable(_) => None,
        };
        let part = part.map(|part| {
            json!({
                "first": decimal(part.first()),
                "last": decimal(part.last()),
                "length": decimal(part.length()),
            })
        });
        return json!({ "ok": {
            "status": answer.status(),
            "content_range": content_range,
            "part": part,
        } });
    }
    assert!(
        case.starts_with("range/received/"),
        "{case} is no kind of case this runner knows"
    );
    let asked = input.asked.as_deref().map(|spec| {
        let ranges = ByteRanges::read(&format!("bytes={spec}")).expect("a range a vector asks for");
        ranges.ranges()[0]
    });
    let status = input.status.expect("the vector names a status");
    let response = Response::new(status, headers, "");
    match range::received(asked, &response) {
        Ok(Received::Whole) => json!({ "ok": "whole" }),
        Ok(Received::Part(range)) => json!({ "ok": content(range) }),
        Err(refused) => part_refusal(refused),
    }
}

/// A range of a `Range`, as a vector holds it.
fn shown(range: &ByteRange) -> Json {
    json!({
        "first": range.first().map(decimal),
        "last": range.last().map(decimal),
        "suffix": range.suffix_length().map(decimal),
    })
}

/// A `Content-Range`, as a vector holds it.
fn content(range: ContentRange) -> Json {
    let part = range.part();
    json!({
        "first": part.map(|part| decimal(part.first())),
        "last": part.map(|part| decimal(part.last())),
        "complete": range.complete().map(decimal),
        "written": range.to_string(),
    })
}

/// A byte's position or a length as a vector holds it: its decimal digits,
/// since one may be past what a reader that holds every number as a double
/// holds exactly.
fn decimal(position: u64) -> String {
    position.to_string()
}

/// A range that is not read, as a vector holds it.
fn refusal(refused: ByteRangeError) -> Json {
    json!({ "error": refused.kind(), "at": refused.at() })
}

/// What came back that is not what was asked, as a vector holds it.
fn part_refusal(refused: PartError) -> Json {
    json!({ "error": refused.kind() })
}
