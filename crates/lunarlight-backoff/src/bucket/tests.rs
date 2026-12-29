use std::time::Duration;

use jiff::{SignedDuration, Timestamp};

use super::*;

const SECOND: Duration = Duration::from_secs(1);

/// The instant `ms` milliseconds after 1970.
fn at(ms: i64) -> Timestamp {
    Timestamp::from_millisecond(ms).unwrap()
}

fn kept(bucket: Bucket) -> String {
    serde_json::to_string(&bucket).unwrap()
}

#[test]
fn a_rate_is_one_request_each_interval_until_it_is_given_a_burst() {
    let rate = Rate::every(SECOND);
    assert_eq!(
        rate,
        Rate {
            every: SECOND,
            burst: 1
        }
    );
    assert_eq!(
        rate.burst(4),
        Rate {
            every: SECOND,
            burst: 4
        }
    );
    assert_eq!(Rate::UNPACED, Rate::every(Duration::ZERO));
}

#[test]
fn a_full_bucket_lets_a_request_go_ahead_by_the_requests_it_holds_beyond_one() {
    assert_eq!(Rate::every(SECOND).ahead(), Duration::ZERO);
    assert_eq!(Rate::every(SECOND).burst(0).ahead(), Duration::ZERO);
    assert_eq!(Rate::every(SECOND).burst(4).ahead(), SECOND * 3);
    assert_eq!(Rate::UNPACED.burst(4).ahead(), Duration::ZERO);
    assert_eq!(Rate::every(Duration::MAX).burst(3).ahead(), Duration::MAX);
}

#[test]
fn an_interval_is_counted_in_whole_milliseconds_rounded_up() {
    assert_eq!(Rate::every(Duration::ZERO).every_ms(), 0);
    assert_eq!(Rate::every(Duration::from_nanos(1)).every_ms(), 1);
    assert_eq!(Rate::every(Duration::from_micros(1_000)).every_ms(), 1);
    assert_eq!(Rate::every(Duration::from_micros(1_001)).every_ms(), 2);
    assert_eq!(Rate::every(SECOND).every_ms(), 1_000);
    assert_eq!(Rate::every(Duration::MAX).every_ms(), u64::MAX);
    assert_eq!(Rate::every(SECOND).held(), 1);
    assert_eq!(Rate::every(SECOND).burst(0).held(), 1);
    assert_eq!(Rate::every(SECOND).burst(7).held(), 7);
}

