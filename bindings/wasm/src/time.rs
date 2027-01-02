//! A time and a length as JavaScript gives one: a number of milliseconds since
//! the Unix epoch, as `Date.getTime()` answers it, or of seconds. The bridge
//! takes each as a whole count, so each is cut here, and one that is no
//! number is refused.
//!
//! What something is kept until is cut up, so that it is never let go of a
//! part of a millisecond early, and a time past either end there is to that
//! end: JavaScript's dates reach further than an [`Instant`] does. What a
//! clock tells is cut down, and a clock that tells a time past either end
//! tells none.

use std::time::Duration;

use lunarlight_bridge::{Failure, Instant};

/// The whole number `number` is, or the one nearest it that is held where it
/// is past them all, or none where it is no number.
fn whole(number: f64) -> Option<i64> {
    if number.is_nan() {
        return None;
    }
    let held = Duration::try_from_secs_f64(number.abs()).map_or(u64::MAX, |held| held.as_secs());
    let held = i64::try_from(held).unwrap_or(i64::MAX);
    Some(if number.is_sign_negative() {
        held.saturating_neg()
    } else {
        held
    })
}

/// The instant something is kept until, `milliseconds` after the Unix epoch.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is no number, as the time of a
/// date that cannot be read is.
pub fn until(milliseconds: f64) -> Result<Instant, Failure> {
    let (first, last) = (Instant::FIRST.milliseconds(), Instant::LAST.milliseconds());
    whole(milliseconds.ceil())
        .ok_or_else(|| Failure::new(Failure::REQUEST, "the time is no number of milliseconds"))
        .and_then(|held| Instant::of(held.clamp(first, last)))
}

/// The instant a clock tells, `milliseconds` after the Unix epoch, or none
/// where it is no number or past either end of time.
#[must_use]
pub fn told(milliseconds: f64) -> Option<Instant> {
    whole(milliseconds.floor()).and_then(|held| Instant::of(held).ok())
}

/// A length of `seconds`, cut up to a whole one.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is no length of time: no number,
/// one below none, or one past the longest.
pub fn seconds(seconds: f64) -> Result<u64, Failure> {
    Some(seconds)
        .filter(|seconds| *seconds >= 0.0)
        .and_then(|seconds| Duration::try_from_secs_f64(seconds.ceil()).ok())
        .map(|held| held.as_secs())
        .ok_or_else(|| Failure::new(Failure::REQUEST, "the seconds are no length of time"))
}

/// The milliseconds since the Unix epoch of `instant`, as a date is made of
/// them. Every one of them is a number JavaScript holds exactly.
#[must_use]
pub fn milliseconds(instant: Instant) -> f64 {
    let counted = instant.milliseconds();
    let held = Duration::from_secs(counted.unsigned_abs()).as_secs_f64();
    if counted.is_negative() { -held } else { held }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(at: f64) -> Result<i64, &'static str> {
        until(at)
            .map(Instant::milliseconds)
            .map_err(|failure| failure.kind)
    }

    #[test]
    fn what_is_kept_until_a_time_is_kept_to_the_end_of_its_millisecond() {
        let (first, last) = (Instant::FIRST.milliseconds(), Instant::LAST.milliseconds());
        for (at, held) in [
            (0.0, 0),
            (1_800_000_000_500.0, 1_800_000_000_500),
            (1.001, 2),
            (-1.0, -1),
            (-1.5, -1),
            (-0.5, 0),
            (253_402_207_200_999.0, last),
            (253_402_207_201_000.0, last),
            (8.64e15, last),
            (1e300, last),
            (f64::INFINITY, last),
            (-377_705_023_201_000.0, first),
            (-377_705_023_201_001.0, first),
            (-8.64e15, first),
            (f64::NEG_INFINITY, first),
        ] {
            assert_eq!(kept(at), Ok(held), "{at}");
        }
        assert_eq!(kept(f64::NAN), Err(Failure::REQUEST));
    }

    #[test]
    fn a_clock_is_cut_down_and_tells_no_time_past_either_end() {
        for (at, tells) in [
            (0.0, Some(0)),
            (1.9, Some(1)),
            (-0.5, Some(-1)),
            (-1.0, Some(-1)),
            (253_402_207_200_999.0, Some(253_402_207_200_999)),
            (253_402_207_201_000.0, None),
            (-377_705_023_201_000.0, Some(-377_705_023_201_000)),
            (-377_705_023_201_001.0, None),
            (f64::NAN, None),
        ] {
            assert_eq!(told(at).map(Instant::milliseconds), tells, "{at}");
        }
    }

    #[test]
    fn a_length_is_cut_up_to_a_whole_second_and_is_never_below_none() {
        for (given, whole) in [
            (0.0, 0),
            (0.2, 1),
            (60.0, 60),
            (60.1, 61),
            (9_007_199_254_740_992.0, 1 << 53),
        ] {
            assert_eq!(seconds(given), Ok(whole), "{given}");
        }
        for none in [-0.5, -1.0, f64::NAN, f64::INFINITY, 1e300] {
            let refused = seconds(none).unwrap_err();
            assert_eq!(refused.kind, Failure::REQUEST, "{none}");
        }
    }

    #[test]
    fn an_instant_is_handed_back_as_the_number_it_was_made_of() {
        for at in [
            0.0,
            1_800_000_000_500.0,
            -1.0,
            253_402_207_200_999.0,
            -377_705_023_201_000.0,
        ] {
            let held = until(at).unwrap();
            assert_eq!(until(milliseconds(held)), Ok(held), "{at}");
            assert_eq!(milliseconds(held).to_string(), at.to_string());
        }
    }
}
