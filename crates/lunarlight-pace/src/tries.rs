//! How often a piece of work is tried, how long it waits between two
//! tries, and whether a failure has it tried again: the one rule a queue's
//! message and a workflow's step are each tried by.

use std::time::Duration;

use lunarlight_backoff::Backoff;

use crate::failure::{GivenUp, GivenUpKind, WorkError};
use crate::messages;

/// How many times a piece of work is tried in all, how long it waits
/// before each try after the first, and the longest wait a failure may
/// name.
///
/// The waits are [`backoff`](Self::backoff)'s: its first after the first
/// try, doubled after each, never longer than its longest, and, where it
/// is jittered, spread between half of each and all of it by a draw, so
/// that pieces of work that failed together come back apart.
///
/// It has no standard of its own: what tries work says how many times and
/// how far apart, as a queue's message may be spread over minutes where a
/// workflow's step is waited for, and names its own as a constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tries {
    /// How many times the work is tried, the first included, as a
    /// [`Retry`](crate::Retry) counts a request's attempts. Neither 0 nor
    /// 1 tries it again.
    pub attempts: u32,
    /// The wait before the second try, doubled before each after it.
    pub backoff: Backoff,
    /// The longest wait a failure may name. Work whose failure names a
    /// longer one is given up, as [`GivenUpKind::TooLong`] says.
    pub longest_named: Duration,
}

impl Tries {
    /// Work tried `attempts` times, waiting `backoff`'s waits, and a wait a
    /// failure names taken up to `longest_named`.
    #[must_use]
    pub const fn new(attempts: u32, backoff: Backoff, longest_named: Duration) -> Self {
        Self {
            attempts,
            backoff,
            longest_named,
        }
    }

    /// These tries cut to one: work that fails is given up at once.
    #[must_use]
    pub const fn once(self) -> Self {
        Self {
            attempts: 1,
            ..self
        }
    }

    /// The tries in all, 1 where [`attempts`](Self::attempts) says 0.
    #[must_use]
    pub const fn most(&self) -> u32 {
        if self.attempts == 0 { 1 } else { self.attempts }
    }

