//! The `multipart/` cases: a form in parts read from a body, one part of
//! a name asked for, the boundary a `Content-Type` names, and whether a
//! name is safe as a file's, as the head of `vectors.rs` describes them.

use lunarlight_http::MultipartError;
use lunarlight_http::multipart::{self, Boundary, Limits, Multipart};
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The answer to a vector below `multipart/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    if case.starts_with("multipart/boundary/") {
        let said = input.content_type.as_deref();
        let said = said.expect("the vector names a content type");
        let boundary = Boundary::of(said);
        return json!({ "ok": boundary.as_ref().map(Boundary::as_str) });
    }
    if case.starts_with("multipart/name/") {
        let text = input.text.as_deref().expect("the vector names a text");
        return json!({ "ok": multipart::safe_name(text).is_some() });
    }
    let boundary = input.boundary.as_deref().and_then(Boundary::new);
    let boundary = boundary.expect("the vector names a boundary");
    let body = input.body.as_deref().expect("the vector names a body");
    let read = match Multipart::read(body.as_bytes(), &boundary, limits(input)) {
        Ok(read) => read,
        Err(refused) => return refusal(refused),
    };
    if case.starts_with("multipart/get/") {
        let name = input.name.as_deref().expect("the vector names a name");
        return match read.get(name) {
            Ok(part) => json!({ "ok": part.map(|part| part.text().expect("a part of text")) }),
            Err(refused) => refusal(refused),
        };
    }
    assert!(
        case.starts_with("multipart/read/"),
        "{case} is no kind of case this runner knows"
    );
    let parts: Vec<Json> = read
        .parts()
        .iter()
        .map(|part| {
            json!({
                "name": part.name(),
                "file_name": part.file_name(),
                "safe_name": part.safe_name(),
                "content_type": part.content_type(),
                "headers": part.headers().collect::<Vec<_>>(),
                "content": part.text().expect("a part of text"),
                "at": part.at(),
            })
        })
        .collect();
    json!({ "ok": { "parts": parts, "repeated": read.repeated() } })
}

/// The limits a vector is read within: the reader's own, but for each it
/// names.
fn limits(input: &Input) -> Limits {
    let mut limits = Limits::new();
    if let Some(most) = input.most_bytes {
        limits = limits.bytes(most);
    }
    if let Some(most) = input.most_parts {
        limits = limits.parts(most);
    }
    if let Some(most) = input.most_header_bytes {
        limits = limits.header_bytes(most);
    }
    if let Some(most) = input.most_part_bytes {
        limits = limits.part_bytes(most);
    }
    if let Some(most) = input.most_name_bytes {
        limits = limits.name_bytes(most);
    }
    limits
}

/// A form in parts that is not read, as a vector holds it: its kind, the
/// byte of the body, and the part where it is in one.
fn refusal(refused: MultipartError) -> Json {
    let mut answer = json!({ "error": refused.kind(), "at": refused.at() });
    if let (Some(part), Some(held)) = (refused.part(), answer.as_object_mut()) {
        held.insert("part".to_owned(), json!(part));
    }
    answer
}
