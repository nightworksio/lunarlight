use lunarlight_http::{Headers, TooLong};

use super::*;

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn refused(status: u16, body: &str) -> (Option<u16>, Option<String>, Option<u64>) {
    let error = refusal(status, body.as_bytes());
    assert_eq!(error.reason(), Reason::Refused);
    (
        error.status(),
        error.code().map(str::to_owned),
        error.number(),
    )
}

#[test]
fn a_refusal_is_named_exactly_by_a_short_lowercase_error_and_its_first_code() {
    let long = format!(r#"{{"error":"{}"}}"#, "a".repeat(65));
    let edge = format!(r#"{{"error":"{}"}}"#, "a".repeat(64));
    for (body, code, number) in [
        (
            r#"{"error":"invalid_client","error_description":"AADSTS7000215: secret p1","error_codes":[7000215,9]}"#,
            Some("invalid_client".to_owned()),
            Some(7_000_215),
        ),
        (
            r#"{"error":"invalid_client"}"#,
            Some("invalid_client".to_owned()),
            None,
        ),
        (r#"{"error_codes":[700016]}"#, None, Some(700_016)),
        (r#"{"error_codes":[]}"#, None, None),
        (r#"{"error_codes":"700016"}"#, None, None),
        (r#"{"error_codes":["700016"]}"#, None, None),
        (r#"{"error_codes":[-1]}"#, None, None),
        (r#"{"error":"Not A Code p1"}"#, None, None),
        (r#"{"error":"Ab"}"#, None, None),
        (r#"{"error":""}"#, None, None),
        (r#"{"error":7}"#, None, None),
        (long.as_str(), None, None),
        (edge.as_str(), Some("a".repeat(64)), None),
        ("not json p1", None, None),
        (r#"["invalid_client"]"#, None, None),
    ] {
        assert_eq!(refused(401, body), (Some(401), code, number), "{body}");
    }
}

#[test]
fn a_refusal_never_repeats_what_it_said() {
    let error = refusal(
        400,
        br#"{"error":"invalid_grant","error_description":"hunter2 is not the secret"}"#,
    );
    assert!(!error.to_string().contains("hunter2"), "{error}");
    assert!(!format!("{error:?}").contains("hunter2"), "{error:?}");
}

#[test]
fn a_busy_service_is_waited_for_and_any_other_failure_is_refused() {
    let mut busy = answer(429, "");
    busy.headers.add("Retry-After", "7".into());
    let error = body(&busy).unwrap_err();
    assert_eq!(
        (error.reason(), error.status(), error.retry_after()),
        (
            Reason::RateLimited,
            Some(429),
            Some(std::time::Duration::from_secs(7))
        )
    );
    assert_eq!(body(&answer(503, "")).unwrap_err().reason(), Reason::Busy);
    for status in [100, 199, 300, 302, 400, 401, 500, 502] {
        let error = body(&answer(status, r#"{"error":"invalid_grant"}"#)).unwrap_err();
        assert_eq!(
            (error.reason(), error.code()),
            (Reason::Refused, Some("invalid_grant")),
            "{status}"
        );
    }
    let dropped = Response {
        body: None,
        ..answer(400, "")
    };
    assert_eq!(
        body(&dropped).unwrap_err(),
        Error::refused(Some(400), None, None)
    );
}

#[test]
fn a_success_is_read_up_to_its_bound() {
    for status in [200, 201, 299] {
        assert_eq!(body(&answer(status, "{}")), Ok(&b"{}"[..]));
    }
    let edge = " ".repeat(MOST_ANSWER_BYTES);
    assert_eq!(
        body(&answer(200, &edge)).map(<[u8]>::len),
        Ok(MOST_ANSWER_BYTES)
    );
    let over = " ".repeat(MOST_ANSWER_BYTES + 1);
    assert_eq!(
        body(&answer(200, &over)),
        Err(Error::from(TooLong::new(MOST_ANSWER_BYTES)))
    );
    let dropped = Response {
        body: None,
        ..answer(200, "")
    };
    // One read within no limit of its own names this crate's.
    assert_eq!(
        body(&dropped),
        Err(Error::from(TooLong::new(MOST_ANSWER_BYTES)))
    );
    // A body dropped below this crate's own limit names the one that held.
    let cut = answer(200, "{}").within(1);
    let refused = body(&cut).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.most()),
        (Reason::TooLarge, Some(1))
    );
    assert_eq!(
        refused.to_string(),
        "the answer is longer than is read, which is 1 byte"
    );
    assert_eq!(Error::new(Reason::TooLarge).most(), None);
}

#[test]
fn an_answer_is_one_object_each_member_once() {
    assert!(object(br#"{"a":1,"b":[{"c":null}]}"#).is_ok());
    let deep = format!("{{\"a\":{}{}}}", "[".repeat(15), "]".repeat(15));
    assert!(object(deep.as_bytes()).is_ok());
    let deeper = format!("{{\"a\":{}{}}}", "[".repeat(16), "]".repeat(16));
    for body in [
        &br#"{"a":1,"a":2}"#[..],
        b"[]",
        b"\"text\"",
        b"",
        b"{",
        b"{\"a\":\"\xff\"}",
        deeper.as_bytes(),
    ] {
        assert_eq!(
            object(body).map(|_| ()),
            Err(Error::new(Reason::Malformed)),
            "{}",
            String::from_utf8_lossy(body)
        );
    }
}

#[test]
fn a_member_is_read_where_it_is_there_and_not_null() {
    let document = object(br#"{"a":"b","n":null,"x":1}"#).unwrap();
    let root = document.root();
    assert_eq!(text(&root, "a"), Ok(Some("b")));
    assert_eq!(text(&root, "n"), Ok(None));
    assert_eq!(text(&root, "z"), Ok(None));
    assert_eq!(text(&root, "x"), Err(Error::new(Reason::Malformed)));
    let list = object(br#"{"a":["b"]}"#).unwrap();
    let item = member(&list.root(), "a").unwrap();
    assert!(member(&item, "b").is_none());
}
