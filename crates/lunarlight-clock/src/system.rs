//! Reading the host's clock.
//!
//! This is the one file of the crate that reaches outside the process. It is
//! compiled wherever the host has a clock to read: every target but
//! `wasm32-unknown-unknown`, and that one too when the `js` feature says a
//! JavaScript host is beside it.

use jiff::Timestamp;

use crate::Clock;

/// The clock of the host this runs on.
///
/// It never panics. A host whose clock is set outside the years a
/// [`Timestamp`] can hold, before -9999 or after 9999, is answered with the
/// nearest instant one can hold, [`Timestamp::MIN`] or [`Timestamp::MAX`].
/// Such a clock is wrong whatever is done with it, and the nearest instant
/// is wrong by the least.
///
/// On `wasm32-unknown-unknown` this type exists only with the `js` feature,
/// and reads `Date.now()`, which is whole milliseconds. Everywhere else it
/// reads the operating system's clock, or `wasi:clocks`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        // One of the two is compiled, by the target. The JavaScript one is
        // the only line of this crate no native test runs: what it reads is
        // handed to `from_milliseconds`, which the tests below judge.
        #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
        let read = from_system_time(std::time::SystemTime::now());
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        let read = from_milliseconds(js_sys::Date::now());
        read
    }
}

/// `read` as an instant, or the nearest instant there is when `read` is
/// outside what a [`Timestamp`] holds: the latest when `read` is after the
/// Unix epoch, and the earliest when it is before.
#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
fn from_system_time(read: std::time::SystemTime) -> Timestamp {
    let nearest = match read.duration_since(std::time::SystemTime::UNIX_EPOCH) {
        Ok(_) => Timestamp::MAX,
        Err(_) => Timestamp::MIN,
    };
    Timestamp::try_from(read).unwrap_or(nearest)
}

/// What JavaScript's `Date.now()` answered, milliseconds since the Unix
/// epoch as a float, as an instant.
///
/// The float is divided into seconds, which is exact to well under a
/// microsecond for any date a `Timestamp` holds, and the result is rounded
/// back to the millisecond it came from. A number of milliseconds outside
/// what a `Timestamp` holds becomes the nearest instant there is, and a
/// number that is none, which `Date.now()` never answers, becomes the epoch.
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
fn from_milliseconds(milliseconds: f64) -> Timestamp {
    let nearest = if milliseconds.is_nan() {
        Timestamp::UNIX_EPOCH
    } else if milliseconds.is_sign_negative() {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    jiff::SignedDuration::try_from_secs_f64(milliseconds / 1000.0)
        .and_then(Timestamp::from_duration)
        .and_then(|instant| instant.round(jiff::Unit::Millisecond))
        .unwrap_or(nearest)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;

    #[test]
    fn the_system_clock_reads_the_time() {
        // Later than the day this was written, 2026-10-31.
        assert!(SystemClock.now() > Timestamp::from_second(1_793_448_000).unwrap());
    }

    #[test]
    fn reports_a_time_that_moves_forwards() {
        let before = SystemClock.now();
        let after = SystemClock.now();
        assert!(after >= before);
    }

    #[test]
    fn the_system_clock_agrees_with_the_standard_library() {
        let before = SystemTime::now();
        let read = SystemTime::try_from(SystemClock.now()).unwrap();
        let after = SystemTime::now();
        // A minute either way allows for a clock stepped mid-test.
        let slack = Duration::from_secs(60);
        assert!(read + slack >= before);
        assert!(read <= after + slack);
    }

    #[test]
    fn a_system_time_within_range_is_that_instant() {
        let read = SystemTime::UNIX_EPOCH + Duration::new(1_700_000_000, 123_456_789);
        assert_eq!(
            from_system_time(read),
            Timestamp::new(1_700_000_000, 123_456_789).unwrap()
        );
        let early = SystemTime::UNIX_EPOCH - Duration::from_hours(24);
        assert_eq!(
            from_system_time(early),
            Timestamp::from_second(-86_400).unwrap()
        );
    }

    #[test]
    fn a_system_time_out_of_range_is_the_nearest_instant() {
        // About 15,000 years either side of 1970, where the platform's
        // `SystemTime` reaches that far.
        let far = Duration::from_hours(24 * 365 * 15_000);
        let late = SystemTime::UNIX_EPOCH.checked_add(far);
        assert_eq!(late.map(from_system_time), late.map(|_| Timestamp::MAX));
        let early = SystemTime::UNIX_EPOCH.checked_sub(far);
        assert_eq!(early.map(from_system_time), early.map(|_| Timestamp::MIN));
    }

    #[test]
    fn javascript_milliseconds_are_that_instant_to_the_millisecond() {
        assert_eq!(from_milliseconds(0.0), Timestamp::UNIX_EPOCH);
        for milliseconds in [
            1_i64,
            999,
            1_700_000_000_123,
            1_793_448_000_001,
            1_793_448_000_999,
            253_402_207_199_999,
            -1,
            -86_400_001,
            -62_135_596_800_123,
        ] {
            let float = milliseconds.to_string().parse::<f64>().unwrap();
            assert_eq!(
                from_milliseconds(float),
                Timestamp::from_millisecond(milliseconds).unwrap(),
                "{milliseconds} ms"
            );
        }
    }

    #[test]
    fn javascript_milliseconds_out_of_range_are_the_nearest_instant() {
        // `Date` holds ±8.64e15 ms, about 270,000 years either side of 1970.
        assert_eq!(from_milliseconds(8.64e15), Timestamp::MAX);
        assert_eq!(from_milliseconds(-8.64e15), Timestamp::MIN);
        assert_eq!(from_milliseconds(f64::INFINITY), Timestamp::MAX);
        assert_eq!(from_milliseconds(f64::NEG_INFINITY), Timestamp::MIN);
        assert_eq!(from_milliseconds(f64::NAN), Timestamp::UNIX_EPOCH);
        assert_eq!(from_milliseconds(-f64::NAN), Timestamp::UNIX_EPOCH);
    }
}
