use super::*;

use crate::{Headers, Method};

fn answer(status: u16, content_type: Option<&str>, body: &str) -> Response {
    let headers = content_type.map_or_else(Headers::new, |kind| {
        Headers::received([("Content-Type", kind)])
    });
    Response::new(status, headers, body)
}

#[test]
fn a_json_request_says_what_it_sends_and_asks_for_in_place_of_what_it_had() {
    let request = Request::new(Method::Post, SecretText::plain("https://api.example/notes"))
        .header("accept", SecretText::plain("text/html"))
        .json(r#"{"title":"t"}"#);
    let named = |name| {
        request
            .headers
            .all(name)
            .map(|value| value.expose().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(named("content-type"), [JSON]);
    assert_eq!(named("accept"), [JSON]);
    assert_eq!(request.body, br#"{"title":"t"}"#);
    assert!(!request.sealed);
}

#[test]
fn a_success_hands_over_its_body_whatever_json_it_names_or_none() {
    for content_type in [
        None,
        Some(JSON),
        Some("application/vnd.api+json; charset=utf-8"),
    ] {
        let response = answer(200, content_type, "{}");
        assert_eq!(
            response.json_body(MediaReading::Strict),
            Ok(&b"{}"[..]),
            "{content_type:?}"
        );
    }
    assert_eq!(
        answer(204, None, "").json_body(MediaReading::Strict),
        Ok(&b""[..])
    );
}

#[test]
fn a_success_that_is_no_json_or_too_long_is_refused_without_its_body() {
    for content_type in ["text/html", "not a type", "application/xml"] {
        let refused = answer(200, Some(content_type), "<html>")
            .json_body(MediaReading::Strict)
            .unwrap_err();
        assert_eq!(refused.reason(), CallKind::NotJson, "{content_type}");
        assert_eq!((refused.kind(), refused.status()), ("not_json", 200));
        assert_eq!(refused.said(), None);
        assert_eq!(refused.to_string(), "the answer is not JSON");
    }
    let long = answer(200, Some(JSON), "{}").within(1);
    let refused = long.json_body(MediaReading::Strict).unwrap_err();
    assert_eq!((refused.kind(), refused.said()), ("too_long", None));
    assert_eq!(refused.most(), Some(1));
    assert_eq!(refused.too_long(), Some(TooLong::new(1)));
    assert_eq!(
        refused.to_string(),
        "the answer is longer than is read, which is 1 byte"
    );
    // An answer read within no limit names none.
    let unbound = Response {
        body: None,
        ..answer(200, Some(JSON), "")
    };
    let refused = unbound.json_body(MediaReading::Strict).unwrap_err();
    assert_eq!((refused.kind(), refused.most()), ("too_long", None));
    assert_eq!(refused.to_string(), "the answer is longer than is read");
}

#[test]
fn an_answer_too_long_names_the_limit_it_was_read_within_and_not_the_one_asked_for() {
    // The request asked for 128 MiB, and what sent it read 1 MiB of it.
    let asked = 128 << 20;
    let long = Response::new(200, Headers::new(), vec![b' '; 2 << 20])
        .within(1 << 20)
        .within(asked);
    let refused = long.json_body(MediaReading::Strict).unwrap_err();
    assert_eq!(refused.most(), Some(1_048_576));
    assert_eq!(
        refused.to_string(),
        "the answer is longer than is read, which is 1048576 bytes"
    );
    // Only a body too long names a limit.
    let read = |status, content_type| {
        answer(status, content_type, "x")
            .within(1 << 20)
            .json_body(MediaReading::Strict)
            .unwrap_err()
            .most()
    };
    assert_eq!(read(500, Some(JSON)), None);
    assert_eq!(read(200, Some("text/html")), None);
    let refusal = answer(500, Some(JSON), "x")
        .json_body(MediaReading::Strict)
        .unwrap_err();
    assert_eq!(refusal.too_long(), None);
}

#[test]
fn a_success_s_type_is_read_as_the_caller_says_strictly_by_default() {
    let bare = answer(200, Some("application/json; charset"), "{}");
    let refused = bare.json_body(MediaReading::Strict).unwrap_err();
    assert_eq!(refused.reason(), CallKind::NotJson);
    assert_eq!(bare.json_body(MediaReading::Lenient), Ok(&b"{}"[..]));
    let html = answer(200, Some("text/html; charset"), "<html>");
    let refused = html.json_body(MediaReading::Lenient).unwrap_err();
    assert_eq!(refused.reason(), CallKind::NotJson);
}

#[test]
fn a_refusal_quotes_what_it_said_withheld_and_cut_short() {
    // A token in GitHub's form, assembled so that no scanner reads this source as holding one.
    let token = ["ghp", "_0123456789abcdef", "ABCDEF0123456789abcd"].concat();
    let said = format!(r#"{{"message":"Bad credentials","token":"{token}"}}"#);
    let refused = answer(401, Some(JSON), &said)
        .json_body(MediaReading::Strict)
        .unwrap_err();
    assert_eq!((refused.kind(), refused.status()), ("status", 401));
    let quoted = refused.said().unwrap().as_str();
    assert!(quoted.contains("Bad credentials"), "{quoted}");
    assert!(!quoted.contains(&token), "{quoted}");
    assert!(
        refused
            .to_string()
            .starts_with("the service answered 401: ")
    );

    let long = "é".repeat(MOST_SAID + 50);
    let refused = answer(500, None, &long)
        .json_body(MediaReading::Strict)
        .unwrap_err();
    assert_eq!(
        refused.said().map(|said| said.as_str().chars().count()),
        Some(MOST_SAID)
    );
    let refused = answer(502, None, &"a".repeat(MOST_READ * 2))
        .json_body(MediaReading::Strict)
        .unwrap_err();
    assert_eq!(
        refused.said().map(|said| said.as_str().len()),
        Some(MOST_SAID)
    );
}

#[test]
fn a_refusal_whose_body_was_not_read_says_its_status_alone() {
    let refused = answer(503, None, "busy")
        .within(1)
        .json_body(MediaReading::Strict)
        .unwrap_err();
    assert_eq!((refused.kind(), refused.said()), ("status", None));
    assert_eq!(refused.to_string(), "the service answered 503");
}

#[test]
fn a_body_that_is_no_utf8_is_quoted_with_what_is_not_replaced() {
    let response = Response::new(400, Headers::new(), b"bad \xFF input".to_vec());
    let refused = response.json_body(MediaReading::Strict).unwrap_err();
    assert_eq!(
        refused.said().map(Quoted::as_str),
        Some("bad \u{fffd} input")
    );
}
