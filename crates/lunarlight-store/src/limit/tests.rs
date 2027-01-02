use super::*;

#[test]
fn a_wait_that_never_ends_is_longer_than_any_and_none_is_longer_than_it() {
    let second = Some(Duration::from_secs(1));
    let minute = Some(Duration::from_secs(60));
    assert!(longer(minute, second));
    assert!(!longer(second, minute));
    assert!(!longer(second, second), "a tie is not longer");
    assert!(longer(None, minute));
    assert!(!longer(None, None));
    assert!(!longer(minute, None));
}

#[test]
fn a_bucket_is_kept_as_its_json_and_bytes_that_are_none_are_refused_unquoted() {
    let bucket: Bucket = serde_json::from_str(r#"{"full_at_ms":42}"#).unwrap();
    assert_eq!(bucket.to_bytes().unwrap(), br#"{"full_at_ms":42}"#);
    assert_eq!(Bucket::from_bytes(br#"{"full_at_ms":42}"#), Ok(bucket));
    for unread in [
        &b"hunter2"[..],
        br#"{"full_at_ms":"hunter2"}"#,
        b"",
        // Of two values under one name another reader may keep the first.
        br#"{"full_at_ms":42,"full_at_ms":43}"#,
        br#"{"full_at_ms":42,"\u0066ull_at_ms":43}"#,
        b"{\"full_at_ms\":42,\"x\":\"\xff\"}",
    ] {
        let refused = Bucket::from_bytes(unread).unwrap_err();
        assert_eq!(refused.reason(), UNKEPT);
    }
}

#[test]
fn no_limits_let_a_request_go_and_name_none() {
    let none = Verdict::NONE;
    assert!(none.admitted());
    assert_eq!(none.limit(), None);
    assert_eq!(none.remaining(), u32::MAX);
    assert_eq!(none.wait(), Some(Duration::ZERO));
    assert_eq!(none.full_in(), Duration::ZERO);
    assert!(!none.first());
}

#[test]
fn a_limit_names_itself_and_its_mode() {
    let rate = Rate::every(Duration::from_secs(1)).burst(3);
    let limit = Limit::new("per-key", rate);
    assert_eq!(
        (limit.name(), limit.mode()),
        ("per-key", Mode::Bucket(rate))
    );
    let window = Window::of(Duration::from_secs(60)).holds(5);
    assert_eq!(Limit::new("per-key", window).mode(), Mode::Window(window));
}
