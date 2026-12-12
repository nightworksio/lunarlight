use lunarlight_http::Headers;

use super::*;

fn refused(body: &str) -> Response {
    Response::new(429, Headers::new(), body)
}

#[test]
fn a_wait_in_seconds_is_read_whole_or_with_a_fraction() {
    let hint = Hint::seconds(["retry_after"]);
    let read = |body| hint.read(&refused(body));
    assert_eq!(read(r#"{"retry_after": 3}"#), Some(Duration::from_secs(3)));
    assert_eq!(
        read(r#"{"message": "slow down", "retry_after": 1.5, "global": false}"#),
        Some(Duration::from_millis(1_500))
    );
    assert_eq!(read(r#"{"retry_after": 0}"#), Some(Duration::ZERO));
    assert_eq!(
        read(r#"{"retry_after": 2e1}"#),
        Some(Duration::from_secs(20))
    );
}

#[test]
fn a_wait_is_never_shorter_than_its_body_asks() {
    let read = |hint: Hint, body| hint.read(&refused(body));
    // A part of a nanosecond is a whole one, in either unit.
    assert_eq!(
        read(Hint::seconds(["retry_after"]), r#"{"retry_after": 1e-10}"#),
        Some(Duration::from_nanos(1))
    );
    assert_eq!(
        read(
            Hint::millis(["retry_after_ms"]),
            r#"{"retry_after_ms": 1.0000001}"#
        ),
        Some(Duration::from_nanos(1_000_001))
    );
    // A tenth of a second is that, and not the double nearest it.
    assert_eq!(
        read(Hint::seconds(["retry_after"]), r#"{"retry_after": 0.1}"#),
        Some(Duration::from_millis(100))
    );
}

#[test]
fn a_wait_in_milliseconds_is_read_exactly() {
    let hint = Hint::millis(["retry_after_ms"]);
    let read = |body| hint.read(&refused(body));
    assert_eq!(
        read(r#"{"errcode": "M_LIMIT_EXCEEDED", "retry_after_ms": 2500}"#),
        Some(Duration::from_millis(2_500))
    );
    assert_eq!(
        read(r#"{"retry_after_ms": 1234}"#),
        Some(Duration::from_millis(1_234))
    );
    assert_eq!(
        read(r#"{"retry_after_ms": 2.5}"#),
        Some(Duration::from_micros(2_500))
    );
    assert_eq!(
        read(r#"{"retry_after_ms": 18446744073709551615}"#),
        Some(Duration::from_millis(u64::MAX))
    );
    // More than a `u64` counts, and still a wait, to the millisecond.
    assert_eq!(
        read(r#"{"retry_after_ms": 18446744073709551616}"#),
        Some(Duration::new(18_446_744_073_709_551, 616_000_000))
    );
    // A fraction and an exponent, as they are written.
    assert_eq!(
        read(r#"{"retry_after_ms": 2500.5}"#),
        Some(Duration::from_micros(2_500_500))
    );
    assert_eq!(
        read(r#"{"retry_after_ms": 1e3}"#),
        Some(Duration::from_secs(1))
    );
}

#[test]
fn a_wait_is_found_at_its_path_of_keys() {
    let hint = Hint::seconds(["parameters", "retry_after"]);
    assert_eq!(
        hint.read(&refused(
            r#"{"ok": false, "parameters": {"retry_after": 7}}"#
        )),
        Some(Duration::from_secs(7))
    );
    assert_eq!(hint.read(&refused(r#"{"retry_after": 7}"#)), None);
    let owned = Hint::seconds(vec!["parameters".to_owned(), "retry_after".to_owned()]);
    assert_eq!(owned, hint);
}

#[test]
fn what_is_not_a_wait_reads_as_none() {
    let hint = Hint::seconds(["retry_after"]);
    for body in [
        "",
        "not json",
        "[1]",
        "{}",
        r#"{"retry_after": "3"}"#,
        r#"{"retry_after": null}"#,
        r#"{"retry_after": -1}"#,
        r#"{"retry_after": 1e400}"#,
        r#"{"retry_after": 1e300}"#,
        r#"{"other": 3}"#,
    ] {
        assert_eq!(hint.read(&refused(body)), None, "{body}");
    }
    assert_eq!(
        Hint::millis(["retry_after_ms"]).read(&refused(r#"{"retry_after_ms": -5}"#)),
        None
    );
    let not_text = Response::new(429, Headers::new(), vec![b'{', 0xff, b'}']);
    assert_eq!(hint.read(&not_text), None);
    let unread = refused(r#"{"retry_after": 3}"#).within(1);
    assert_eq!(unread.body, None);
    assert_eq!(hint.read(&unread), None);
}

#[test]
fn a_body_larger_than_is_read_names_no_wait() {
    let padding = "a".repeat(1 << 20);
    let body = format!(r#"{{"retry_after": 3, "padding": "{padding}"}}"#);
    assert_eq!(Hint::seconds(["retry_after"]).read(&refused(&body)), None);
}

fn answered(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

#[test]
fn a_refusal_for_the_rate_limit_is_read_through_a_list_of_errors() {
    let hint = Hint::rate_limited(["errors", "type"], "RATE_LIMITED");
    let limits = |body| hint.limits(&answered(200, body));
    assert!(limits(
        r#"{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}"#
    ));
    assert!(limits(
        r#"{"data": null, "errors": [{"type": "NOT_FOUND"}, {"type": "RATE_LIMITED"}]}"#
    ));
    assert!(limits(r#"{"errors": {"type": "RATE_LIMITED"}}"#));
    assert!(limits(r#"{"errors": [[{"type": "RATE_LIMITED"}]]}"#));
    assert!(limits(r#"{"errors": [{"type": "RATE_LIMITED"}]}"#));
    assert!(!limits(r#"{"errors": [{"type": "NOT_FOUND"}]}"#));
    assert!(!limits(r#"{"errors": [{"type": "rate_limited"}]}"#));
    assert!(!limits(r#"{"errors": [{"kind": "RATE_LIMITED"}]}"#));
    assert!(limits(r#"{"errors": [{"type": ["RATE_LIMITED"]}]}"#));
    assert!(!limits(
        r#"{"errors": [{"type": {"name": "RATE_LIMITED"}}]}"#
    ));
    assert!(!limits(r#"{"errors": "RATE_LIMITED"}"#));
    assert!(!limits(
        r#"{"data": {"viewer": {"login": "RATE_LIMITED"}}}"#
    ));
    assert!(!limits("RATE_LIMITED"));
    assert!(!limits(""));
    assert!(!hint.limits(&Response {
        status: 200,
        headers: Headers::new(),
        body: None
    }));
    assert!(!hint.limits(&Response::new(200, Headers::new(), vec![0xff, 0xfe])));
}

#[test]
fn a_hint_reads_a_wait_or_a_refusal_and_never_both() {
    let limited = Hint::rate_limited(["retry_after"], "3");
    let waiting = Hint::seconds(["retry_after"]);
    assert_eq!(limited.read(&answered(429, r#"{"retry_after": 3}"#)), None);
    assert!(limited.limits(&answered(429, r#"{"retry_after": "3"}"#)));
    assert!(!waiting.limits(&answered(429, r#"{"retry_after": "3"}"#)));
    assert_eq!(
        waiting.read(&answered(429, r#"{"retry_after": 3}"#)),
        Some(Duration::from_secs(3))
    );
}

#[test]
fn a_refusal_at_no_path_is_the_whole_body() {
    let hint = Hint::rate_limited(Vec::<String>::new(), "slow down");
    assert!(hint.limits(&answered(200, r#""slow down""#)));
    assert!(hint.limits(&answered(200, r#"["fine", "slow down"]"#)));
    assert!(!hint.limits(&answered(200, r#"{"slow down": true}"#)));
}
