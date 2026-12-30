use super::*;

#[test]
fn a_whole_number_of_milliseconds_is_an_instant() {
    let at = SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(1_800_000_000_123));
    assert_eq!(instant(1_800_000_000_123.0), at);
    assert_eq!(instant(0.0), Some(SystemTime::UNIX_EPOCH));
}

#[test]
fn a_number_that_is_no_whole_count_of_milliseconds_since_the_epoch_is_none() {
    for none in [-1.0, 1.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e30] {
        assert_eq!(instant(none), None, "{none}");
    }
}

#[test]
fn an_instant_is_its_milliseconds_and_read_back_as_itself() {
    let at = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_micros(1_800_000_000_123_456))
        .unwrap();
    assert!((millis(at) - 1_800_000_000_123.0).abs() < f64::EPSILON);
    let whole = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_millis(1_800_000_000_123))
        .unwrap();
    assert_eq!(instant(millis(at)), Some(whole));
}

#[test]
fn an_instant_before_the_epoch_is_the_epoch() {
    let before = SystemTime::UNIX_EPOCH
        .checked_sub(Duration::from_secs(1))
        .unwrap();
    assert!(millis(before).abs() < f64::EPSILON);
}

#[test]
fn a_span_is_its_whole_milliseconds() {
    assert!((span_millis(Duration::from_micros(30_000_999)) - 30_000.0).abs() < f64::EPSILON);
    assert!(span_millis(Duration::ZERO).abs() < f64::EPSILON);
    let year = Duration::from_hours(8_760);
    assert!((span_millis(year) - 31_536_000_000.0).abs() < f64::EPSILON);
}
