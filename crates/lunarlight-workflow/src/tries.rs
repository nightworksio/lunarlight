//! How often a step is tried unless it says otherwise, and what a try
//! came to as its record keeps it. Why a try failed is `pace`'s `WorkError`,
//! and whether it is tried again `pace`'s [`Tries`] decide, as they do a
//! queue's message.

use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_pace::{Tries, WorkError};

/// The tries a step is held to unless it says otherwise: five, the second
/// ten seconds after the first and each later one after twice the wait
/// before, up to ten minutes, spread at random; and a wait a failure names
/// taken up to twelve hours.
///
/// Nobody waits for a workflow's step as a request is waited for, so its
/// tries are spread over the minutes a service may take to come back, and
/// a step that still fails after them fails its instance. Twelve hours as
/// a queue's message waits at most, so that a service's `Retry-After` of a
/// year fails the step rather than holding its instance for a year.
/// [`Tries::once`] of it tries a step once, and fails its instance at once
/// where it fails.
pub const STANDARD_TRIES: Tries = Tries::new(
    5,
    Backoff {
        first: Duration::from_secs(10),
        longest: Duration::from_mins(10),
        jitter: true,
    },
    Duration::from_hours(12),
);

/// What a try of a step came to, as its record keeps it.
///
/// It is decided inside the try, before it is recorded, the draw that
/// spreads its wait among it: a run that replays the instance reads the
/// same wait back, as a host with workflows of its own keys a sleep by
/// its length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The work was done, and its value is these bytes.
    Done(Vec<u8>),
    /// The work failed, and is tried again after this wait.
    Again(Duration),
    /// The work failed for good, for this reason.
    Spent(String),
}

/// The first byte of a record of each outcome.
const DONE: u8 = b'd';
const AGAIN: u8 = b'a';
const SPENT: u8 = b's';

impl Outcome {
    /// What comes of a step held to `tries` whose try numbered `attempt`,
    /// the first being 1, failed as `failure` says: tried again after a
    /// wait, the backoff's moved by `draw` where it is jittered, or given
    /// up, as [`Tries::decide`] decides it for a queue's message as well.
    ///
    /// A failure that will never pass is given up whatever its try; one
    /// that may where this try was the last, or where it names a wait
    /// longer than [`Tries::longest_named`].
    pub(crate) fn decided(
        tries: &Tries,
        attempt: u32,
        failure: &WorkError,
        draw: Option<u16>,
    ) -> Self {
        tries
            .decide(attempt, failure, draw)
            .map_or_else(|given_up| Self::Spent(given_up.to_string()), Self::Again)
    }

    /// The outcome as its record keeps it: a byte for its kind, and its
    /// value's bytes, its wait in milliseconds as eight bytes, big-endian,
    /// or its reason.
    pub(crate) fn written(&self) -> Vec<u8> {
        let (kind, rest): (u8, &[u8]) = match self {
            Self::Done(value) => (DONE, value),
            Self::Again(wait) => {
                let millis = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
                return [AGAIN].into_iter().chain(millis.to_be_bytes()).collect();
            }
            Self::Spent(reason) => (SPENT, reason.as_bytes()),
        };
        [kind].into_iter().chain(rest.iter().copied()).collect()
    }

