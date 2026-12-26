use super::*;
use crate::structured::MOST_INTEGER;

/// A window of `millis` milliseconds.
const fn window(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[test]
fn a_window_is_written_in_whole_seconds_rounded_up() {
    let policy = |millis| policies(&[Policy::new("a", 5).window(window(millis))]).unwrap();
    assert_eq!(policy(1_000), r#""a";q=5;w=1"#);
    assert_eq!(policy(1_001), r#""a";q=5;w=2"#);
    assert_eq!(policy(0), r#""a";q=5;w=1"#);
    let left = |millis| standings(&[Standing::new("a", 0).window(window(millis))]).unwrap();
    assert_eq!(left(1_000), r#""a";a=0;w=1"#);
    assert_eq!(left(1_001), r#""a";a=0;w=2"#);
    assert_eq!(left(0), r#""a";a=0;w=0"#);
}

#[test]
fn each_limit_is_named_once_whatever_its_case() {
    let field = policies(&[
        Policy::new("Daily", 1_000),
        Policy::new("burst", 10),
        Policy::new("daily", 5),
    ]);
    assert_eq!(field.as_deref(), Some(r#""Daily";q=1000, "burst";q=10"#));
    let field = standings(&[Standing::new("a", 1), Standing::new("A", 2)]);
    assert_eq!(field.as_deref(), Some(r#""a";a=1"#));
}

#[test]
fn a_name_is_quoted_and_what_no_field_holds_is_not_written() {
    let quoted = policies(&[Policy::new(r#"a";q=9\"#, 1)]);
    assert_eq!(quoted.as_deref(), Some(r#""a\";q=9\\";q=1"#));
    assert_eq!(policies(&[]), None);
    assert_eq!(standings(&[]), None);
    assert_eq!(policies(&[Policy::new("caf\u{e9}", 1)]), None);
    assert_eq!(policies(&[Policy::new("a\r\nb", 1)]), None);
    let most = u64::try_from(MOST_INTEGER).unwrap();
    let count = |left| standings(&[Standing::new("a", left)]);
    assert_eq!(count(most).as_deref(), Some(r#""a";a=999999999999999"#));
    assert_eq!(count(most.saturating_add(1)), None);
    assert_eq!(count(u64::MAX), None);
    let long = Standing::new("a", 1).window(Duration::MAX);
    assert_eq!(standings(&[long]), None);
}

#[test]
fn a_standing_says_its_limit_and_what_is_left() {
    let standing = Standing::new("a", 7);
    assert_eq!((standing.name(), standing.left()), ("a", 7));
}
