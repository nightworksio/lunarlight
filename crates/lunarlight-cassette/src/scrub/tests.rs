use lunarlight_redact::Keys;

use super::*;
use crate::testing::{answered, asked, cassette, exchange, headers};

const URL: &str = "https://api.example/";

/// The only exchange of what `scrub` makes of one with `body` as its response.
fn scrubbed(scrub: &Scrub, body: &str) -> Result<String, Refused> {
    let recorded = cassette(vec![exchange(asked(URL), answered(200, body))]);
    let made = scrub.scrubbed(&recorded)?;
    let response = made.exchanges[0].answer.as_ref().unwrap();
    let text = String::from_utf8(response.body.bytes().unwrap().to_vec()).unwrap();
    let flagged = matches!(response.body, Body::Held { scrubbed: true, .. });
    assert_eq!(flagged, text != body);
    Ok(text)
}

fn knowing(secret: &str) -> Scrub {
    Scrub::default().knowing([Secret::new(" "), Secret::new(secret)])
}

#[test]
fn json_stays_json_and_every_other_byte_stays() {
    let scrub = knowing("hunter2");
    for (body, expected) in [
        (
            r#"{ "token":12, "a" : "x hunter2", "pass":"ok", "list":[1.50]}"#,
            r#"{ "token":"[REDACTED]", "a" : "x [REDACTED]", "pass":"ok", "list":[1.50]}"#,
        ),
        (
            r#"{"secret":{"a":"b"},"body":"{\"token\":1}","c":[{"token":[1]}]}"#,
            r#"{"secret":"[REDACTED]","body":"{\"token\":\"[REDACTED]\"}","c":[{"token":"[REDACTED]"}]}"#,
        ),
        (
            "data: {\"token\":1,\"a\":2}\n\ndata: {\"a\":hunter2\n",
            "data: {\"token\":\"[REDACTED]\",\"a\":2}\n\ndata: {\"a\":[REDACTED]\n",
        ),
        (
            r#"[{"name":"Authorization","value":"abc"},{"key":"db_password","value":1}]"#,
            r#"[{"name":"Authorization","value":"[REDACTED]"},{"key":"db_password","value":"[REDACTED]"}]"#,
        ),
        (
            r#"[{"name":"colour","value":"red"}]"#,
            r#"[{"name":"colour","value":"red"}]"#,
        ),
        ("a=1&token=abc&b=2", "a=1&token=[REDACTED]&b=2"),
    ] {
        assert_eq!(scrubbed(&scrub, body).as_deref(), Ok(expected));
    }
}

#[test]
fn a_secret_is_taken_out_in_the_ways_it_is_usually_written() {
    let scrub = knowing("hunt er/2");
    let body = "hunt er/2 hunt%20er%2F2 hunt+er%2F2 aHVudCBlci8y";
    assert_eq!(
        scrubbed(&scrub, body).as_deref(),
        Ok("[REDACTED] [REDACTED] [REDACTED] [REDACTED]")
    );
}

#[test]
fn a_secret_written_otherwise_is_refused() {
    let refused = scrubbed(&knowing("hunt/er2"), "hunt&#47;er2").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the cassette would hold a credential:\n- exchange 0, in the body of the response"
    );
    assert!(matches!(refused, Refused::Leak(_)));
    assert_eq!(refused.kind(), "leak");
}

/// Renumbered, it would be found by nobody, and still be most of the secret.
#[test]
fn a_secret_is_looked_for_before_ids_are_renumbered() {
    let scrub = knowing("12345678/1234").renumbering(Ids::new(8..=8, 10_000_001));
    // A leak, in the body of the response, and no other refusal.
    let leaked = |scrub: &Scrub, body: &str| {
        let refused = scrubbed(scrub, body).unwrap_err();
        assert!(matches!(refused, Refused::Leak(_)), "{refused}");
        refused.to_string()
    };
    let in_the_body =
        "the cassette would hold a credential:\n- exchange 0, in the body of the response";
    assert_eq!(leaked(&scrub, "12345678&#47;1234"), in_the_body);
    let written = Scrub::default()
        .knowing([Secret::new("hunter2")])
        .replacing("colour", "hunter2");
    assert_eq!(leaked(&written, "colour"), in_the_body);
}

