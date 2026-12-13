//! How long the database is waited for, wherever the caller says so.

use std::fmt;
use std::time::Duration;

/// How long something of the database may take: making a connection,
/// running a statement, or giving any answer. More than no time, and at
/// most [`MOST`](Self::MOST).
///
/// None is refused where it is made rather than met where it is used, as it
/// means something different in each place and nothing the caller asked
/// for in any. Postgres reads a statement timeout of zero as none at all,
/// so a statement would run without end, while a connection made within no
/// time, or an answer waited for no time, is given up before the database
/// could say anything, and every transaction fails as one the database went
/// silent on.
///
/// One longer than Postgres holds is refused there too: the server refuses
/// the login of a connection whose statement timeout is past it, so it
/// would be taken here and fail at every connection. The three are held to
/// the one bound, so a timeout made for one of them can be given to any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timeout(Duration);

/// How long making a connection may take unless the caller sets it.
pub(crate) const CONNECT: Timeout = Timeout(Duration::from_secs(10));

/// How long one statement may run unless the caller sets it.
pub(crate) const STATEMENT: Timeout = Timeout(Duration::from_secs(30));

impl Timeout {
    /// The longest timeout: 2³¹ − 1 milliseconds, about 24.8 days, the
    /// most a statement timeout of Postgres holds, which keeps it in a
    /// signed 32-bit count of milliseconds.
    pub const MOST: Duration = Duration::from_millis(2_147_483_647);

    /// A timeout of `timeout`.
    ///
    /// # Errors
    ///
    /// [`NoTimeout`] where `timeout` is zero, or longer than
    /// [`MOST`](Self::MOST).
    pub const fn new(timeout: Duration) -> Result<Self, NoTimeout> {
        if timeout.is_zero() || timeout.as_nanos() > Self::MOST.as_nanos() {
            Err(NoTimeout)
        } else {
            Ok(Self(timeout))
        }
    }

    /// How long it is.
    #[must_use]
    pub const fn get(self) -> Duration {
        self.0
    }

    /// How long it is in whole milliseconds, as Postgres is told a statement
    /// timeout, rounded up: one shorter than a millisecond would otherwise
    /// be told as zero, which Postgres reads as none. [`MOST`](Self::MOST)
    /// is a whole number of them, so no timeout is rounded up past it.
    pub(crate) fn millis(self) -> u128 {
        self.0.as_nanos().div_ceil(1_000_000)
    }
}

/// Why a timeout cannot be made: it is zero, and nothing of the database
/// is done in no time, or it is longer than Postgres holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoTimeout;

impl NoTimeout {
    /// The word for this refusal, `no_timeout`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_timeout"
    }
}

impl fmt::Display for NoTimeout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "a timeout is more than no time and at most 2147483647 ms, the longest Postgres holds",
        )
    }
}

impl std::error::Error for NoTimeout {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_of_no_time_or_past_the_most_is_refused() {
        assert_eq!(Timeout::new(Duration::ZERO), Err(NoTimeout));
        let least = Duration::from_nanos(1);
        assert_eq!(Timeout::new(least).map(Timeout::get), Ok(least));
        let most = Timeout::MOST;
        assert_eq!(Timeout::new(most).map(Timeout::get), Ok(most));
        let past = most.saturating_add(Duration::from_nanos(1));
        assert_eq!(Timeout::new(past), Err(NoTimeout));
        assert_eq!(Timeout::new(Duration::MAX), Err(NoTimeout));
    }

    #[test]
    fn the_most_is_the_longest_statement_timeout_postgres_holds() {
        assert_eq!(Timeout::MOST.as_millis(), 2_147_483_647);
        assert_eq!(
            Timeout::MOST.as_millis(),
            u128::from(i32::MAX.unsigned_abs())
        );
    }

    #[test]
    fn the_defaults_are_ten_and_thirty_seconds() {
        assert_eq!(CONNECT.get(), Duration::from_secs(10));
        assert_eq!(STATEMENT.get(), Duration::from_secs(30));
    }

    #[test]
    fn a_timeout_in_milliseconds_is_never_told_as_none() {
        let millis = |nanos| Timeout(Duration::from_nanos(nanos)).millis();
        assert_eq!(millis(1), 1);
        assert_eq!(millis(999_999), 1);
        assert_eq!(millis(1_000_000), 1);
        assert_eq!(millis(1_000_001), 2);
        assert_eq!(millis(200_000_000), 200);
        assert_eq!(Timeout(Timeout::MOST).millis(), 2_147_483_647);
    }

    #[test]
    fn no_timeout_says_what_a_timeout_is() {
        assert_eq!(NoTimeout.kind(), "no_timeout");
        assert_eq!(
            NoTimeout.to_string(),
            "a timeout is more than no time and at most 2147483647 ms, the longest Postgres holds"
        );
    }
}
