use lunarlight_redact::{Keys, Shape};
use lunarlight_testkit::vectors::hex;

use super::*;
use crate::testing::{answered, asked, cassette, exchange, headers};

const URL: &str = "https://api.example/";

/// The only exchange of what `scrub` makes of one with `body` as its response.
fn scrubbed(scrub: &Scrub, body: &str) -> Result<String, ScrubError> {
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
    assert!(matches!(refused, ScrubError::Leak(_)));
    assert_eq!(refused.kind(), "leak");
}

/// Renumbered, it would be found by nobody, and still be most of the secret.
#[test]
fn a_secret_is_looked_for_before_ids_are_renumbered() {
    let scrub = knowing("12345678/1234").renumbering(Ids::new(8..=8, 10_000_001));
    // A leak, in the body of the response, and no other refusal.
    let leaked = |scrub: &Scrub, body: &str| {
        let refused = scrubbed(scrub, body).unwrap_err();
        assert!(matches!(refused, ScrubError::Leak(_)), "{refused}");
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
fn a_compressed_body_is_left_out_by_its_first_bytes_or_its_type() {
    let made = |header: &str, body: &[u8]| {
        let mut response = answered(200, "");
        response.headers = headers(&[header]);
        response.body = Body::new(body);
        let mut made = Scrub::default()
            .scrubbed(&cassette(vec![exchange(asked(URL), response)]))
            .unwrap();
        made.exchanges.remove(0).answer.unwrap().body
    };
    let secret = Body::Omitted(OmittedKind::Secret);
    for magic in COMPRESSED_MAGIC {
        let body = [*magic, &b"\xff"[..]].concat();
        assert_eq!(
            made("Content-Type: application/octet-stream", &body),
            secret,
            "{magic:?}"
        );
        // Too short to be the container, it is what it is.
        let front = &magic[..magic.len() - 1];
        let short = [front, &b"\xff"[..]].concat();
        assert_eq!(
            made("X-A: b", &short),
            Body::new(short.clone()),
            "{magic:?}"
        );
    }
    // A text that opens as a container does is text, which the gate reads.
    assert_eq!(made("X-A: b", b"BZh text"), Body::new("BZh text"));
    for media in COMPRESSED_TYPES {
        let header = format!("content-type: {} ; charset=x", media.to_ascii_uppercase());
        assert_eq!(made(&header, b"a"), secret, "{media}");
        assert_eq!(
            made(&format!("X-Type: {media}"), b"a"),
            Body::new("a"),
            "{media}"
        );
    }
    assert_eq!(made("Content-Type: text/plain", b"a"), Body::new("a"));
    assert_eq!(made("Content-Type: application/gzip", b""), Body::new(""));
}

#[test]
fn a_header_named_for_a_credential_is_withheld_unless_a_test_shows_it() {
    let recorded = |value: &str| {
        let mut request = asked(URL);
        request.headers = headers(&[&format!("X-Hub-Signature: {value}")]);
        cassette(vec![exchange(
            request,
            answered(200, "sha1=0123456789abcdef0"),
        )])
    };
    let header = |made: &Cassette| made.exchanges[0].request.headers[0].1.clone();
    let body = |made: &Cassette| {
        let answer = made.exchanges[0].answer.as_ref().unwrap();
        String::from_utf8(answer.body.bytes().unwrap().to_vec()).unwrap()
    };
    let withheld = Scrub::default()
        .scrubbed(&recorded("sha1=0123456789abcdef0"))
        .unwrap();
    assert_eq!(header(&withheld), "[REDACTED]");
    assert_eq!(body(&withheld), "[REDACTED]");
    let shown = Scrub::default()
        .showing("x-hub-signature")
        .scrubbed(&recorded("sha1=0123456789abcdef0"))
        .unwrap();
    assert_eq!(header(&shown), "sha1=0123456789abcdef0");
    assert_eq!(body(&shown), "sha1=0123456789abcdef0");
}

#[test]
fn the_rules_are_the_caller_s() {
    let rules = Redactor::builder().keys(Keys::none().named(&["colour"]));
    let scrub = Scrub::default().redacting(rules.clone().marker("***"));
    assert_eq!(
        scrubbed(&scrub, r#"{"colour":"red","token":"a"}"#).as_deref(),
        Ok(r#"{"colour":"[REDACTED]","token":"a"}"#)
    );
    // And a header of such a name is withheld whole, but where a test shows it.
    let header = |scrub: &Scrub| {
        let mut request = asked(URL);
        request.headers = headers(&["colour: red", "shade: red"]);
        let recorded = cassette(vec![exchange(request, answered(200, ""))]);
        scrub.scrubbed(&recorded).unwrap().exchanges[0]
            .request
            .headers
            .clone()
    };
    let scrub = Scrub::default().redacting(rules.clone());
    assert_eq!(
        header(&scrub),
        headers(&["colour: [REDACTED]", "shade: red"])
    );
    let shown = scrub.showing("Colour");
    assert_eq!(header(&shown), headers(&["colour: red", "shade: red"]));
    let formatted = ScrubError::Format(ReadError::NotJson).to_string();
    assert_eq!(formatted, "the cassette is not JSON");
    let message = ScrubError::Rules(RuleError::Known).to_string();
    assert_eq!(message, RuleError::Known.to_string());
    assert_eq!(
        [
            ScrubError::Format(ReadError::NotJson).kind(),
            ScrubError::Rules(RuleError::Known).kind()
        ],
        ["format", "rules"]
    );
}

#[test]
fn a_value_too_large_to_read_goes_whole() {
    let none = Redactor::builder().keys(Keys::none()).build().unwrap();
    let redact = Redact {
        redactor: none,
        shown: &[],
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

/// A scrub that takes the segment after `/password/reset/` out of a path.
fn resetting() -> Scrub {
    let mut shapes = Shape::standard().unwrap();
    shapes.push(Shape::segment_after("reset", "/password/reset/").unwrap());
    Scrub::default().redacting(Redactor::builder().shapes(shapes))
}

fn body_of(answer: &Result<Answered, lunarlight_http::UnansweredKind>) -> &str {
    let bytes = answer.as_ref().unwrap().body.bytes().unwrap();
    std::str::from_utf8(bytes).unwrap()
}

/// A mail API's answer hands the reset link out before the reset is asked
/// for, under a name no rule reads.
#[test]
fn what_is_taken_from_a_url_is_taken_from_every_exchange() {
    let token = "f3a9c2e17b4d8a06";
    let sent = exchange(
        asked(URL),
        answered(200, &format!(r#"{{"preview":"Reset: {URL}r?t={token}"}}"#)),
    );
    let mut request = asked(&format!("{URL}password/reset/{token}?email=a"));
    request.headers = headers(&[&format!("X-Reset: {token}")]);
    let mut response = answered(
        200,
        &format!(r#"<input type="hidden" name="t" value="{token}"> {token:?}"#),
    );
    response.headers = headers(&[&format!("Location: /done?from={token}")]);
    let made = resetting()
        .scrubbed(&cassette(vec![sent, exchange(request, response)]))
        .unwrap();
    let [first, second] = &made.exchanges[..] else {
        panic!("two exchanges");
    };
    assert_eq!(
        body_of(&first.answer),
        format!(r#"{{"preview":"Reset: {URL}r?t=[REDACTED]"}}"#)
    );
    assert_eq!(
        second.request.url,
        format!("{URL}password/reset/[REDACTED]?email=a")
    );
    assert_eq!(second.request.headers, headers(&["X-Reset: [REDACTED]"]));
    assert_eq!(
        body_of(&second.answer),
        r#"<input type="hidden" name="t" value="[REDACTED]"> "[REDACTED]""#
    );
    assert_eq!(
        second.answer.as_ref().unwrap().headers,
        headers(&["Location: /done?from=[REDACTED]"])
    );
}

#[test]
fn a_short_value_is_taken_from_the_url_alone() {
    let short = "a".repeat(SHORTEST_FROM_URL - 1);
    let long = "a".repeat(SHORTEST_FROM_URL);
    for (value, body) in [(&short, short.as_str()), (&long, "[REDACTED]")] {
        let request = asked(&format!("{URL}?access_token={value}"));
        let recorded = cassette(vec![exchange(request, answered(200, value))]);
        let made = Scrub::default().scrubbed(&recorded).unwrap();
        assert_eq!(
            made.exchanges[0].request.url,
            format!("{URL}?access_token=[REDACTED]")
        );
        assert_eq!(body_of(&made.exchanges[0].answer), body);
    }
}

#[test]
fn what_is_taken_from_a_url_and_written_otherwise_is_refused() {
    let token = "f3a9c2e17b4d8a06";
    let request = asked(&format!("{URL}password/reset/{token}"));
    let written = hex(token.as_bytes());
    let recorded = cassette(vec![exchange(request, answered(200, &written))]);
    let refused = resetting().scrubbed(&recorded).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the cassette would hold a credential:\n- exchange 0, in the body of the response"
    );
}

/// The markers a request was recorded with stay, and what is around them is
/// read on its own.
#[test]
fn what_is_taken_from_a_url_is_taken_around_its_markers() {
    let request = asked(&format!("{URL}[REDACTED:KEY]/token/Zq3vR8kT2pW5nY7mB4x"));
    let response = answered(200, "Zq3vR8kT2pW5nY7mB4x [REDACTED:KEY]");
    let made = Scrub::default()
        .scrubbed(&cassette(vec![exchange(request, response)]))
        .unwrap();
    assert_eq!(
        made.exchanges[0].request.url,
        format!("{URL}[REDACTED:KEY]/token/[REDACTED]")
    );
    assert_eq!(
        body_of(&made.exchanges[0].answer),
        "[REDACTED] [REDACTED:KEY]"
    );
}