#[test]
fn names_and_ids_are_replaced_outside_the_markers() {
    let scrub = knowing("hunter2")
        .replacing("RED", "BLUE")
        .replacing("7777", "8888")
        .renumbering(Ids::new(4..=4, 1001));
    assert_eq!(
        scrubbed(
            &scrub,
            r#"{"a":"RED hunter2","id":5555,"to":[7777,"5555"],"token":"a"}"#
        )
        .as_deref(),
        Ok(r#"{"a":"BLUE [REDACTED]","id":1001,"to":[8888,"1001"],"token":"[REDACTED]"}"#)
    );
    let mut request = asked(&format!("{URL}5555?token=abc"));
    request.headers = headers(&["X-Id: 5555", "Cookie: a=5555"]);
    request.body = Body::new("6666");
    let failed = Exchange {
        answer: Err(lunarlight_http::UnansweredKind::Broken),
        ..exchange(request, answered(200, ""))
    };
    let made = scrub.scrubbed(&cassette(vec![failed.clone()])).unwrap();
    let request = &made.exchanges[0].request;
    assert_eq!(request.url, format!("{URL}1001?token=[REDACTED]"));
    assert_eq!(
        request.headers,
        headers(&["X-Id: 1001", "Cookie: a=[REDACTED]"])
    );
    assert_eq!(request.body.bytes(), Some(&b"1002"[..]));
    assert_eq!(made.exchanges[0].answer, failed.answer);
}

#[test]
fn the_headers_that_say_something_of_the_answer_are_kept() {
    let mut request = asked(URL);
    request.headers = headers(&[
        "Accept: */*",
        "Content-Length: 3",
        "Transfer-Encoding: chunked",
        "X-My-Token: abc",
        "X-Named-Token: [REDACTED:KEY]",
        "X-Password: a [REDACTED:KEY]",
        "X-Link: https://a.example/[REDACTED:KEY]/b",
    ]);
    let mut response = answered(200, "abc");
    response.headers = headers(&[
        "content-type: text/plain",
        "Content-Encoding: identity",
        "Content-Length: 3",
        "Server: one",
        "X-Page: 2",
        "Set-Cookie: a=abc; Path=/",
    ]);
    let scrub = Scrub::default().keeping("x-page").keeping("content-length");
    let made = scrub
        .scrubbed(&cassette(vec![exchange(request, response)]))
        .unwrap();
    assert_eq!(
        made.exchanges[0].request.headers,
        headers(&[
            "Accept: */*",
            "X-My-Token: [REDACTED]",
            "X-Named-Token: [REDACTED:KEY]",
            "X-Password: [REDACTED]",
            "X-Link: https://a.example/[REDACTED:KEY]/b",
        ])
    );
    assert_eq!(
        made.exchanges[0].answer.as_ref().unwrap().headers,
        headers(&[
            "content-type: text/plain",
            "X-Page: 2",
            "Set-Cookie: a=[REDACTED]; Path=/",
        ])
    );
}

#[test]
fn a_credential_of_a_header_is_removed_where_it_is_repeated() {
    let mut request = asked(URL);
    request.headers = headers(&["Cookie: a=0123456789abcdef"]);
    let response = answered(200, "you are 0123456789abcdef");
    let made = Scrub::default()
        .scrubbed(&cassette(vec![exchange(request, response)]))
        .unwrap();
    let body = &made.exchanges[0].answer.as_ref().unwrap().body;
    assert_eq!(body.bytes(), Some(&b"you are [REDACTED]"[..]));
}

#[test]
fn a_body_that_cannot_be_scrubbed_is_left_out() {
    let scrub = knowing("hunter2").at_most(10);
    let made = |encoding: &str, body: &[u8]| {
        let mut response = answered(200, "");
        response.headers = headers(&[&format!("Content-Encoding: {encoding}")]);
        response.body = Body::new(body);
        let mut made = scrub
            .scrubbed(&cassette(vec![exchange(asked(URL), response)]))
            .unwrap();
        made.exchanges.remove(0).answer.unwrap().body
    };
    for (encoding, body, kept) in [
        ("identity", &b"0123456789"[..], Body::new("0123456789")),
        (
            "identity",
            b"0123456789a",
            Body::Omitted(OmittedKind::TooLong),
        ),
        (
            "identity",
            b"\xffhunter2",
            Body::Omitted(OmittedKind::Secret),
        ),
        ("identity", b"\xffhunter", Body::new(b"\xffhunter")),
        ("gzip", b"a", Body::Omitted(OmittedKind::Secret)),
        ("gzip", b"", Body::new("")),
    ] {
        assert_eq!(made(encoding, body), kept, "{encoding} {body:?}");
    }
    let mut left_out = asked(URL);
    left_out.body = Body::Omitted(OmittedKind::TooLong);
    let recorded = cassette(vec![exchange(left_out, answered(200, ""))]);
    assert_eq!(scrub.scrubbed(&recorded).as_ref(), Ok(&recorded));
}

#[test]
fn the_rules_are_the_caller_s() {
    let rules = Redactor::builder().keys(Keys::none().named(&["colour"]));
    let scrub = Scrub::default().redacting(rules.clone().marker("***"));
    assert_eq!(
        scrubbed(&scrub, r#"{"colour":"red","token":"a"}"#).as_deref(),
        Ok(r#"{"colour":"[REDACTED]","token":"a"}"#)
    );
    let formatted = Refused::Format(ReadError::NotJson).to_string();
    assert_eq!(formatted, "the cassette is not JSON");
    let message = Refused::Rules(RuleError::Known).to_string();
    assert_eq!(message, RuleError::Known.to_string());
    assert_eq!(
        [
            Refused::Format(ReadError::NotJson).kind(),
            Refused::Rules(RuleError::Known).kind()
        ],
        ["format", "rules"]
    );
}

#[test]
fn a_value_too_large_to_read_goes_whole() {
    let none = Redactor::builder().keys(Keys::none()).build().unwrap();
    let redact = Redact {
        redactor: none,
        texts: BTreeMap::new(),
        names: BTreeMap::new(),
    };
    let numbers = |items: usize| Value::Array(vec![Value::from(7); items]);
    // The name is no key of these rules, so the value is read: all of it
    // where it can be, and it stays, and none of it where it is too large.
    let most = lunarlight_redact::MOST_VALUES;
    assert!(!redact.under("authorization", numbers(most - 2)));
    assert!(redact.under("authorization", numbers(most - 1)));
}
