use super::*;
use crate::redact::{Learned, Told};
use crate::secret::{Secret, expiry};

#[test]
fn a_duration_and_an_instant_are_read_as_the_host_gives_them() {
    assert_eq!(seconds(60.0).unwrap(), Duration::from_mins(1));
    assert_eq!(seconds(0.001).unwrap(), Duration::from_millis(1));
    assert_eq!(seconds(0.0).unwrap(), Duration::ZERO);
    for wrong in [f64::NAN, f64::INFINITY, 1e300, -0.001, -60.0] {
        let refused = seconds(wrong).unwrap_err();
        assert_eq!(refused.kind, "request", "{wrong}");
        assert_eq!(
            refused.message,
            "the seconds are no duration: not a number, below none, or past what one holds"
        );
    }
    let at = |millis: i64| Timestamp::from_millisecond(millis).unwrap();
    assert_eq!(instant(61_001.0), Some(at(61_001)));
    assert_eq!(instant(-1.0), Some(at(-1)));
    assert_eq!((expiry(61_001.0), expiry(-1.0)), (at(61_001), at(-1)));
    // Past the last instant there is, as a duration and as a time.
    for millis in [1e300, 1e15, f64::INFINITY] {
        assert_eq!((instant(millis), instant(-millis)), (None, None));
        assert_eq!(expiry(millis), Timestamp::MAX);
        assert_eq!(expiry(-millis), Timestamp::MIN);
    }
    assert_eq!(instant(f64::NAN), None);
    assert_eq!(expiry(f64::NAN), Timestamp::MAX);
}

#[test]
fn a_time_no_clock_tells_is_refused_and_lets_no_value_go() {
    let told = Told::new();
    let learned = Learned::new("{}", 4, &[]).unwrap().told(&told).unwrap();
    told.set(0.0).unwrap();
    learned
        .keep_until(&Secret::new(b"hunter2", None), 60_000.0)
        .unwrap();
    let said = |learned: &Learned| learned.redactor().unwrap().text("hunter2 swordfish");
    // The first second past each end, and a double's bits read as a count.
    for millis in [253_402_207_201_000.0, -377_705_023_202_000.0, 4.8e18] {
        told.set(0.0).unwrap();
        assert_eq!(told.set(millis).unwrap_err().kind, "request", "{millis}");
        assert!(told.now().is_nan());
        assert!(said(&learned).contains("[REDACTED] swordfish"), "{millis}");
        let read = Learned::new("{}", 4, &[])
            .unwrap()
            .timed(move || millis)
            .unwrap();
        read.keep_until(&Secret::new(b"hunter2", None), 0.0)
            .unwrap();
        assert!(said(&read).contains("[REDACTED] swordfish"), "{millis}");
    }
    // One sent while no time is told is held for as long as the process runs.
    let sent = r#"[{ "secret": 0 }]"#;
    learned
        .sent(sent, &[&Secret::new(b"swordfish", None)])
        .unwrap();
    told.set(1e14).unwrap();
    assert!(said(&learned).contains("hunter2 [REDACTED]"));
}