    /// How long the work waits before it is tried again, where its try
    /// numbered `attempt`, the first being 1, failed as `failure` says: the
    /// wait the failure names, or the backoff's, moved by `draw` where it
    /// is jittered.
    ///
    /// # Errors
    ///
    /// [`GivenUp`] where the work is tried no more: the failure will never
    /// pass, whatever the try; this try was the last; or the failure names
    /// a wait longer than [`longest_named`](Self::longest_named), which is
    /// not waited, as a service's `Retry-After` of a year is no wait at all.
    pub fn decide(
        &self,
        attempt: u32,
        failure: &WorkError,
        draw: Option<u16>,
    ) -> Result<Duration, GivenUp> {
        let reason = failure.reason();
        if !failure.passes() {
            return Err(GivenUp::new(
                GivenUpKind::Refused,
                messages::work_failed(reason),
            ));
        }
        let most = self.most();
        if attempt >= most {
            let said = messages::work_spent(attempt, most, reason);
            return Err(GivenUp::new(GivenUpKind::Spent, said));
        }
        match failure.named() {
            Some(after) if after > self.longest_named => {
                let (asked, most) = (after.as_secs(), self.longest_named.as_secs());
                let said = if most == 0 || asked == most {
                    // Whole seconds would say the two are alike, or that no
                    // wait is taken. The one is rounded up and the other
                    // down, so the one is always said to be longer.
                    let held = |millis: u128| u64::try_from(millis).unwrap_or(u64::MAX);
                    messages::work_too_long_millis(
                        held(after.as_nanos().div_ceil(1_000_000)),
                        held(self.longest_named.as_millis()),
                        reason,
                    )
                } else {
                    messages::work_too_long(asked, most, reason)
                };
                Err(GivenUp::new(GivenUpKind::TooLong, said))
            }
            Some(after) => Ok(after),
            // A try numbered from 1 is the failure numbered from 0 that the
            // backoff counts: the first waits its first wait.
            None => Ok(self.backoff.wait(attempt.saturating_sub(1), draw)),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    const TRIES: Tries = Tries::new(
        3,
        Backoff {
            first: Duration::from_secs(30),
            longest: Duration::from_mins(15),
            jitter: false,
        },
        Duration::from_hours(12),
    );

    #[test]
    fn a_failure_that_may_pass_waits_its_backoff_or_the_wait_it_names() {
        let down = WorkError::again("down");
        assert_eq!(TRIES.decide(1, &down, None), Ok(30 * SECOND));
        assert_eq!(TRIES.decide(2, &down, None), Ok(60 * SECOND));
        let jittered = Tries {
            backoff: Backoff {
                jitter: true,
                ..TRIES.backoff
            },
            longest_named: Duration::MAX,
            ..TRIES
        };
        assert_eq!(jittered.decide(1, &down, Some(0)), Ok(15 * SECOND));
        let busy = WorkError::after("busy", Duration::from_hours(12));
        assert_eq!(TRIES.decide(1, &busy, None), Ok(Duration::from_hours(12)));
    }

    #[test]
    fn work_is_given_up_where_it_never_passes_its_tries_are_spent_or_it_asks_too_long() {
        let gone = TRIES
            .decide(1, &WorkError::never("gone"), None)
            .unwrap_err();
        assert_eq!(
            (gone.kind(), gone.to_string().as_str()),
            (GivenUpKind::Refused, "gone")
        );
        assert_eq!(gone.said().id(), "pace.work.failed");
        let spent = TRIES
            .decide(3, &WorkError::again("down"), None)
            .unwrap_err();
        assert_eq!(spent.kind(), GivenUpKind::Spent);
        assert_eq!(spent.to_string(), "its last try, 3 of 3, failed: down");
        assert_eq!(
            spent.said().json(),
            r#"{"id":"pace.work.spent","arguments":{"attempt":3,"most":3,"reason":null}}"#
        );
        let year = WorkError::after("busy", Duration::from_hours(24 * 365));
        let too_long = TRIES.decide(1, &year, None).unwrap_err();
        assert_eq!(too_long.kind(), GivenUpKind::TooLong);
        assert_eq!(
            too_long.to_string(),
            "it asked to wait 31536000s, longer than the 43200s it may wait: busy"
        );
        // The reason may quote what the work was of.
        assert_eq!(
            too_long.said().json(),
            r#"{"id":"pace.work.too_long","arguments":{"after":31536000,"longest":43200,"reason":null}}"#
        );
    }

    #[test]
    fn a_wait_whole_seconds_say_nothing_of_is_said_in_milliseconds() {
        let said = |after: Duration, longest_named: Duration| {
            let tries = Tries {
                longest_named,
                ..TRIES
            };
            let given_up = tries.decide(1, &WorkError::after("busy", after), None);
            given_up.unwrap_err().to_string()
        };
        let millis = Duration::from_millis;
        for (after, longest, expected) in [
            (millis(900), millis(500), ("900ms", "500ms")),
            (millis(2_900), millis(999), ("2900ms", "999ms")),
            (millis(1_400), millis(1_200), ("1400ms", "1200ms")),
            (SECOND, Duration::ZERO, ("1000ms", "0ms")),
            (
                Duration::from_nanos(1_001),
                Duration::from_nanos(1_000),
                ("1ms", "0ms"),
            ),
            (millis(2_000), millis(1_999), ("2s", "1s")),
            (
                Duration::MAX,
                Duration::MAX.saturating_sub(Duration::from_nanos(1)),
                ("18446744073709551615ms", "18446744073709551615ms"),
            ),
        ] {
            let (asked, most) = expected;
            assert_eq!(
                said(after, longest),
                format!("it asked to wait {asked}, longer than the {most} it may wait: busy")
            );
        }
        let short = Tries {
            longest_named: millis(500),
            ..TRIES
        };
        let busy = WorkError::after("busy", millis(900));
        assert_eq!(
            short.decide(1, &busy, None).unwrap_err().said().json(),
            r#"{"id":"pace.work.too_long_millis","arguments":{"after":900,"longest":500,"reason":null}}"#
        );
    }

    #[test]
    fn a_failure_that_never_passes_is_given_up_whatever_its_try() {
        let gone = WorkError::never("gone");
        for attempt in [1, 2, 3, 4] {
            let given_up = TRIES.decide(attempt, &gone, None).unwrap_err();
            assert_eq!(given_up.kind(), GivenUpKind::Refused, "{attempt}");
        }
    }

    #[test]
    fn a_try_past_the_last_is_spent_too() {
        let spent = TRIES
            .decide(4, &WorkError::again("down"), None)
            .unwrap_err();
        assert_eq!(spent.to_string(), "its last try, 4 of 3, failed: down");
        let named = Tries {
            attempts: 4,
            longest_named: Duration::ZERO,
            ..TRIES
        };
        let past = named.decide(5, &WorkError::again("down"), None);
        assert_eq!(
            past.unwrap_err().to_string(),
            "its last try, 5 of 4, failed: down"
        );
    }

    #[test]
    fn no_tries_is_one_try_and_once_is_one_try_of_the_same() {
        let none = Tries {
            attempts: 0,
            ..TRIES
        };
        assert_eq!((none.most(), TRIES.once().most(), TRIES.most()), (1, 1, 3));
        let spent = none.decide(1, &WorkError::again("down"), None).unwrap_err();
        assert_eq!(spent.to_string(), "its last try, 1 of 1, failed: down");
        let once = TRIES.once();
        assert_eq!(once.attempts, 1);
        assert_eq!(
            (once.backoff, once.longest_named),
            (TRIES.backoff, TRIES.longest_named)
        );
    }

    #[test]
    fn a_reason_is_kept_with_every_credential_withheld() {
        let said = "connect failed: postgres://app:hunter2@db/app password=hunter2";
        let spent = TRIES
            .once()
            .decide(1, &WorkError::again(said), None)
            .unwrap_err();
        assert!(!spent.to_string().contains("hunter2"), "{spent}");
    }
}
