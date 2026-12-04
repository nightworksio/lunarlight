//! Trying again before saying anything.
//!
//! A service that is still starting, a connection reset while its host
//! restarts, a name that resolved a moment late: these fail once and work on
//! the next breath. Reporting them is worse than useless. It teaches a reader
//! that the tool cries wolf, and it buries the failures that are real
//! underneath the ones that were not.
//!
//! So a failure that might be a blip is tried again, and only what survives is
//! reported, with how many times it was tried: "it did not answer" and "it did
//! not answer three times over a second" are different claims, and the second
//! is the one worth acting on.

use std::time::Duration;

/// How often to try, and how long to wait in between.
///
/// Nothing here waits. The caller does, through whatever timer it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retry {
    /// How many times to try in total, the first included.
    pub attempts: u32,
    /// How long the first retry waits. Each one after it waits that much
    /// longer than the one before.
    ///
    /// Linear rather than doubling, and derived from the attempt rather than
    /// listed, so the waits and the attempts cannot drift into a gap where
    /// one more attempt quietly buys no extra try.
    pub wait: Duration,
}

impl Retry {
    /// Three attempts inside a second, then the truth.
    ///
    /// Three is the smallest number that can tell a blip from a pattern: one
    /// is no evidence, two could be coincidence, and by the third the answer
    /// is the same answer. Short, because a check that a person is watching
    /// must stay responsive, and something that needs longer than this to
    /// come up is not a blip.
    pub const STANDARD: Self = Self {
        attempts: 3,
        wait: Duration::from_millis(200),
    };

    /// How long to wait before trying again, where `attempt` is how many have
    /// been made. Nothing once the attempts are spent, when the failure is
    /// the answer, and nothing before the first has been made.
    #[must_use]
    pub fn again(self, attempt: u32) -> Option<Duration> {
        (1..self.attempts)
            .contains(&attempt)
            .then(|| self.wait.saturating_mul(attempt))
    }

    /// How a failure that survived `attempts` reads, so every surface says it
    /// the same way.
    ///
    /// Nothing where it gave up before the attempts were spent, or was only
    /// ever tried once: claiming persistence for something nobody tried again
    /// is an overstatement in the other direction.
    #[must_use]
    pub fn said(self, attempts: u32) -> Option<String> {
        (attempts >= self.attempts.max(2))
            .then(|| format!("still failing after {attempts} attempts"))
    }
}

impl Default for Retry {
    fn default() -> Self {
        Self::STANDARD
    }
}

#[cfg(test)]
mod tests;
