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
fn a_wait_in_milliseconds_is_read_exactly_where_it_is_whole() {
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
    // Too many to count exactly, and still a wait.
    assert_eq!(
        read(r#"{"retry_after_ms": 18446744073709551616}"#),
        Some(Duration::from_secs(18_446_744_073_709_552))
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
