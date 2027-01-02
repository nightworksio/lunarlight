//! Saying how hard something was tried before it was reported.
//!
//! A service that is still starting, a connection reset while its host
//! restarts, a name that resolved a moment late: these fail once and work on
//! the next breath, so whoever asks tries again before it says anything, and
//! reports only what survives. What survived is then worth more than a
//! failure nobody tried again: "it did not answer" and "it did not answer
//! three times" are different claims, and the second is the one worth acting
//! on.
//!
//! [`Retry`] says how often to try and how long to wait in between: each
//! retry waits twice as long as the one before, as `lunarlight-backoff`
//! works a wait out, so a service that is down is asked less and less
//! often. Nothing here waits; the caller does, through whatever timer it
//! has, and hands over how many attempts it made as a number.

use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_said::Message;

use crate::messages;

/// How often to try, and how long to wait in between, before a failure is
/// reported.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_problem::Retry;
///
/// let retry = Retry::default();
/// assert_eq!(retry.again(1, None), Some(Duration::from_millis(200)));
/// assert_eq!(retry.again(2, None), Some(Duration::from_millis(400)));
/// assert_eq!(retry.again(3, None), None);
/// let said = retry.still_failing(3).expect("its attempts are spent");
/// assert_eq!(said.english(), "still failing after 3 attempts");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Retry {
    /// How many times to try in total, the first included.
    pub attempts: u32,
    /// How long each retry waits: its wait after as many failures in a row
    /// as there were retries before it. The waits are worked out by the
    /// attempt, so they and the attempts cannot drift apart.
    pub backoff: Backoff,
}

impl Retry {
    /// How long the first retry waits by default.
    pub const FIRST: Duration = Duration::from_millis(200);

    /// The longest wait by default: 2^53 − 1 milliseconds, the most a
    /// TypeScript number holds exactly, so every language holds a wait to
    /// the same longest.
    pub const LONGEST: Duration = Duration::from_millis(9_007_199_254_740_991);

    /// Three tries, the first retry after [`FIRST`](Self::FIRST), each after
    /// it twice as long, unspread and held to [`LONGEST`](Self::LONGEST).
    pub const DEFAULT: Self = Self {
        attempts: 3,
        backoff: Backoff::new(Self::FIRST, Self::LONGEST),
    };

    /// How long to wait before trying again, where `attempt` is how many
    /// have been made: the backoff's wait after `attempt` failures in a row,
    /// less one, moved by `draw` where it is jittered. Nothing once the
    /// attempts are spent, when the failure is the answer, and before the
    /// first has been made.
    #[must_use]
    pub fn again(&self, attempt: u32, draw: Option<u16>) -> Option<Duration> {
        let retries = attempt.checked_sub(1)?;
        (attempt < self.attempts).then(|| self.backoff.wait(retries, draw))
    }

    /// How a failure that survived `attempts` reads, as [`still_failing`]
    /// words it: nothing where it gave up before its attempts were spent, or
    /// was only ever tried once.
    #[must_use]
    pub fn still_failing(&self, attempts: u32) -> Option<Message<'static>> {
        (attempts >= self.attempts)
            .then_some(attempts)
            .and_then(still_failing)
    }
}

impl Default for Retry {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// How a failure reads that was still there after `attempts` in all, the
/// first among them: a message, so every surface says it the same way, and
/// each in its reader's language.
///
/// Nothing where it was tried once: claiming persistence for something
/// nobody tried again is an overstatement in the other direction.
///
/// ```
/// use lunarlight_problem::still_failing;
///
/// assert_eq!(still_failing(1), None);
/// let said = still_failing(3).expect("it was tried again");
/// assert_eq!(said.english(), "still failing after 3 attempts");
/// ```
#[must_use]
pub fn still_failing(attempts: u32) -> Option<Message<'static>> {
    (attempts >= 2).then(|| messages::tried_still_failing(attempts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retry_waits_twice_as_long_each_time_until_its_attempts_are_spent() {
        let retry = Retry::default();
        assert_eq!(retry, Retry::DEFAULT);
        let waits: Vec<_> = [0, 1, 2, 3]
            .map(|attempt| retry.again(attempt, None))
            .into();
        let millis = |wait: u64| Some(Duration::from_millis(wait));
        assert_eq!(waits, [None, millis(200), millis(400), None]);
        let five = Retry {
            attempts: 5,
            ..Retry::DEFAULT
        };
        assert_eq!(five.again(4, None), millis(1_600));
        let spread = Retry {
            attempts: 4,
            backoff: Backoff::STANDARD,
        };
        assert_eq!(spread.again(2, Some(32_768)), millis(1_500));
        assert_eq!(spread.again(3, None), millis(4_000));
        let longest = Retry {
            attempts: u32::MAX,
            ..Retry::DEFAULT
        };
        assert_eq!(longest.again(u32::MAX - 1, None), Some(Retry::LONGEST));
        assert_eq!(longest.again(31, None), millis(200 << 30));
    }

    #[test]
    fn only_a_failure_that_survived_its_retries_is_said_to_persist() {
        let retry = Retry::default();
        let said: Vec<_> = [1, 2, 3, 4]
            .map(|attempts| retry.still_failing(attempts).map(|said| said.to_string()))
            .into();
        assert_eq!(
            said,
            [
                None,
                None,
                Some("still failing after 3 attempts".to_owned()),
                Some("still failing after 4 attempts".to_owned()),
            ]
        );
        let once = Retry {
            attempts: 1,
            ..Retry::DEFAULT
        };
        assert_eq!(
            once.still_failing(1),
            None,
            "one attempt is never persistence"
        );
        assert_eq!(
            once.still_failing(2),
            Some(messages::tried_still_failing(2_u32))
        );
        assert_eq!(
            Retry {
                attempts: 5,
                ..Retry::DEFAULT
            }
            .still_failing(4),
            None
        );
    }

    #[test]
    fn only_something_tried_again_is_called_persistent() {
        assert_eq!(still_failing(0), None, "nobody tried at all");
        assert_eq!(still_failing(1), None, "nobody tried twice");
        let said = |attempts| still_failing(attempts).map(|said| said.to_string());
        assert_eq!(said(2).as_deref(), Some("still failing after 2 attempts"));
        assert_eq!(
            said(u32::MAX).as_deref(),
            Some("still failing after 4294967295 attempts")
        );
    }
}
