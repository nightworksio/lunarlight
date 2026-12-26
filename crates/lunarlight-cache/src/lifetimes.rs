//! How long a value is good for, and how long it may still be served after.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_backoff::share;
use lunarlight_clock::later;

use crate::entry::Until;

/// How long a value of a [`Kind`](crate::Kind) is good for, and for how long
/// after that it may be served stale, as RFC 5861 has it.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_cache::Lifetimes;
///
/// // Good for five minutes, served stale for one more while it is worked
/// // out again, and for a day where that fails.
/// const RATES: Lifetimes = Lifetimes::new(Duration::from_mins(5))
///     .stale_while_revalidate(Duration::from_mins(1))
///     .stale_if_error(Duration::from_hours(24));
/// assert_eq!(RATES.fresh(), Duration::from_mins(5));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Lifetimes {
    fresh: Duration,
    again: Duration,
    error: Duration,
    spread: u8,
}

impl Lifetimes {
    /// The share of the freshness that is spread unless the caller says
    /// otherwise, in percent.
    pub const SPREAD: u8 = 10;

    /// Fresh for `fresh`, less up to [`SPREAD`](Self::SPREAD) percent of
    /// it, and never served stale.
    #[must_use]
    pub const fn new(fresh: Duration) -> Self {
        Self {
            fresh,
            again: Duration::ZERO,
            error: Duration::ZERO,
            spread: Self::SPREAD,
        }
    }

    /// The same, served stale for up to `again` after it was fresh, while
    /// it is worked out again: RFC 5861's `stale-while-revalidate`.
    #[must_use]
    pub const fn stale_while_revalidate(mut self, again: Duration) -> Self {
        self.again = again;
        self
    }

    /// The same, served stale for up to `error` after it was fresh, where
    /// working it out again fails: RFC 5861's `stale-if-error`.
    #[must_use]
    pub const fn stale_if_error(mut self, error: Duration) -> Self {
        self.error = error;
        self
    }

    /// The same, each value fresh for less by a random share of up to
    /// `percent` percent, and no more than all of it. None makes the values
    /// that are worked out together run out together.
    #[must_use]
    pub const fn spread(mut self, percent: u8) -> Self {
        self.spread = if percent > 100 { 100 } else { percent };
        self
    }

    /// How long a value is fresh at most.
    #[must_use]
    pub const fn fresh(self) -> Duration {
        self.fresh
    }

    /// Until when a value worked out at `now` is fresh and stale, `draw`
    /// being the random share it is spread by, or nothing where the host
    /// has none to give.
    pub(crate) fn until(self, now: Timestamp, draw: Option<u16>) -> Until {
        let most = self
            .fresh
            .saturating_mul(u32::from(self.spread))
            .checked_div(100)
            .unwrap_or_default();
        let less = draw.map_or(Duration::ZERO, |draw| share(most, draw));
        let fresh = later(now, self.fresh.saturating_sub(less));
        Until {
            fresh,
            again: later(fresh, self.again),
            error: later(fresh, self.error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn seconds(until: Until) -> [i64; 3] {
        [until.fresh, until.again, until.error].map(Timestamp::as_second)
    }

    #[test]
    fn the_stale_lifetimes_count_from_the_end_of_the_first() {
        let lifetimes = Lifetimes::new(Duration::from_secs(100));
        assert_eq!(seconds(lifetimes.until(NOW, None)), [100, 100, 100]);
        let stale = lifetimes
            .stale_while_revalidate(Duration::from_secs(10))
            .stale_if_error(Duration::from_secs(500));
        assert_eq!(seconds(stale.until(NOW, None)), [100, 110, 600]);
        // Half of the draw is half of the tenth.
        assert_eq!(seconds(stale.until(NOW, Some(1 << 15))), [95, 105, 595]);
    }

    #[test]
    fn the_spread_only_ever_shortens() {
        let of = |percent, draw| {
            let lifetimes = Lifetimes::new(Duration::from_secs(1000)).spread(percent);
            lifetimes.until(NOW, Some(draw)).fresh.as_millisecond()
        };
        assert_eq!(of(20, 0), 1_000_000);
        assert_eq!(of(20, 1 << 15), 900_000);
        assert_eq!(of(20, u16::MAX), 800_004);
        assert_eq!(of(0, u16::MAX), 1_000_000);
        assert_eq!(of(100, 1 << 15), 500_000);
        assert_eq!(of(255, 1 << 15), 500_000);
    }

    #[test]
    fn a_lifetime_past_every_instant_ends_at_the_last() {
        let lifetimes = Lifetimes::new(Duration::MAX).stale_if_error(Duration::MAX);
        let until = lifetimes.until(NOW, Some(u16::MAX));
        assert_eq!(until.fresh, Timestamp::MAX);
        assert_eq!(until.error, Timestamp::MAX);
    }
}
