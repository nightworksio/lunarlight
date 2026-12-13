//! How long a connection or a request is waited for.

use std::fmt;
use std::time::Duration;

/// How long a connection may take to open, or a request to be answered:
/// more than no time.
///
/// Every adapter holds a request or a connection to a timer of this
/// length, and a timer of no time has run out before the first byte could
/// come back, so every request would fail as one that timed out, and
/// every connection as one never made. None is refused where it is made
/// rather than met at every request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timeout(Duration);

/// How long a connection may take to open unless the policy says
/// otherwise.
pub(crate) const CONNECT: Timeout = Timeout(Duration::from_secs(10));

/// How long a request may take unless the policy says otherwise.
pub(crate) const TOTAL: Timeout = Timeout(Duration::from_secs(30));

impl Timeout {
    /// A timeout of `timeout`.
    ///
    /// # Errors
    ///
    /// [`NoTimeout`] where `timeout` is zero.
    pub const fn new(timeout: Duration) -> Result<Self, NoTimeout> {
        if timeout.is_zero() {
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
}

/// Why a timeout cannot be made: it is zero, and nothing is reached in no
/// time.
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
        f.write_str("a timeout is more than no time")
    }
}

impl std::error::Error for NoTimeout {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_of_no_time_is_refused() {
        assert_eq!(Timeout::new(Duration::ZERO), Err(NoTimeout));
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
        assert_eq!(TOTAL.get(), Duration::from_secs(30));
    }

    #[test]
    fn no_timeout_says_what_a_timeout_is() {
        assert_eq!(NoTimeout.kind(), "no_timeout");
        assert_eq!(NoTimeout.to_string(), "a timeout is more than no time");
    }
}
