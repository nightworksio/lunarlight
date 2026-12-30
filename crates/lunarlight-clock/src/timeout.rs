//! How long something is waited for: more than no time, and no longer than
//! the caller holds it to.

use std::time::Duration;

use lunarlight_said::{Lasting, Message};

use crate::messages;

/// How long something may be waited for: a connection to open, a request
/// to be answered, a statement to run. More than no time, and no longer
/// than a ceiling where the one who waits has one.
///
/// Whatever waits holds its work to a timer of this length, and a timer of
/// no time has run out before anything could come back: every request
/// would fail as one that timed out, and every connection as one never
/// made. A service told a timeout of zero may read it as none at all, as
/// Postgres reads a statement timeout, and wait without end. None is
/// refused where it is made rather than met wherever it is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timeout(Duration);

impl Timeout {
    /// A timeout of `timeout`.
    ///
    /// # Errors
    ///
    /// [`NoTimeout`] where `timeout` is zero.
    pub const fn new(timeout: Duration) -> Result<Self, NoTimeout> {
        if timeout.is_zero() {
            Err(NoTimeout { most: None })
        } else {
            Ok(Self(timeout))
        }
    }

    /// A timeout of `timeout`, held to `most`, the longest the one who
    /// waits holds: a service that refuses a longer one would take it here
    /// and fail at every use.
    ///
    /// # Errors
    ///
    /// [`NoTimeout`] where `timeout` is zero or longer than `most`.
    pub const fn within(timeout: Duration, most: Duration) -> Result<Self, NoTimeout> {
        if timeout.is_zero() || timeout.as_nanos() > most.as_nanos() {
            Err(NoTimeout { most: Some(most) })
        } else {
            Ok(Self(timeout))
        }
    }

    /// A timeout of `SECONDS` seconds, for one written in the source, as a
    /// default is: there is nothing to refuse, as one of no seconds does not
    /// compile.
    ///
    /// ```
    /// use lunarlight_clock::Timeout;
    ///
    /// const CONNECT: Timeout = Timeout::seconds::<10>();
    /// assert_eq!(CONNECT.get().as_secs(), 10);
    /// ```
    ///
    /// ```compile_fail,E0080
    /// const NONE: lunarlight_clock::Timeout = lunarlight_clock::Timeout::seconds::<0>();
    /// ```
    #[must_use]
    pub const fn seconds<const SECONDS: u64>() -> Self {
        const { assert!(SECONDS > 0, "a timeout is more than no time") };
        Self(Duration::from_secs(SECONDS))
    }

    /// How long it is.
    #[must_use]
    pub const fn get(self) -> Duration {
        self.0
    }

    /// How long it is in whole milliseconds, rounded up, as a host's timer
    /// or a service's setting is told it: one shorter than a millisecond
    /// would otherwise be told as zero, a timer that goes off at once, or
    /// a setting read as none.
    #[must_use]
    pub const fn ceil_millis(self) -> u128 {
        self.0.as_nanos().div_ceil(1_000_000)
    }
}

/// Why a timeout cannot be made: it is zero, and nothing is reached in no
/// time, or it is longer than the ceiling it was held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoTimeout {
    most: Option<Duration>,
}

impl NoTimeout {
    /// The word for this refusal, `no_timeout`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_timeout"
    }

    /// The ceiling the timeout was held to, where it was held to one.
    #[must_use]
    pub const fn most(&self) -> Option<Duration> {
        self.most
    }
}

impl NoTimeout {
    /// What a timeout is, with its ceiling in milliseconds where it is a
    /// whole number of them that a count holds, as a service writes one,
    /// and as a length of time where it is not.
    fn message(&self) -> Message<'static> {
        let Some(most) = self.most else {
            return messages::no_timeout();
        };
        match u64::try_from(most.as_millis()) {
            Ok(millis) if most.subsec_nanos() % 1_000_000 == 0 => {
                messages::no_timeout_millis(millis)
            }
            _ => messages::no_timeout_lasting(Lasting::of(most)),
        }
    }
}

