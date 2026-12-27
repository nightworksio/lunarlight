//! How often a message is tried, how long it waits between tries, and what
//! a failure comes to.

use std::fmt;
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_pace::{Failure, GivenUpKind};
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

    /// Why a message is set aside before its try numbered `attempt`, where
    /// that is past the last: the try before it was the last, and stopped
    /// without an answer, as [`AsideKind::Lapsed`] says.
    #[must_use]
    pub fn lapsed(&self, attempt: u32) -> Option<Aside> {
        let most = self.most();
        (attempt > most).then(|| {
            let said = format!("its last try, {most} of {most}, stopped without an answer");
            Aside::new(AsideKind::Lapsed, said)
        })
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
        let decided = failure.decide(
            attempt,
            self.most(),
            &self.backoff,
            self.longest_named,
            draw,
        );
        match decided {
            Ok(after) => Verdict::Again { after },
            Err(given_up) => {
                let kind = match given_up.kind() {
                    GivenUpKind::Refused => AsideKind::Refused,
                    GivenUpKind::TooLong => AsideKind::TooLong,
                    // A try given up for a reason `pace` has no kind of
                    // here is set aside as a try spent.
                    _ => AsideKind::Spent,
                };
                Verdict::Aside(Aside::new(kind, given_up))
            }
        }
    }
}

impl Default for Tries {
    fn default() -> Self {
        Self::STANDARD
    }
}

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
    /// It is an event of a type its queue does not take, on its last try as
    /// on each before: another system's, or one a later version of the
    /// application sends.
    Unknown,
    /// Its last try stopped without an answer: whatever handled it
    /// stopped half way, and a try after the last is not made.
    Lapsed,
}

impl AsideKind {
    /// Every kind, in the order of their names.
    pub const ALL: [Self; 6] = [
        Self::Lapsed,
        Self::Refused,
        Self::Spent,
        Self::TooLong,
        Self::Unknown,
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
            Self::Unknown => "unknown",
            Self::Lapsed => "lapsed",
        }
    }
}

lunarlight_named::named!(AsideKind);

/// The most characters kept of why a message was set aside, or of what a
/// queue said as it refused one: a kibibyte or two of a failure's own words
/// tells an operator what happened, and a handler that fails with the whole
/// answer of a service would have it stored for each message.
///
/// The cut is made once the credentials are withheld, and what it leaves is
/// withheld again, which may make it a few characters longer.
pub const MOST_REASON_CHARS: usize = 2048;

/// `said`, with every credential withheld and no more than is kept of it.
pub(crate) fn kept(said: impl fmt::Display) -> Quoted {
    Quoted::excerpt(&said.to_string(), MOST_REASON_CHARS)
}

/// Why a message was set aside: its kind, and the reason it was given,
/// with every credential in it withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aside {
    kind: AsideKind,
    reason: Quoted,
}

impl Aside {
    /// A message set aside as `kind` says, for `reason`, of which
    /// [`MOST_REASON_CHARS`] are kept.
    #[must_use]
    pub fn new(kind: AsideKind, reason: impl fmt::Display) -> Self {
        Self {
            kind,
            reason: kept(reason),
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
