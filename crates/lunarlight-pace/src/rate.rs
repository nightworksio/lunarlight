//! How fast requests may go.

use std::time::Duration;

/// A token bucket: `burst` requests may go at once, and the bucket gains
/// one back each `every`.
///
/// A bucket and not a fixed gap between requests, because a run that has
/// been quiet for a while has used none of its share, and may spend a
/// little of it at once without asking more of the service over time than
/// one request each `every`.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_pace::Rate;
///
/// // Five at once after a quiet spell, and one a second after that.
/// let rate = Rate::every(Duration::from_secs(1)).burst(5);
/// assert_eq!(rate.burst, 5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rate {
    /// How long the bucket takes to gain one request back. None at all
    /// paces nothing.
    pub every: Duration,
    /// How many requests the bucket holds when it is full. A burst of none
    /// is taken as one: a bucket that holds nothing would send nothing, and
    /// a [`Budget`](crate::Budget) of no requests is how to say that.
    pub burst: u32,
}

impl Rate {
    /// No pace at all, for a [`Pace`](crate::Pace) that only keeps a
    /// budget.
    pub const UNPACED: Self = Self::every(Duration::ZERO);

    /// One request each `every`, and never two at once.
    #[must_use]
    pub const fn every(every: Duration) -> Self {
        Self { every, burst: 1 }
    }

    /// The same rate, with a bucket that holds `burst` requests.
    #[must_use]
    pub const fn burst(self, burst: u32) -> Self {
        Self { burst, ..self }
    }

    /// How far ahead of its turn a request may go: the bucket's worth of
    /// requests beyond the one that goes.
    pub(crate) const fn ahead(self) -> Duration {
        self.every.saturating_mul(self.burst.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_rate_is_one_request_each_interval_until_it_is_given_a_burst() {
        let rate = Rate::every(SECOND);
        assert_eq!(
            rate,
            Rate {
                every: SECOND,
                burst: 1
            }
        );
        assert_eq!(
            rate.burst(4),
            Rate {
                every: SECOND,
                burst: 4
            }
        );
        assert_eq!(Rate::UNPACED, Rate::every(Duration::ZERO));
    }

    #[test]
    fn a_full_bucket_lets_a_request_go_ahead_by_the_requests_it_holds_beyond_one() {
        assert_eq!(Rate::every(SECOND).ahead(), Duration::ZERO);
        assert_eq!(Rate::every(SECOND).burst(0).ahead(), Duration::ZERO);
        assert_eq!(Rate::every(SECOND).burst(4).ahead(), SECOND * 3);
        assert_eq!(Rate::UNPACED.burst(4).ahead(), Duration::ZERO);
        assert_eq!(Rate::every(Duration::MAX).burst(3).ahead(), Duration::MAX);
    }
}