#[test]
fn a_bucket_lets_its_burst_through_at_once_and_then_one_each_interval() {
    let rate = Rate::every(SECOND).burst(3);
    let mut bucket = Bucket::FULL;
    let now = at(1_000_000);
    for remaining in [2, 1, 0] {
        let taken = bucket.take(rate, now, 1);
        assert!(taken.admitted());
        assert_eq!(taken.remaining(), remaining);
        assert_eq!(taken.wait(), Some(Duration::ZERO));
    }
    assert_eq!(bucket.full_at(), at(1_003_000));
    assert_eq!(kept(bucket), r#"{"full_at_ms":1003000}"#);
    let refused = bucket.take(rate, now, 1);
    assert!(!refused.admitted());
    assert_eq!(refused.remaining(), 0);
    assert_eq!(refused.wait(), Some(SECOND));
    assert_eq!(refused.full_in(), SECOND * 3);
    assert_eq!(bucket.full_at(), at(1_003_000), "a refusal takes nothing");
    // A millisecond short of the interval is still too soon.
    assert!(!bucket.take(rate, at(1_000_999), 1).admitted());
    let next = bucket.take(rate, at(1_001_000), 1);
    assert!(next.admitted());
    assert_eq!(next.full_in(), SECOND * 3);
    assert_eq!(bucket.full_at(), at(1_004_000));
}

#[test]
fn a_bucket_fills_while_nobody_asks_and_never_past_full() {
    let rate = Rate::every(SECOND).burst(2);
    let mut bucket = Bucket::FULL;
    let start = at(1_000_000);
    assert!(bucket.take(rate, start, 2).admitted());
    // An hour later it holds two again, and no more.
    let later = start + SignedDuration::from_hours(1);
    let taken = bucket.take(rate, later, 1);
    assert!(taken.admitted());
    assert_eq!(taken.remaining(), 1);
    assert_eq!(taken.full_in(), SECOND);
    assert!(bucket.take(rate, later, 1).admitted());
    assert!(!bucket.take(rate, later, 1).admitted());
}

#[test]
fn a_cost_takes_as_many_requests_and_one_past_the_burst_never_goes() {
    let rate = Rate::every(SECOND).burst(5);
    let mut bucket = Bucket::FULL;
    let now = at(5_000);
    let taken = bucket.take(rate, now, 3);
    assert!(taken.admitted());
    assert_eq!(taken.remaining(), 2);
    assert_eq!(taken.full_in(), SECOND * 3);
    let refused = bucket.take(rate, now, 3);
    assert!(!refused.admitted());
    assert_eq!(refused.remaining(), 2);
    assert_eq!(refused.wait(), Some(SECOND));
    let never = bucket.take(rate, now, 6);
    assert!(!never.admitted());
    assert_eq!(never.wait(), None);
    assert_eq!(never.remaining(), 2);
    // Even a full bucket never holds more than its burst.
    assert_eq!(Bucket::FULL.peek(rate, now, 6).wait(), None);
    assert!(Bucket::FULL.peek(rate, now, 5).admitted());
    // A cost of none goes while the bucket is not ahead of itself.
    let free = bucket.take(rate, now, 0);
    assert!(free.admitted());
    assert_eq!(free.remaining(), 2);
}

#[test]
fn a_burst_of_none_holds_one() {
    let rate = Rate::every(SECOND).burst(0);
    let mut bucket = Bucket::FULL;
    let taken = bucket.take(rate, at(0), 1);
    assert!(taken.admitted());
    assert_eq!(taken.remaining(), 0);
    assert_eq!(bucket.take(rate, at(0), 1).wait(), Some(SECOND));
}

#[test]
fn a_rate_that_paces_nothing_lets_everything_through_and_keeps_nothing() {
    let rate = Rate::UNPACED.burst(4);
    let mut bucket = Bucket::FULL;
    for _ in 0..100 {
        let taken = bucket.take(rate, at(10), 1_000);
        assert!(taken.admitted());
        assert_eq!(taken.remaining(), 4);
        assert_eq!(taken.wait(), Some(Duration::ZERO));
        assert_eq!(taken.full_in(), Duration::ZERO);
    }
    assert_eq!(bucket, Bucket::FULL);
}

#[test]
fn peeking_tells_what_a_take_would_and_takes_nothing() {
    let rate = Rate::every(SECOND).burst(2);
    let bucket = Bucket::FULL;
    let mut taken = bucket;
    assert_eq!(bucket.peek(rate, at(0), 1), taken.take(rate, at(0), 1));
    assert_eq!(bucket, Bucket::FULL);
    assert_ne!(taken, Bucket::FULL);
}

#[test]
fn a_request_given_back_is_in_the_bucket_again_and_no_more() {
    let rate = Rate::every(SECOND).burst(2);
    let mut bucket = Bucket::FULL;
    let now = at(10_000);
    assert!(bucket.take(rate, now, 2).admitted());
    bucket.give_back(rate, 1);
    assert_eq!(bucket.full_at(), at(11_000));
    assert_eq!(bucket.peek(rate, now, 1).remaining(), 0);
    assert!(bucket.take(rate, now, 1).admitted());
    assert!(!bucket.peek(rate, now, 1).admitted());
    bucket.give_back(rate, 100);
    assert_eq!(bucket, Bucket::FULL);
    assert_eq!(bucket.peek(rate, now, 2).remaining(), 0);
    assert!(bucket.peek(rate, now, 2).admitted());
}

#[test]
fn a_clock_behind_the_one_that_took_finds_the_bucket_emptier_and_waits_the_difference() {
    let rate = Rate::every(SECOND).burst(2);
    let mut bucket = Bucket::FULL;
    assert!(bucket.take(rate, at(100_000), 2).admitted());
    // A process whose clock is ten seconds behind.
    let behind = bucket.peek(rate, at(90_000), 1);
    assert!(!behind.admitted());
    assert_eq!(behind.remaining(), 0);
    assert_eq!(behind.wait(), Some(SECOND * 11));
    assert_eq!(behind.full_in(), SECOND * 12);
}

#[test]
fn an_instant_before_1970_is_1970_and_none_passes_the_latest() {
    let rate = Rate::every(SECOND);
    let mut bucket = Bucket::FULL;
    assert!(bucket.take(rate, at(-5_000), 1).admitted());
    assert_eq!(bucket.full_at(), at(1_000));
    let rate = Rate::every(Duration::MAX).burst(u32::MAX);
    let mut bucket = Bucket::FULL;
    let taken = bucket.take(rate, Timestamp::MAX, 1);
    assert!(taken.admitted());
    assert_eq!(kept(bucket), r#"{"full_at_ms":9007199254740991}"#);
    assert_eq!(bucket.full_at().to_string(), "9999-12-30T22:00:00.999Z");
    assert_eq!(bucket.full_at_ms(), MOST_INSTANT_MS);
}

#[test]
fn a_bucket_is_kept_as_the_instant_it_is_full_and_read_back_from_an_object_alone() {
    let bucket: Bucket = serde_json::from_str(r#"{"full_at_ms":42}"#).unwrap();
    assert_eq!(bucket.full_at(), at(42));
    assert_eq!(bucket.full_at_ms(), 42);
    assert_eq!(Bucket::FULL.full_at_ms(), 0);
    assert_eq!(kept(Bucket::FULL), r#"{"full_at_ms":0}"#);
    let latest = format!(r#"{{"full_at_ms":{MOST_INSTANT_MS}}}"#);
    assert!(serde_json::from_str::<Bucket>(&latest).is_ok());
    for unreadable in [
        r#"{"full_at_ms":9007199254740992}"#,
        r#"{"full_at_ms":-1}"#,
        r#"{"full_at_ms":1.5}"#,
        r#"{"full_at_ms":null}"#,
        "{}",
        r#"{"full_at_ms":1,"more":2}"#,
        "[1]",
        "1",
    ] {
        assert!(
            serde_json::from_str::<Bucket>(unreadable).is_err(),
            "{unreadable}"
        );
    }
    let later = serde_json::from_str::<Bucket>(r#"{"full_at_ms":9007199254740992}"#);
    assert_eq!(
        later.unwrap_err().to_string(),
        "9007199254740992 milliseconds since 1970 is later than a bucket holds, 9007199254740991"
    );
    let listed = serde_json::from_str::<Bucket>("[1]")
        .unwrap_err()
        .to_string();
    assert!(
        listed.starts_with("invalid type: sequence, expected a bucket as it is kept, an object"),
        "{listed}"
    );
}

#[test]
fn many_takers_of_one_bucket_let_through_its_burst_and_its_pace_alone() {
    let rate = Rate::every(Duration::from_millis(100)).burst(10);
    let mut bucket = Bucket::FULL;
    let start = 1_000_000;
    let mut admitted = 0;
    // A request each ten milliseconds for ten seconds: the ten of the
    // burst, and one each hundred milliseconds after the first.
    for step in 0..1_000 {
        if bucket.take(rate, at(start + step * 10), 1).admitted() {
            admitted += 1;
        }
    }
    assert_eq!(admitted, 10 + 99);
}

#[test]
fn a_turn_is_never_refused_and_waits_until_the_bucket_holds_it() {
    let rate = Rate::every(SECOND).burst(2);
    let mut bucket = Bucket::FULL;
    let now = at(1_800_000_000_000);
    let waits: Vec<Duration> = (0..4).map(|_| bucket.turn(rate, now)).collect();
    assert_eq!(waits, [0, 0, 1000, 2000].map(Duration::from_millis));
    assert_eq!(bucket.full_at_ms(), 1_800_000_004_000);
    // A quiet spell fills it again, and no more than full.
    let later = at(1_800_000_010_000);
    assert_eq!(bucket.turn(rate, later), Duration::ZERO);
    assert_eq!(bucket.full_at_ms(), 1_800_000_011_000);
}

#[test]
fn a_turn_waits_what_a_take_of_one_would_wait_and_always_moves_the_bucket() {
    let rate = Rate::every(Duration::from_millis(300)).burst(3);
    let mut turned = Bucket::FULL;
    for (step, ms) in [0_u64, 0, 0, 0, 100, 1000, 1000, 5000, 5000]
        .into_iter()
        .enumerate()
    {
        let instant = 1_800_000_000_000 + ms;
        let now = at(i64::try_from(instant).unwrap());
        let peeked = turned.peek(rate, now, 1);
        let start = turned.full_at_ms().max(instant);
        let wait = turned.turn(rate, now);
        assert_eq!(Some(wait), peeked.wait(), "step {step}");
        assert_eq!(turned.full_at_ms(), start + 300, "step {step}");
    }
}

#[test]
fn a_turn_of_a_rate_that_paces_nothing_is_at_once_and_changes_nothing() {
    let mut bucket = Bucket { full_at: 7 };
    assert_eq!(bucket.turn(Rate::UNPACED, at(0)), Duration::ZERO);
    assert_eq!(bucket, Bucket { full_at: 7 });
}

#[test]
fn a_turn_given_back_is_the_next_request_s() {
    let rate = Rate::every(SECOND);
    let mut bucket = Bucket::FULL;
    let now = at(1_800_000_000_000);
    assert_eq!(bucket.turn(rate, now), Duration::ZERO);
    let before = bucket;
    assert_eq!(bucket.turn(rate, now), SECOND);
    bucket.give_back(rate, 1);
    assert_eq!(bucket, before);
    assert_eq!(bucket.turn(rate, now), SECOND);
}

#[test]
fn a_turn_past_the_latest_instant_is_held_to_it() {
    let rate = Rate::every(SECOND).burst(2);
    let mut bucket = Bucket {
        full_at: MOST_INSTANT_MS,
    };
    let now = at(0);
    let wait = bucket.turn(rate, now);
    assert_eq!(bucket.full_at_ms(), MOST_INSTANT_MS);
    assert_eq!(wait, Duration::from_millis(MOST_INSTANT_MS - 2000));
}
