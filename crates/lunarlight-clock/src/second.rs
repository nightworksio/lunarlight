//! The whole second an instant is in.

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
}
