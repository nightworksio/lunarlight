//! How often a message is tried, how long it waits between tries, and what
//! a failure comes to.

use std::fmt;
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_http::{HttpError, Response};
use lunarlight_pace::{Decision, Hint, Retry, Wait};
use lunarlight_secret::withheld::Quoted;

/// How many times a message is tried in all, how long it waits before
/// each try after the first, and the longest wait a failure may name.
///
/// The waits are [`backoff`](Self::backoff)'s: its first after the first
/// try, doubled after each, never longer than its longest, and, where it
/// is jittered, spread between half of each and all of it by a draw, so
/// that messages that failed together come back apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tries {
    /// How many times a message is tried, the first included, as
    /// `lunarlight-pace` counts a request's attempts. Neither 0 nor 1 tries
    /// it again.
    pub attempts: u32,
    /// The wait before the second try, doubled before each after it.
    pub backoff: Backoff,
    /// The longest wait a failure may name. One that names a longer wait
    /// is set aside, as [`AsideKind::TooLong`] says.
    pub longest_named: Duration,
}

impl Tries {
    /// Five tries, the second half a minute after the first and each
    /// later one after twice the wait before, spread at random; and a wait
    /// a failure names taken up to twelve hours.
    ///
    /// Five, half a minute apart at first, because nobody is waiting for a
    /// queue's work: its tries can be spread over the seven minutes and a
    /// half a service may take to come back from a deploy or a restart,
    /// where the three quick tries of a request cannot. Twelve hours
    /// because that is the longest Workers Queues hold a message back and
    /// the longest SQS keeps one out of sight.
    pub const STANDARD: Self = Self {
        attempts: 5,
        backoff: Backoff {
            first: Duration::from_secs(30),
            longest: Duration::from_mins(15),
            jitter: true,
        },
        longest_named: Duration::from_hours(12),
    };

    /// One try: a message that fails is set aside at once.
    pub const ONCE: Self = Self {
        attempts: 1,
        ..Self::STANDARD
    };

    /// The tries in all, 1 where [`attempts`](Self::attempts) says 0.
    #[must_use]
    pub const fn most(&self) -> u32 {
        if self.attempts == 0 { 1 } else { self.attempts }
    }

