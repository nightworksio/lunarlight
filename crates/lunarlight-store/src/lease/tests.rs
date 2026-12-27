use super::*;

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

fn kept(holder: &str, second: i64, lapses: u32) -> Kept {
    Kept {
        holder: holder.to_owned(),
        until: at(second),
        lapses,
    }
}

#[test]
fn a_lease_is_written_as_its_mark_its_end_its_lapses_and_its_holder() {
    let value = written(&kept("runner-1", 1_700_000_000, 2));
    assert_eq!(
        value,
        b"lunarlight-lease 1\n2023-11-14T22:13:20Z\n2\nrunner-1"
    );
    assert_eq!(read(&value), Some(kept("runner-1", 1_700_000_000, 2)));
    let odd = kept("a\nholder", 0, u32::MAX);
    assert_eq!(read(&written(&odd)), Some(odd));
    assert_eq!(read(&written(&kept("", 0, 0))), Some(kept("", 0, 0)));
}

#[test]
fn a_value_that_is_not_a_lease_is_read_as_none() {
    for value in [
        &b""[..],
        b"lunarlight-lease 1",
        b"lunarlight-lease 1\n",
        b"lunarlight-lease 1\n2023-11-14T22:13:20Z",
        b"lunarlight-lease 1\n2023-11-14T22:13:20Z\n0",
        b"lunarlight-lease 1\n2023-11-14T22:13:20Z\nrunner",
        b"lunarlight-lease 2\n2023-11-14T22:13:20Z\n0\nrunner",
        b"lunarlight-lease 1 2023-11-14T22:13:20Z\n0\nrunner",
        b"lunarlight-lease 1\nnot a time\n0\nrunner",
        b"lunarlight-lease 1\n2023-11-14T22:13:20Z\n-1\nrunner",
        b"lunarlight-lease 1\n2023-11-14T22:13:20Z\n4294967296\nrunner",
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
    let said = lunarlight_said::Says::said(&NoLifetime);
    assert_eq!(said.id(), "store.lifetime");
}

#[test]
fn a_lapsed_lease_shows_all_but_its_work() {
    let lapsed = Lapsed {
        work: "invoice-41".to_owned(),
        holder: "runner-1".to_owned(),
        until: at(0),
        lapses: 3,
    };
    let shown = format!("{lapsed:?}");
    assert_eq!(
        shown,
        format!(
            "Lapsed {{ work: {REDACTED}, holder: \"runner-1\", until: 1970-01-01T00:00:00Z, lapses: 3 }}"
        )
    );
}