    /// The outcome `record` keeps, or `None` where it keeps none: written
    /// by another program, or damaged.
    pub(crate) fn read(record: &[u8]) -> Option<Self> {
        let (&kind, rest) = record.split_first()?;
        match kind {
            DONE => Some(Self::Done(rest.to_vec())),
            AGAIN => {
                let millis: [u8; 8] = rest.try_into().ok()?;
                Some(Self::Again(Duration::from_millis(u64::from_be_bytes(
                    millis,
                ))))
            }
            SPENT => std::str::from_utf8(rest)
                .ok()
                .map(|reason| Self::Spent(reason.to_owned())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRIES: Tries = Tries {
        attempts: 3,
        backoff: Backoff {
            first: Duration::from_secs(10),
            longest: Duration::from_secs(25),
            jitter: false,
        },
        ..STANDARD_TRIES
    };

    #[test]
    fn a_failure_that_may_pass_waits_the_doubling_wait_until_its_last_try() {
        let failure = WorkError::again("the service is down");
        let waits = [1, 2].map(|attempt| Outcome::decided(&TRIES, attempt, &failure, None));
        let ten = Outcome::Again(Duration::from_secs(10));
        assert_eq!(waits, [ten, Outcome::Again(Duration::from_secs(20))]);
        let last = Outcome::decided(&TRIES, 3, &failure, None);
        let said = "its last try, 3 of 3, failed: the service is down";
        assert_eq!(last, Outcome::Spent(said.to_owned()));
    }

    #[test]
    fn a_wait_a_failure_names_is_waited_unmoved() {
        let failure = WorkError::after("busy", Duration::from_secs(90));
        let decided = Outcome::decided(&TRIES, 1, &failure, Some(0));
        assert_eq!(decided, Outcome::Again(Duration::from_secs(90)));
        assert_eq!(failure.kind(), "after");
        assert!(failure.passes());
    }

    #[test]
    fn a_wait_a_failure_names_past_the_longest_fails_the_step() {
        let year = WorkError::after("busy", Duration::from_hours(24 * 365));
        let said = "it asked to wait 31536000s, longer than the 43200s it may wait: busy";
        assert_eq!(
            Outcome::decided(&TRIES, 1, &year, None),
            Outcome::Spent(said.to_owned())
        );
        let twelve = WorkError::after("busy", Duration::from_hours(12));
        let decided = Outcome::decided(&TRIES, 1, &twelve, None);
        assert_eq!(decided, Outcome::Again(Duration::from_hours(12)));
    }

    #[test]
    fn a_failure_that_never_passes_is_given_up_at_once_with_its_reason() {
        let failure = WorkError::never("the card was refused");
        let decided = Outcome::decided(&TRIES, 1, &failure, None);
        assert_eq!(decided, Outcome::Spent("the card was refused".to_owned()));
        assert_eq!((failure.kind(), failure.passes()), ("never", false));
        assert_eq!(failure.to_string(), failure.reason());
    }

    #[test]
    fn a_jittered_wait_is_spread_by_its_draw() {
        let tries = STANDARD_TRIES;
        let failure = WorkError::again("down");
        assert_eq!(failure.kind(), "again");
        let low = Outcome::decided(&tries, 1, &failure, Some(0));
        let high = Outcome::decided(&tries, 1, &failure, Some(u16::MAX));
        assert_ne!(low, high);
    }

    #[test]
    fn a_step_is_tried_five_times_ten_seconds_apart_at_first_and_ten_minutes_at_most() {
        let steady = Tries {
            backoff: Backoff {
                jitter: false,
                ..STANDARD_TRIES.backoff
            },
            ..STANDARD_TRIES
        };
        let down = WorkError::again("down");
        let waits = [1, 2, 3, 4].map(|attempt| Outcome::decided(&steady, attempt, &down, None));
        let seconds = [10, 20, 40, 80].map(|wait| Outcome::Again(Duration::from_secs(wait)));
        assert_eq!(waits, seconds);
        let fifth = Outcome::decided(&steady, 5, &down, None);
        let said = "its last try, 5 of 5, failed: down";
        assert_eq!(fifth, Outcome::Spent(said.to_owned()));
        let many = Tries {
            attempts: 20,
            ..steady
        };
        let late = Outcome::decided(&many, 10, &down, None);
        assert_eq!(late, Outcome::Again(Duration::from_mins(10)));
        assert_eq!(STANDARD_TRIES.longest_named, Duration::from_hours(12));
        let Tries { backoff, .. } = STANDARD_TRIES;
        assert!(backoff.jitter);
    }

    #[test]
    fn no_tries_is_one_try() {
        let none = Tries {
            attempts: 0,
            ..TRIES
        };
        assert_eq!(
            (none.most(), STANDARD_TRIES.once().most(), TRIES.most()),
            (1, 1, 3)
        );
        let spent = Outcome::decided(&none, 1, &WorkError::again("down"), None);
        assert_eq!(
            spent,
            Outcome::Spent("its last try, 1 of 1, failed: down".to_owned())
        );
    }

    #[test]
    fn a_reason_is_kept_with_every_credential_withheld() {
        let said = "connect failed: postgres://app:hunter2@db/app password=hunter2";
        let failure = WorkError::again(said);
        let reason = failure.reason();
        assert!(!reason.contains("hunter2"), "{reason}");
        assert!(!format!("{failure:?}").contains("hunter2"));
        let kept = format!("its last try, 1 of 1, failed: {reason}");
        assert_eq!(
            Outcome::decided(&STANDARD_TRIES.once(), 1, &failure, None),
            Outcome::Spent(kept)
        );
    }

    #[test]
    fn each_outcome_is_read_back_from_its_record() {
        let outcomes = [
            Outcome::Done(b"value".to_vec()),
            Outcome::Done(Vec::new()),
            Outcome::Again(Duration::from_millis(1500)),
            Outcome::Spent("gone".to_owned()),
        ];
        for outcome in outcomes {
            assert_eq!(Outcome::read(&outcome.written()), Some(outcome));
        }
        let forever = Outcome::Again(Duration::MAX).written();
        assert_eq!(forever.get(1..), Some(&u64::MAX.to_be_bytes()[..]));
    }

    /// A record outlives the version that wrote it, so those of the first
    /// version are never changed here.
    #[test]
    fn a_record_of_the_first_version_is_the_one_this_version_writes() {
        let kept: [(&[u8], Outcome); 3] = [
            (b"dvalue", Outcome::Done(b"value".to_vec())),
            (
                b"a\0\0\0\0\0\0\x05\xdc",
                Outcome::Again(Duration::from_millis(1500)),
            ),
            (b"sgone", Outcome::Spent("gone".to_owned())),
        ];
        for (record, outcome) in kept {
            assert_eq!(outcome.written(), record);
            assert_eq!(Outcome::read(record), Some(outcome));
        }
    }

    #[test]
    fn a_record_of_no_outcome_reads_as_none() {
        for record in [&b""[..], b"x", b"a\x01", b"s\xff"] {
            assert_eq!(Outcome::read(record), None, "{record:?}");
        }
    }
}
