use super::*;

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

#[test]
fn a_lease_is_written_as_its_mark_its_end_and_its_holder() {
    let value = written("runner-1", at(1_700_000_000));
    assert_eq!(value, b"lunarlight-lease 1\n2023-11-14T22:13:20Z\nrunner-1");
    assert_eq!(
        read(&value),
        Some(("runner-1".to_owned(), at(1_700_000_000)))
    );
    let odd = written("a\nholder", at(0));
    assert_eq!(read(&odd), Some(("a\nholder".to_owned(), at(0))));
    assert_eq!(read(&written("", at(0))), Some((String::new(), at(0))));
}

#[test]
fn a_value_that_is_not_a_lease_is_read_as_none() {
    for value in [
        &b""[..],
        b"lunarlight-lease 1",
        b"lunarlight-lease 1\n",
        b"lunarlight-lease 1\n2023-11-14T22:13:20Z",
        b"lunarlight-lease 2\n2023-11-14T22:13:20Z\nrunner",
        b"lunarlight-lease 1 2023-11-14T22:13:20Z\nrunner",
        b"lunarlight-lease 1\nnot a time\nrunner",
        b"\xff\xfe",
    ] {
        assert_eq!(read(value), None, "{}", String::from_utf8_lossy(value));
    }
}

#[test]
fn no_lifetime_says_why() {
    assert_eq!(
        NoLifetime.to_string(),
        "a lease holds for more than no time, and for less than a lifetime a clock can count"
    );
    assert_eq!(NoLifetime.kind(), "no_lifetime");
}
