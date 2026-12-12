//! The whole second an instant is in, and the whole seconds a duration
//! lasts.

use std::time::Duration;

use jiff::Timestamp;

/// The whole second `at` is in, counted from 1970 and rounded down, as a
/// time written in whole seconds counts it.
///
/// An instant before 1970 is held as a negative count of seconds and a
/// negative count of nanoseconds past it, so rounding toward zero, as
/// [`Timestamp::as_second`] does, puts half a second before 1970 in the
/// first second after it. Here it is in the last second before it.
#[must_use]
pub fn whole_second(at: Timestamp) -> i64 {
    at.as_second()
        .saturating_sub(i64::from(at.subsec_nanosecond() < 0))
}

/// The whole seconds `duration` lasts, as the signed count a time written
/// in whole seconds adds and takes away, and `i64::MAX` for a duration
/// longer than that counts: a time that far off is past every time a
/// timestamp holds, so a sum checked against those bounds refuses it.
#[must_use]
pub fn whole_seconds(duration: Duration) -> i64 {
    i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(second: i64, nanosecond: i32) -> Timestamp {
        Timestamp::new(second, nanosecond).unwrap()
    }

    #[test]
    fn an_instant_is_in_the_whole_second_before_it_on_either_side_of_1970() {
        for (instant, second) in [
            (at(0, 0), 0),
            (at(0, 500_000_000), 0),
            (at(1_800_000_000, 999_999_999), 1_800_000_000),
            (at(0, -500_000_000), -1),
            (at(-1, 0), -1),
            (at(-1, -1), -2),
            (Timestamp::MIN, Timestamp::MIN.as_second()),
            (Timestamp::MAX, Timestamp::MAX.as_second()),
        ] {
            assert_eq!(whole_second(instant), second, "{instant}");
        }
    }

    #[test]
    fn a_duration_is_its_whole_seconds_and_the_most_an_i64_counts_past_them() {
        for (duration, seconds) in [
            (Duration::ZERO, 0),
            (Duration::from_millis(1_999), 1),
            (Duration::from_secs(300), 300),
            (Duration::from_secs(i64::MAX.unsigned_abs()), i64::MAX),
            (Duration::from_secs(u64::MAX), i64::MAX),
        ] {
            assert_eq!(whole_seconds(duration), seconds, "{duration:?}");
        }
    }
}
