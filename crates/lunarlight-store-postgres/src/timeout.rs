//! How long the database is waited for, wherever the caller says so.

use std::fmt;
use std::time::Duration;

/// How long something of the database may take: making a connection,
/// running a statement, or giving any answer. More than no time.
///
/// None is refused where it is made rather than met where it is used, as it
/// means something different in each place and nothing the caller asked
/// for in any. Postgres reads a statement timeout of zero as none at all,
/// so a statement would run without end, while a connection made within no
/// time, or an answer waited for no time, is given up before the database
/// could say anything, and every transaction fails as one the database went
/// silent on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timeout(Duration);

/// How long making a connection may take unless the caller sets it.
pub(crate) const CONNECT: Timeout = Timeout(Duration::from_secs(10));

/// How long one statement may run unless the caller sets it.
pub(crate) const STATEMENT: Timeout = Timeout(Duration::from_secs(30));

impl Timeout {
    /// A timeout of `timeout`.
    ///
    /// # Errors
    ///
    /// [`NoTime`] where `timeout` is zero.
    pub const fn new(timeout: Duration) -> Result<Self, NoTime> {
        if timeout.is_zero() {
            Err(NoTime)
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
    /// be told as zero, which Postgres reads as none.
    pub(crate) fn millis(self) -> u128 {
        self.0.as_nanos().div_ceil(1_000_000)
    }
}

/// Why a timeout cannot be made: it is zero, and nothing of the database
/// is done in no time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoTime;

impl NoTime {
    /// The word for this refusal, `no_time`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_time"
    }
}

impl fmt::Display for NoTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a timeout is more than no time")
    }
}

impl std::error::Error for NoTime {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_of_no_time_is_refused() {
        assert_eq!(Timeout::new(Duration::ZERO), Err(NoTime));
        let least = Duration::from_nanos(1);
        assert_eq!(Timeout::new(least).map(Timeout::get), Ok(least));
        assert_eq!(
            Timeout::new(Duration::MAX).map(Timeout::get),
            Ok(Duration::MAX)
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
        let most = Timeout(Duration::MAX).millis();
        assert_eq!(most, Duration::MAX.as_millis() + 1);
    }

    #[test]
    fn no_time_says_what_a_timeout_is() {
        assert_eq!(NoTime.kind(), "no_time");
        assert_eq!(NoTime.to_string(), "a timeout is more than no time");
    }
}