lunarlight_said::says!(NoTimeout);

impl std::error::Error for NoTimeout {}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says;

    use super::*;

    #[test]
    fn a_timeout_of_no_time_is_refused() {
        assert_eq!(Timeout::new(Duration::ZERO), Err(NoTimeout { most: None }));
        let least = Duration::from_nanos(1);
        assert_eq!(Timeout::new(least).map(Timeout::get), Ok(least));
        assert_eq!(
            Timeout::new(Duration::MAX).map(Timeout::get),
            Ok(Duration::MAX)
        );
    }

    #[test]
    fn a_timeout_held_to_a_ceiling_is_refused_past_it() {
        let most = Duration::from_millis(2_147_483_647);
        let refused = Err(NoTimeout { most: Some(most) });
        assert_eq!(Timeout::within(Duration::ZERO, most), refused);
        let least = Duration::from_nanos(1);
        assert_eq!(Timeout::within(least, most).map(Timeout::get), Ok(least));
        assert_eq!(Timeout::within(most, most).map(Timeout::get), Ok(most));
        let past = most.saturating_add(Duration::from_nanos(1));
        assert_eq!(Timeout::within(past, most), refused);
        assert_eq!(Timeout::within(Duration::MAX, most), refused);
    }

    #[test]
    fn a_timeout_written_in_seconds_is_that_many() {
        assert_eq!(Timeout::seconds::<10>().get(), Duration::from_secs(10));
        assert_eq!(Timeout::seconds::<1>().get(), Duration::from_secs(1));
    }

    #[test]
    fn a_timeout_in_milliseconds_is_rounded_up_and_never_told_as_none() {
        let millis = |nanos| Timeout(Duration::from_nanos(nanos)).ceil_millis();
        assert_eq!(millis(1), 1);
        assert_eq!(millis(500_000), 1);
        assert_eq!(millis(999_999), 1);
        assert_eq!(millis(1_000_000), 1);
        assert_eq!(millis(1_000_001), 2);
        assert_eq!(millis(200_000_000), 200);
        assert_eq!(
            Timeout(Duration::from_millis(2_147_483_647)).ceil_millis(),
            2_147_483_647
        );
        assert_eq!(
            Timeout(Duration::MAX).ceil_millis(),
            Duration::MAX.as_nanos().div_ceil(1_000_000)
        );
    }

    #[test]
    fn no_timeout_says_what_a_timeout_is_and_its_ceiling() {
        let refused = |most| NoTimeout { most };
        assert_eq!(refused(None).kind(), "no_timeout");
        assert_eq!(refused(None).most(), None);
        assert_eq!(refused(None).to_string(), "a timeout is more than no time");
        let most = Duration::from_millis(2_147_483_647);
        assert_eq!(refused(Some(most)).most(), Some(most));
        assert_eq!(
            refused(Some(most)).to_string(),
            "a timeout is more than no time and at most 2147483647 ms"
        );
        assert_eq!(
            refused(Some(Duration::from_micros(1_500))).to_string(),
            "a timeout is more than no time and at most 0.0015 seconds"
        );
        // A ceiling of more milliseconds than a count holds is told as a
        // length of time.
        assert_eq!(
            refused(Some(Duration::from_secs(u64::MAX))).to_string(),
            "a timeout is more than no time and at most 18446744073709551615 seconds"
        );
    }

    #[test]
    fn no_timeout_is_said_by_its_message_with_the_ceiling_an_argument() {
        let said = NoTimeout { most: None }.said();
        assert_eq!(said.id(), "clock.no_timeout");
        let said = NoTimeout {
            most: Some(Duration::from_secs(30)),
        }
        .said();
        assert_eq!(said.id(), "clock.no_timeout_millis");
        let said = NoTimeout {
            most: Some(Duration::from_nanos(1)),
        }
        .said();
        assert_eq!(said.id(), "clock.no_timeout_lasting");
    }
}
