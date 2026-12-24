//! How long the database is waited for, wherever the caller says so.

use std::time::Duration;

use lunarlight_clock::NoTimeout;

/// How long something of the database may take: making a connection,
/// running a statement, or giving any answer. `lunarlight_clock`'s
/// [`Timeout`](lunarlight_clock::Timeout), more than no time, held to at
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
/// It is a type of its own over clock's so that the bound is held by the
/// type of each of them: a timeout of clock's past it cannot be given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timeout(lunarlight_clock::Timeout);

/// How long making a connection may take unless the caller sets it, well
/// within [`Timeout::MOST`].
pub(crate) const CONNECT: Timeout = Timeout(lunarlight_clock::Timeout::seconds::<10>());

/// How long one statement may run unless the caller sets it, well within
/// [`Timeout::MOST`].
pub(crate) const STATEMENT: Timeout = Timeout(lunarlight_clock::Timeout::seconds::<30>());

impl Timeout {
    /// The longest timeout: 2³¹ − 1 milliseconds, about 24.8 days, the
    /// most a statement timeout of Postgres holds, which keeps it in a
    /// signed 32-bit count of milliseconds, as every backend over Postgres
    /// holds it ([`MOST_TIMEOUT`](lunarlight_store_postgres_dialect::MOST_TIMEOUT)).
    pub const MOST: Duration = lunarlight_store_postgres_dialect::MOST_TIMEOUT;

    /// A timeout of `timeout`.
    ///
    /// # Errors
    ///
    /// [`NoTimeout`] where `timeout` is zero, or longer than
    /// [`MOST`](Self::MOST), which it names.
    pub const fn new(timeout: Duration) -> Result<Self, NoTimeout> {
        match lunarlight_clock::Timeout::within(timeout, Self::MOST) {
            Ok(timeout) => Ok(Self(timeout)),
            Err(refused) => Err(refused),
        }
    }

    /// How long it is.
    #[must_use]
    pub const fn get(self) -> Duration {
        self.0.get()
    }

    /// How long it is in whole milliseconds, as Postgres is told a statement
    /// timeout, rounded up: one shorter than a millisecond would otherwise
    /// be told as zero, which Postgres reads as none. [`MOST`](Self::MOST)
    /// is a whole number of them, so no timeout is rounded up past it.
    pub(crate) const fn millis(self) -> u128 {
        self.0.ceil_millis()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_of_no_time_or_past_the_most_is_refused_naming_the_most() {
        let refused = |timeout| Timeout::new(timeout).map_err(|refused| refused.most());
        assert_eq!(refused(Duration::ZERO), Err(Some(Timeout::MOST)));
        let least = Duration::from_nanos(1);
        assert_eq!(Timeout::new(least).map(Timeout::get), Ok(least));
        let most = Timeout::MOST;
        assert_eq!(Timeout::new(most).map(Timeout::get), Ok(most));
        let past = most.saturating_add(Duration::from_nanos(1));
        assert_eq!(refused(past), Err(Some(most)));
        assert_eq!(refused(Duration::MAX), Err(Some(most)));
        assert_eq!(
            Timeout::new(Duration::MAX).map_err(|refused| refused.to_string()),
            Err("a timeout is more than no time and at most 2147483647 ms".to_owned())
        );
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
        let millis = |nanos| {
            Timeout::new(Duration::from_nanos(nanos))
                .map(Timeout::millis)
                .unwrap()
        };
        assert_eq!(millis(1), 1);
        assert_eq!(millis(500_000), 1);
        assert_eq!(millis(999_999), 1);
        assert_eq!(millis(1_000_000), 1);
        assert_eq!(millis(1_000_001), 2);
        assert_eq!(millis(200_000_000), 200);
        assert_eq!(
            Timeout::new(Timeout::MOST).map(Timeout::millis),
            Ok(2_147_483_647)
        );
    }
}
