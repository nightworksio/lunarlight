use super::*;

const SIGNED_IN: i64 = 1_800_000_000;

/// The second `seconds` after [`SIGNED_IN`].
fn after(seconds: i64) -> i64 {
    SIGNED_IN.checked_add(seconds).unwrap()
}

/// Where a session signed in at [`SIGNED_IN`], last used `seen` seconds
/// after, stands `now` seconds after.
fn standing(limits: &Limits, seen: i64, now: i64) -> Standing {
    limits.standing(SIGNED_IN, after(seen), after(now))
}

#[test]
fn the_limits_are_two_hours_unused_and_a_day_at_most_unless_the_caller_says() {
    let limits = Limits::default();
    assert_eq!(limits, Limits::new());
    assert_eq!(
        (limits.most_idle(), limits.most_absolute()),
        (IDLE, ABSOLUTE)
    );
    let set = limits
        .idle(Duration::from_hours(168))
        .absolute(Duration::from_hours(720));
    assert_eq!(set.most_idle(), Duration::from_hours(168));
    assert_eq!(set.most_absolute(), Duration::from_hours(720));
}

#[test]
fn a_session_is_written_as_used_about_once_a_minute() {
    let limits = Limits::new();
    assert_eq!(standing(&limits, 0, 0), Standing::Live);
    assert_eq!(standing(&limits, 0, 59), Standing::Live);
    assert_eq!(standing(&limits, 0, 60), Standing::Touch);
    assert_eq!(standing(&limits, 3_000, 3_059), Standing::Live);
    // A session kept idle for less than two minutes is written at half of it.
    let short = limits.idle(Duration::from_secs(90));
    assert_eq!(standing(&short, 0, 44), Standing::Live);
    assert_eq!(standing(&short, 0, 45), Standing::Touch);
    assert!(Standing::Live.holds() && Standing::Touch.holds());
}

#[test]
fn a_session_left_unused_is_idle_and_one_too_old_has_expired_first() {
    let limits = Limits::new();
    assert_eq!(standing(&limits, 0, 7_199), Standing::Touch);
    assert_eq!(standing(&limits, 0, 7_200), Standing::Idle);
    assert_eq!(standing(&limits, 86_390, 86_399), Standing::Live);
    assert_eq!(standing(&limits, 86_399, 86_400), Standing::Expired);
    assert_eq!(standing(&limits, 0, 86_400), Standing::Expired);
    assert!(!Standing::Idle.holds() && !Standing::Expired.holds());
    // A time before the sign-in is no later than it.
    assert_eq!(limits.standing(SIGNED_IN, SIGNED_IN, 0), Standing::Live);
    // A lifetime past the last second a time holds is reached there.
    assert_eq!(
        limits.standing(i64::MAX, i64::MAX, i64::MAX),
        Standing::Expired
    );
}

#[test]
fn a_session_is_left_what_remains_of_its_absolute_lifetime() {
    let limits = Limits::new();
    assert_eq!(limits.left(SIGNED_IN, SIGNED_IN), ABSOLUTE);
    assert_eq!(
        limits.left(SIGNED_IN, after(86_000)),
        Duration::from_secs(400)
    );
    assert_eq!(limits.left(SIGNED_IN, after(90_000)), Duration::ZERO);
}

#[test]
fn each_standing_has_its_name() {
    let names = [
        Standing::Live,
        Standing::Touch,
        Standing::Idle,
        Standing::Expired,
    ]
    .map(Standing::name);
    assert_eq!(names, ["live", "touch", "idle", "expired"]);
}