    /// What comes of a message whose try numbered `attempt`, the first
    /// being 1, failed as `failure` says: tried again after a wait, the
    /// backoff's moved by `draw` where it is jittered, or set aside.
    ///
    /// A failure that will never pass is set aside whatever its try; one
    /// that may is set aside where this try was its last, and one that
    /// names a wait longer than [`longest_named`](Self::longest_named)
    /// where it was not.
    #[must_use]
    pub fn decide(&self, attempt: u32, failure: &Failure, draw: Option<u16>) -> Verdict {
        let reason = &failure.reason;
        if failure.again == Again::Never {
            return Verdict::Aside(Aside::new(AsideKind::Refused, reason.as_str()));
        }
        if attempt >= self.most() {
            let said = format!(
                "its last try, {attempt} of {}, failed: {reason}",
                self.most()
            );
            return Verdict::Aside(Aside::new(AsideKind::Spent, said));
        }
        match failure.again {
            Again::After(after) if after > self.longest_named => {
                let said = format!(
                    "it asked to wait {}s, longer than the {}s its queue waits: {reason}",
                    after.as_secs(),
                    self.longest_named.as_secs()
                );
                Verdict::Aside(Aside::new(AsideKind::TooLong, said))
            }
            Again::After(after) => Verdict::Again { after },
            // A try numbered from 1 is the failure numbered from 0 that
            // the backoff counts: the first waits its first wait.
            Again::Backoff | Again::Never => Verdict::Again {
                after: self.backoff.wait(attempt.saturating_sub(1), draw),
            },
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
    /// After the queue's own wait.
    Backoff,
    /// After the wait the failure names, unmoved.
    After(Duration),
    /// Never: trying again would fail again.
    Never,
}

/// Why a handler did not do the work of a message, and whether trying
/// again may.
///
/// Its reason is kept with a message set aside and shown where it is, so
/// every credential in it is withheld when it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    reason: Quoted,
    again: Again,
}

impl Failure {
    /// A failure that may pass, such as a service that did not answer:
    /// the message is tried again after its queue's wait.
    #[must_use]
    pub fn again(reason: impl fmt::Display) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::Backoff,
        }
    }

    /// A failure that names its wait, as a service's `Retry-After` does:
    /// the message is tried again after `after`, unmoved, where its queue
    /// waits that long.
    #[must_use]
    pub fn after(reason: impl fmt::Display, after: Duration) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::After(after),
        }
    }

    /// A failure that will never pass, such as a message about something
    /// that is gone, or a service that refused it: the message is set
    /// aside at once, as trying again would only fail again.
    #[must_use]
    pub fn never(reason: impl fmt::Display) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::Never,
        }
    }

    /// A failure as `lunarlight-pace` would decide it, for a handler whose
    /// work was a request that `answer` came of: whether the request would
    /// be sent again, by `retry`'s rules and with a wait its body names
    /// read through `hints`.
    ///
    /// A failure of the server's own, a rate limit and a connection that
    /// broke off may pass: one that names its wait is tried again after
    /// it, and one that does not after the queue's own wait. A request the
    /// service refused, or that timed out where `retry` does not send such
    /// a one again, will never pass.
    ///
    /// Only what the answer says of itself is asked of `retry`: whether
    /// its tries are spent, and how long a wait may be, are the queue's to
    /// say, so its attempts and its longest wait are not read.
    #[must_use]
    pub fn answered(
        reason: impl fmt::Display,
        answer: &Result<Response, HttpError>,
        retry: &Retry,
        hints: &[Hint],
    ) -> Self {
        // Two attempts, asked of the first, so that the answer alone says
        // whether a second is sent; and no longest wait, so that a wait the
        // answer names is handed on whatever it is.
        let asked = Retry {
            attempts: 2,
            longest: Duration::MAX,
            ..*retry
        };
        let again = match asked.decide(0, answer, hints) {
            Some(Wait::Named(after)) => Again::After(after),
            Some(Wait::Chosen { .. }) => Again::Backoff,
            None => Again::Never,
        };
        Self {
            reason: Quoted::new(reason),
            again,
        }
    }

    /// Its kind, in `snake_case`, named as the constructor that makes it:
    /// `again` where it passes after the queue's wait, `after` where it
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

    /// The wait it names, where it names one.
    #[must_use]
    pub const fn named(&self) -> Option<Duration> {
        match self.again {
            Again::After(after) => Some(after),
            Again::Backoff | Again::Never => None,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.reason.fmt(f)
    }
}

impl std::error::Error for Failure {}

/// What a host does with a message once it was delivered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Its work is done, or was done before: it is let go of.
    Done,
    /// It is delivered again after `after`.
    Again {
        /// How long it is held back first.
        after: Duration,
    },
    /// It is set aside, for the reason the [`Aside`] gives, and delivered
    /// no more.
    Aside(Aside),
}

impl Verdict {
    /// The verdict's name, in `snake_case`: `done`, `again` or `aside`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Again { .. } => "again",
            Self::Aside(_) => "aside",
        }
    }
}

/// Why a message was set aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AsideKind {
    /// Its handler said it will never pass.
    Refused,
    /// Its last try failed.
    Spent,
    /// It asked to wait longer than its queue waits.
    TooLong,
    /// It is not a message its queue takes.
    Unreadable,
    /// Its last try stopped without an answer: whatever handled it
    /// stopped half way, and a try after the last is not made.
    Lapsed,
}

impl AsideKind {
    /// Every kind, in the order of their names.
    pub const ALL: [Self; 5] = [
        Self::Lapsed,
        Self::Refused,
        Self::Spent,
        Self::TooLong,
        Self::Unreadable,
    ];

    /// The kind's name, in `snake_case`: the word a dead letter keeps.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Spent => "spent",
            Self::TooLong => "too_long",
            Self::Unreadable => "unreadable",
            Self::Lapsed => "lapsed",
        }
    }

    /// The kind whose name is `name`, where there is one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// Why a message was set aside: its kind, and the reason it was given,
/// with every credential in it withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aside {
    kind: AsideKind,
    reason: Quoted,
}

impl Aside {
    /// A message set aside as `kind` says, for `reason`.
    #[must_use]
    pub fn new(kind: AsideKind, reason: impl fmt::Display) -> Self {
        Self {
            kind,
            reason: Quoted::new(reason),
        }
    }

    /// Why, as one of a few kinds.
    #[must_use]
    pub const fn kind(&self) -> AsideKind {
        self.kind
    }

    /// Why, in words.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.reason.as_str()
    }
}

impl fmt::Display for Aside {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind.name(), self.reason)
    }
}

#[cfg(test)]
mod tests;
