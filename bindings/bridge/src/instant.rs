//! An instant, as every host hands one over and is answered one: whole
//! milliseconds since the Unix epoch, `{ "milliseconds": 1800000000000 }` in
//! JSON.
//!
//! It is an object and no number on its own, so a count in another unit, a
//! text and a count with a fraction are refused, and never read as another
//! time. A host's own dates are finer: a binding cuts what something is asked
//! at down to the millisecond, and what something is kept until up to it, so
//! that nothing is forgotten, or let in again, a part of one early.
//!
//! A length of time is a whole number of seconds wherever its name says
//! nothing else, as `wait_ms` does.

use jiff::Timestamp;
#[cfg(any(feature = "openid", feature = "token", feature = "webhook"))]
use lunarlight_clock::Clock;

use crate::failure::Failure;

/// What a count past the instants there are is refused with.
const UNHELD: &str =
    "the milliseconds are no instant: before the year -9999, or past the year 9999";

/// An instant a timestamp holds, in whole milliseconds since the Unix epoch.
///
/// JSON writes it `{ "milliseconds": 1800000000000 }`, and it is read from
/// that alone: a bare number, which could count seconds, and a text are each a
/// request that cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instant(i64);

impl Instant {
    /// The first instant there is.
    pub const FIRST: Self = Self(-377_705_023_201_000);

    /// The last instant there is, which a host's date that means never is cut
    /// to.
    pub const LAST: Self = Self(253_402_207_200_999);

    /// The instant `milliseconds` after the Unix epoch.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where it is before [`FIRST`](Self::FIRST)
    /// or past [`LAST`](Self::LAST).
    pub fn of(milliseconds: i64) -> Result<Self, Failure> {
        let held = Self(milliseconds);
        if (Self::FIRST..=Self::LAST).contains(&held) {
            Ok(held)
        } else {
            Err(Failure::new(Failure::REQUEST, UNHELD))
        }
    }

    /// The milliseconds since the Unix epoch.
    #[must_use]
    pub const fn milliseconds(self) -> i64 {
        self.0
    }

    /// The instant as the crates take one.
    pub(crate) fn timestamp(self) -> Timestamp {
        // Every count between the two ends is one a timestamp holds.
        Timestamp::from_millisecond(self.0).unwrap_or(Timestamp::MAX)
    }

    /// The whole second it is in, counted from the Unix epoch and rounded down.
    #[cfg(feature = "session")]
    pub(crate) const fn whole_second(self) -> i64 {
        self.0.div_euclid(1000)
    }

    /// The instant as JSON writes it, for a binding that answers one as a text.
    #[cfg(any(
        feature = "openid",
        feature = "schedule",
        feature = "session",
        feature = "token",
        feature = "webauthn",
        feature = "webhook"
    ))]
    #[must_use]
    pub fn json(self) -> String {
        crate::failure::written(&self)
    }

    /// `at`, cut up to the millisecond: what something is kept until, or an
    /// instant of whole seconds.
    #[cfg(any(
        feature = "openid",
        feature = "schedule",
        feature = "token",
        feature = "webhook"
    ))]
    pub(crate) fn cut_up(at: Timestamp) -> Self {
        let whole = at.as_millisecond();
        // What a timestamp holds past the whole millisecond has its sign, so
        // that of one before the epoch is cut up already.
        let past = i64::from(at.subsec_nanosecond() % 1_000_000 > 0);
        Self(whole.saturating_add(past)).min(Self::LAST)
    }
}

/// It tells the time a request names, which its host read from its own clock.
#[cfg(any(feature = "openid", feature = "token", feature = "webhook"))]
impl Clock for Instant {
    fn now(&self) -> Timestamp {
        self.timestamp()
    }
}

#[cfg(any(
    feature = "openid",
    feature = "schedule",
    feature = "session",
    feature = "token",
    feature = "webauthn",
    feature = "webhook"
))]
mod json;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_of_time_are_held_and_nothing_past_them() {
        for (end, past, at) in [
            (Instant::FIRST, -1, Timestamp::MIN.as_millisecond()),
            (Instant::LAST, 1, Timestamp::MAX.as_millisecond()),
        ] {
            assert_eq!(end.milliseconds(), at);
            assert_eq!(Instant::of(at), Ok(end));
            assert_eq!(end.timestamp().as_millisecond(), at);
            let refusal = Instant::of(at + past).unwrap_err();
            assert_eq!(
                (refusal.kind, refusal.message.as_str()),
                ("request", UNHELD)
            );
        }
        // A double's bits, read as a count.
        assert!(Instant::of(4_800_000_000_000_000_000).is_err());
        assert!(Instant::of(i64::MIN).is_err());
    }

    #[cfg(any(
        feature = "openid",
        feature = "schedule",
        feature = "token",
        feature = "webhook"
    ))]
    #[test]
    fn what_is_kept_until_an_instant_is_kept_to_the_end_of_its_millisecond() {
        for (at, until) in [
            ("1970-01-01T00:00:00.001Z", 1),
            ("1970-01-01T00:00:00.001000001Z", 2),
            ("1970-01-01T00:00:00.0009Z", 1),
            ("1969-12-31T23:59:59.999Z", -1),
            ("1969-12-31T23:59:59.9981Z", -1),
            ("1969-12-31T23:59:59.9999Z", 0),
        ] {
            assert_eq!(Instant::cut_up(at.parse().unwrap()).0, until, "{at}");
        }
        assert_eq!(Instant::cut_up(Timestamp::MAX), Instant::LAST);
    }
}
