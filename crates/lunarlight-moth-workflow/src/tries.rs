//! How often a step is tried, how long it waits between two tries, why a
//! try failed, and what a try came to as its record keeps it.

use std::fmt;
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_secret::withheld::Quoted;

/// How many times a step is tried in all, and how long it waits before
/// each try after the first.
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
}

impl Tries {
    /// Five tries, the second ten seconds after the first and each later
    /// one after twice the wait before, up to ten minutes, spread at
    /// random.
    ///
    /// Nobody waits for a workflow's step as a request is waited for, so
    /// its tries are spread over the minutes a service may take to come
    /// back, and a step that still fails after them fails its instance.
    pub const STANDARD: Self = Self {
        attempts: 5,
        backoff: Backoff {
            first: Duration::from_secs(10),
            longest: Duration::from_mins(10),
            jitter: true,
        },
    };

    /// One try: a step that fails fails its instance at once.
    pub const ONCE: Self = Self {
        attempts: 1,
        ..Self::STANDARD
    };

    /// The tries in all, 1 where [`attempts`](Self::attempts) says 0.
    #[must_use]
    pub const fn most(&self) -> u32 {
        if self.attempts == 0 { 1 } else { self.attempts }
    }

    /// What comes of a step whose try numbered `attempt`, the first being
    /// 1, failed as `failure` says: tried again after a wait, the
    /// backoff's moved by `draw` where it is jittered, or given up.
    ///
    /// A failure that will never pass is given up whatever its try, and
    /// one that may where this try was the last.
    pub(crate) fn decide(&self, attempt: u32, failure: &Failure, draw: Option<u16>) -> Outcome {
        let reason = &failure.reason;
        if failure.again == Again::Never {
            return Outcome::Spent(reason.as_str().to_owned());
        }
        if attempt >= self.most() {
            let most = self.most();
            return Outcome::Spent(format!(
                "its last try, {attempt} of {most}, failed: {reason}"
            ));
        }
        match failure.again {
            Again::After(after) => Outcome::Again(after),
            // A try numbered from 1 is the failure numbered from 0 that the
            // backoff counts: the first waits its first wait.
            Again::Backoff | Again::Never => {
                Outcome::Again(self.backoff.wait(attempt.saturating_sub(1), draw))
            }
        }
    }
}

impl Default for Tries {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// Whether a failure may pass, and after how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Again {
    /// After the step's own wait.
    Backoff,
    /// After the wait the failure names, unmoved.
    After(Duration),
    /// Never: trying again would fail again.
    Never,
}

/// Why a step's work was not done, and whether trying again may do it.
///
/// Its reason is kept with an instance that failed and shown where it is,
/// so every credential in it is withheld when it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    reason: Quoted,
    again: Again,
}

impl Failure {
    /// A failure that may pass, such as a service that did not answer: the
    /// step is tried again after its wait.
    #[must_use]
    pub fn again(reason: impl fmt::Display) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::Backoff,
        }
    }

    /// A failure that names its wait, as a service's `Retry-After` does:
    /// the step is tried again after `after`, unmoved.
    #[must_use]
    pub fn after(reason: impl fmt::Display, after: Duration) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::After(after),
        }
    }

    /// A failure that will never pass, such as a service that refused what
    /// it was asked: the step is not tried again, and its instance fails.
    #[must_use]
    pub fn never(reason: impl fmt::Display) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::Never,
        }
    }

    /// Its kind, in `snake_case`, named as the constructor that makes it:
    /// `again` where it passes after the step's wait, `after` where it
    /// names its own, and `never` where it will never pass.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self.again {
            Again::Backoff => "again",
            Again::After(_) => "after",
            Again::Never => "never",
        }
    }

    /// Why the work was not done, with every credential in it withheld.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.reason.as_str()
    }

    /// Whether trying again may do it.
    #[must_use]
    pub fn passes(&self) -> bool {
        self.again != Again::Never
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.reason.fmt(f)
    }
}

impl std::error::Error for Failure {}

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
    fn a_wait_a_failure_names_is_waited_unmoved() {
        let failure = Failure::after("busy", Duration::from_secs(90));
        let decided = TRIES.decide(1, &failure, Some(0));
        assert_eq!(decided, Outcome::Again(Duration::from_secs(90)));
        assert_eq!(failure.kind(), "after");
        assert!(failure.passes());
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
        assert!(
            !failure.reason().contains("hunter2"),
            "{}",
            failure.reason()
        );
        assert!(!format!("{failure:?}").contains("hunter2"));
        let Outcome::Spent(kept) = Tries::ONCE.decide(1, &failure, None) else {
            panic!("one try is spent at once");
        };
        assert!(!kept.contains("hunter2"), "{kept}");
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

    #[test]
    fn a_record_of_no_outcome_reads_as_none() {
        for record in [&b""[..], b"x", b"a\x01", b"s\xff"] {
            assert_eq!(Outcome::read(record), None, "{record:?}");
        }
    }
}
