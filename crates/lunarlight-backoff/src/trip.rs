//! When a breaker opens, and for how long.

use std::time::Duration;

use crate::backoff::Backoff;

/// When a [`Breaker`](crate::Breaker) opens and how long it stays open:
/// what a breaker is held to, written in code, while the breaker itself is
/// kept in a store.
///
/// It opens after [`failures`](Self::failures) failures in a row, each about
/// a target other than the one before, and pauses for the
/// [`pause`](Self::pause)'s waits: the first after it opens, doubled each
/// time it opens again without a success in between. Once a pause is over
/// one request at a time is let through as a trial, which holds the breaker
/// for at most [`trial`](Self::trial).
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_backoff::Trip;
///
/// let patient = Trip { failures: 10, ..Trip::STANDARD };
/// assert_eq!(patient.trial, Duration::from_mins(1));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Trip {
    /// How many failures in a row open the breaker. None is taken as one.
    pub failures: u32,
    /// How long it stays open: the first wait after it opens, the next
    /// after it opens again, and so on. Where it is jittered, each pause
    /// is moved by the draw the breaker is given.
    pub pause: Backoff,
    /// How long a trial holds a half-open breaker before another request
    /// may go as the trial. A trial whose answer never comes, because its
    /// process ended or its outcome was never kept, holds it no longer. None
    /// is taken as a millisecond, so a trial always holds it for a while.
    pub trial: Duration,
}

impl Trip {
    /// Five failures in a row, a pause of half a minute doubling to half an
    /// hour, jittered, and a minute for a trial.
    ///
    /// Five, because a service that fails five different requests in a row
    /// is down rather than unlucky; half a minute, because a restart is
    /// over by then; half an hour, because a service down longer is the
    /// caller's to look into rather than to keep asking; jittered, because
    /// processes that each keep a breaker of their own opened theirs at the
    /// same moment; and a minute, longer than a request is let take.
    pub const STANDARD: Self = Self {
        failures: 5,
        pause: Backoff {
            first: Duration::from_secs(30),
            longest: Duration::from_mins(30),
            jitter: true,
        },
        trial: Duration::from_mins(1),
    };

    /// The longest pause: the pause's longest, or its first where that is
    /// longer, as [`Backoff`] takes them.
    pub(crate) fn longest(&self) -> Duration {
        self.pause.longest.max(self.pause.first)
    }
}

impl Default for Trip {
    fn default() -> Self {
        Self::STANDARD
    }
}
