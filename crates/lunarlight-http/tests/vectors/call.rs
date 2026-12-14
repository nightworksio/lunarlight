//! The `call/` cases: an answer to a JSON call read, a request made to
//! send JSON, and a request refused for a header it was given, as the head
//! of `vectors.rs` describes them.

use lunarlight_http::{Headers, Method, Request, Response, UnansweredKind};
use lunarlight_secret::withheld::Quoted;
use lunarlight_secret::{Secret, SecretText};
use serde_json::{Value as Json, json};

use crate::runner::{Input, reading};

/// The answer to a vector of `case` below `call/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    let headers = input.headers.clone().expect("the vector names headers");
    let body = input.body.clone();
    if case.starts_with("call/unsendable/") {
        return unsendable(headers, input);
    }
    if case.starts_with("call/request/") {
        let mut request = Request::new(Method::Post, SecretText::plain("https://api.example/"));
        for (name, value) in headers {
            request = request.header(name, SecretText::plain(value));
        }
        let request = request.json(body.expect("a request's body"));
        if let Some(refused) = request.headers.unsendable() {
            return json!({ "error": refused.kind(), "at": refused.at() });
        }
        let headers = request
            .headers
            .iter()
            .map(|(name, value)| json!([name, value.expose().as_str()]));
        return json!({ "ok": {
            "headers": headers.collect::<Vec<_>>(),
            "body": String::from_utf8(request.body).expect("UTF-8"),
        } });
    }
    assert!(
        case.starts_with("call/answer/"),
        "{case} is no kind of case this runner knows"
    );
    let status = input.status.expect("the vector names a status");
    let response = Response {
        status,
        headers: Headers::received(headers),
        body: body.map(String::into_bytes),
        most: input.most_bytes.unwrap_or(usize::MAX),
    };
    match response.json_body(reading(input)) {
        Ok(body) => json!({ "ok": { "body": String::from_utf8_lossy(body) } }),
        Err(refused) => json!({ "ok": {
            "kind": refused.kind(),
            "status": refused.status(),
            "said": refused.said().map(Quoted::as_str),
            "most_bytes": refused.most(),
        } }),
    }
}

/// The answer to a vector of `call/unsendable/`: the refusal of the
/// first header given that cannot be written, which names the secret
/// the fault is in.
fn unsendable(headers: Vec<(String, String)>, input: &Input) -> Json {
    let url = input.url.as_deref().expect("the vector names a URL");
    let mut request = Request::new(Method::Get, SecretText::plain(url));
    for (name, value) in headers {
        request = request.header(name, SecretText::plain(value));
    }
    let name = input.name.clone().expect("the vector names a header");
    let before = input
        .text
        .as_deref()
        .expect("the vector names the text before");
    let value = input.value.as_deref().expect("the vector names a secret");
    let secret = Secret::named_if(input.named.as_deref(), value);
    let request = request.header(name, SecretText::plain(before).and_secret(secret));
    let Some(fault) = request.headers.unsendable() else {
        assert_eq!(request.unsendable(), None);
        return json!({ "ok": null });
    };
    let error = request.unsendable().expect("a header no client sends");
    assert_eq!(error.unanswered(), UnansweredKind::Unsendable);
    json!({ "ok": {
        "kind": fault.kind(),
        "at": fault.at(),
        "secret": fault.secret(),
        "says": fault.to_string(),
        "reason": error.reason(),
    } })
}
