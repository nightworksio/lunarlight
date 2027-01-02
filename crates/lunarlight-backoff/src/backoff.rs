//! A wait that doubles each time, spread between half of it and all of it.

use std::time::Duration;

use crate::draw::{millis, share_millis};

/// How long to wait before trying again: [`first`](Self::first) after the
/// first failure, doubled after each failure in a row, up to
/// [`longest`](Self::longest).
///
/// A success starts the waits from the first again, so a client that was
/// served for an hour and failed waits as little as one that never failed.
/// One that keeps failing asks less and less often.
///
/// With [`jitter`](Self::jitter), each wait falls between half of it and all
/// of it, so clients that failed together do not all try again at once.
/// Where it falls is worked out in whole milliseconds from a draw of 16
/// bits, so every language waits alike for the same draw:
///
/// ```text
/// wait  = first × 2^failures, held to longest, in whole milliseconds
/// half  = wait ÷ 2, rounded down
/// moved = half + half × draw ÷ 65,536, rounded down
/// ```
///
/// Where no draw can be made, the wait is not moved. A wait of any time at
/// all is at least a millisecond, moved or not, so rounding never has a
/// client try again at once: only a first wait of no time does.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_backoff::Backoff;
///
/// let backoff = Backoff::new(Duration::from_secs(1), Duration::from_mins(1));
/// assert_eq!(backoff.wait(0, None), Duration::from_secs(1));
/// assert_eq!(backoff.wait(3, Some(0)), Duration::from_secs(8));
/// assert_eq!(backoff.wait(9, None), Duration::from_mins(1));
/// assert_eq!(Backoff::STANDARD.wait(1, Some(32_768)), Duration::from_millis(1_500));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Backoff {
    /// The wait after the first failure.
    pub first: Duration,
    /// The longest wait. One shorter than the first is taken as the first.
    pub longest: Duration,
    /// Whether each wait falls between half of it and all of it.
    pub jitter: bool,
}

impl Backoff {
    /// A second at first, a minute at most, jittered: a client that lost
    /// its connection is back within a second, and a service that is down
    /// is asked once a minute by each client, spread across the minute.
    pub const STANDARD: Self = Self {
        first: Duration::from_secs(1),
        longest: Duration::from_mins(1),
        jitter: true,
    };

    /// Waits from `first` to `longest`, not jittered: a wait that is moved
    /// is one the caller chose to move, so one that names no jitter is
    /// taken as it was worked out, in every language alike.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use lunarlight_backoff::Backoff;
    ///
    /// let backoff = Backoff::new(Duration::from_secs(2), Duration::from_secs(5));
    /// assert!(!backoff.jitter);
    /// assert_eq!(backoff.wait(1, Some(0)), Duration::from_secs(4));
    /// ```
    #[must_use]
    pub const fn new(first: Duration, longest: Duration) -> Self {
        Self {
            first,
            longest,
            jitter: false,
        }
    }

    /// The wait after `failures` failures in a row, less one: 0 for the
    /// first, moved by `draw` as the [rule](Self) works it out.
    #[must_use]
    pub fn wait(&self, failures: u32, draw: Option<u16>) -> Duration {
        let longest = self.longest.max(self.first);
        let wait = 2_u32
            .checked_pow(failures)
            .and_then(|times| self.first.checked_mul(times))
            .map_or(longest, |doubled| doubled.min(longest));
        let least = u64::from(!wait.is_zero());
        let wait = millis(wait).max(least);
        Duration::from_millis(match (self.jitter, draw) {
            (true, Some(draw)) => {
                // Halving cannot overflow; the sum is no more than the wait.
                let half = wait.checked_div(2).unwrap_or_default();
                half.saturating_add(share_millis(half, draw)).max(least)
            }
            _ => wait,
        })
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::STANDARD
    }
}

#[cfg(test)]
mod tests;
