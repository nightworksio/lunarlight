//! How often a step is tried, how long it waits between two tries, and
//! what a try came to as its record keeps it. Why a try failed is
//! `pace`'s `Failure`, which a queue's handler answers as well.

use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_pace::Failure;

/// How many times a step is tried in all, how long it waits before each
/// try after the first, and the longest wait a failure may name.
///
/// The waits are [`backoff`](Self::backoff)'s: its first after the first
/// try, doubled after each, never longer than its longest, and, where it
/// is jittered, spread between half of each and all of it by a draw, so
/// that the instances whose steps failed together come back apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tries {
    /// How many times a step is tried, the first included. Neither 0 nor 1
    /// tries it again.
    pub attempts: u32,
    /// The wait before the second try, doubled before each after it.
    pub backoff: Backoff,
    /// The longest wait a failure may name. A step whose failure names a
    /// longer one fails its instance, as a queue sets its message aside.
    pub longest_named: Duration,
}

impl Tries {
    /// Five tries, the second ten seconds after the first and each later
    /// one after twice the wait before, up to ten minutes, spread at
    /// random; and a wait a failure names taken up to twelve hours.
    ///
    /// Nobody waits for a workflow's step as a request is waited for, so
    /// its tries are spread over the minutes a service may take to come
    /// back, and a step that still fails after them fails its instance.
    /// Twelve hours as a queue's message waits at most, so that a
    /// service's `Retry-After` of a year fails the step rather than
    /// holding its instance for a year.
    pub const STANDARD: Self = Self {
        attempts: 5,
        backoff: Backoff {
            first: Duration::from_secs(10),
            longest: Duration::from_mins(10),
            jitter: true,
        },
        longest_named: Duration::from_hours(12),
    };

    /// One try: a step that fails fails its instance at once.
    pub const ONCE: Self = Self {
        attempts: 1,
        ..Self::STANDARD
    };

    /// How often a run comes back to what it could not read before its
    /// instance fails, as [`Workflows::unread`](crate::Workflows::unread)
    /// says: ten passes, the second a minute after the first and each later
    /// one after twice the wait before, up to an hour, so some four hours in
    /// all.
    ///
    /// Four hours, because a version is rolled out step by step over about as
    /// long, and what the version before cannot read is read by the new one. The
    /// waits are not spread, as a host that knows a sleep by its length is to
    /// find the same one on every run.
    pub const UNREAD: Self = Self {
        attempts: 10,
        backoff: Backoff {
            first: Duration::from_mins(1),
            longest: Duration::from_hours(1),
            jitter: false,
        },
        ..Self::STANDARD
    };

    /// The tries in all, 1 where [`attempts`](Self::attempts) says 0.
    #[must_use]
    pub const fn most(&self) -> u32 {
        if self.attempts == 0 { 1 } else { self.attempts }
    }

    /// What comes of a step whose try numbered `attempt`, the first being
    /// 1, failed as `failure` says: tried again after a wait, the
    /// backoff's moved by `draw` where it is jittered, or given up, as
    /// `pace` decides it for a queue's message as well.
    ///
    /// A failure that will never pass is given up whatever its try; one
    /// that may where this try was the last, or where it names a wait
    /// longer than [`longest_named`](Self::longest_named).
    pub(crate) fn decide(&self, attempt: u32, failure: &Failure, draw: Option<u16>) -> Outcome {
        failure
            .decide(
                attempt,
                self.most(),
                &self.backoff,
                self.longest_named,
                draw,
            )
            .map_or_else(
                |given_up| Outcome::Spent(given_up.said().to_owned()),
                Outcome::Again,
            )
    }
}

impl Default for Tries {
    fn default() -> Self {
        Self::STANDARD
    }
}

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
        ..Tries::STANDARD
    };

    #[test]
    fn a_failure_that_may_pass_waits_the_doubling_wait_until_its_last_try() {
        let failure = Failure::again("the service is down");
        let waits = [1, 2].map(|attempt| TRIES.decide(attempt, &failure, None));
        let ten = Outcome::Again(Duration::from_secs(10));
        assert_eq!(waits, [ten, Outcome::Again(Duration::from_secs(20))]);
        let last = TRIES.decide(3, &failure, None);
        let said = "its last try, 3 of 3, failed: the service is down";
        assert_eq!(last, Outcome::Spent(said.to_owned()));
    }

    #[test]
    fn what_cannot_be_read_is_come_back_to_for_four_hours() {
        let unread = Tries::UNREAD;
        let waits = (0..unread.most() - 1).map(|before| unread.backoff.wait(before, None));
        assert_eq!(waits.sum::<Duration>(), Duration::from_mins(243));
        assert!(!unread.backoff.jitter);
    }

    #[test]
    fn a_wait_a_failure_names_is_waited_unmoved() {
        let failure = Failure::after("busy", Duration::from_secs(90));
        let decided = TRIES.decide(1, &failure, Some(0));
        assert_eq!(decided, Outcome::Again(Duration::from_secs(90)));
        assert_eq!(failure.kind(), "after");
        assert!(failure.passes());
    }

    #[test]
    fn a_wait_a_failure_names_past_the_longest_fails_the_step() {
        let year = Failure::after("busy", Duration::from_hours(24 * 365));
        let said = "it asked to wait 31536000s, longer than the 43200s it may wait: busy";
        assert_eq!(
            TRIES.decide(1, &year, None),
            Outcome::Spent(said.to_owned())
        );
        let twelve = Failure::after("busy", Duration::from_hours(12));
        let decided = TRIES.decide(1, &twelve, None);
        assert_eq!(decided, Outcome::Again(Duration::from_hours(12)));
    }

    #[test]
    fn a_failure_that_never_passes_is_given_up_at_once_with_its_reason() {
        let failure = Failure::never("the card was refused");
        let decided = TRIES.decide(1, &failure, None);
        assert_eq!(decided, Outcome::Spent("the card was refused".to_owned()));
        assert_eq!((failure.kind(), failure.passes()), ("never", false));
        assert_eq!(failure.to_string(), failure.reason());
    }

    #[test]
    fn a_jittered_wait_is_spread_by_its_draw() {
        let tries = Tries::STANDARD;
        let failure = Failure::again("down");
        assert_eq!(failure.kind(), "again");
        let low = tries.decide(1, &failure, Some(0));
        let high = tries.decide(1, &failure, Some(u16::MAX));
        assert_ne!(low, high);
        assert_eq!(Tries::default(), Tries::STANDARD);
    }

    #[test]
    fn no_tries_is_one_try() {
        let none = Tries {
            attempts: 0,
            ..TRIES
        };
        assert_eq!((none.most(), Tries::ONCE.most(), TRIES.most()), (1, 1, 3));
        let spent = none.decide(1, &Failure::again("down"), None);
        assert_eq!(
            spent,
            Outcome::Spent("its last try, 1 of 1, failed: down".to_owned())
        );
    }

    #[test]
    fn a_reason_is_kept_with_every_credential_withheld() {
        let said = "connect failed: postgres://app:hunter2@db/app password=hunter2";
        let failure = Failure::again(said);
        let reason = failure.reason();
        assert!(!reason.contains("hunter2"), "{reason}");
        assert!(!format!("{failure:?}").contains("hunter2"));
        let kept = format!("its last try, 1 of 1, failed: {reason}");
        assert_eq!(Tries::ONCE.decide(1, &failure, None), Outcome::Spent(kept));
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
