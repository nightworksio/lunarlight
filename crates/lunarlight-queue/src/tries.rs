//! How often a message is tried unless its queue says otherwise, and what a
//! failure comes to: `pace`'s [`Tries`] decide it, as they do a workflow's
//! step.

use std::fmt;
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_pace::{GivenUpKind, Tries, WorkError};
use lunarlight_withheld::Quoted;

/// The tries a queue holds a message to unless it says otherwise: five,
/// the second half a minute after the first and each later one after twice
/// the wait before, up to a quarter of an hour, spread at random; and a
/// wait a failure names taken up to twelve hours.
///
/// Five, half a minute apart at first, because nobody is waiting for a
/// queue's work: its tries can be spread over the seven minutes and a
/// half a service may take to come back from a deploy or a restart,
/// where the three quick tries of a request cannot. Twelve hours because
/// that is the longest Workers Queues hold a message back and the longest
/// SQS keeps one out of sight. [`Tries::once`] of it tries a message once,
/// and sets it aside at once where it fails.
pub const STANDARD_TRIES: Tries = Tries::new(
    5,
    Backoff {
        first: Duration::from_secs(30),
        longest: Duration::from_mins(15),
        jitter: true,
    },
    Duration::from_hours(12),
);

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
    /// What comes of a message whose try numbered `attempt`, the first
    /// being 1, failed as `failure` says, held to `tries`: tried again
    /// after a wait, the backoff's moved by `draw` where it is jittered, or
    /// set aside.
    ///
    /// A failure that will never pass is set aside whatever its try; one
    /// that may is set aside where this try was its last, and one that
    /// names a wait longer than [`Tries::longest_named`] where it was not,
    /// as [`Tries::decide`] decides it.
    #[must_use]
    pub fn decided(tries: &Tries, attempt: u32, failure: &WorkError, draw: Option<u16>) -> Self {
        match tries.decide(attempt, failure, draw) {
            Ok(after) => Self::Again { after },
            Err(given_up) => {
                let kind = match given_up.kind() {
                    GivenUpKind::Refused => AsideKind::Refused,
                    GivenUpKind::TooLong => AsideKind::TooLong,
                    // A try given up for a reason `pace` has no kind of
                    // here is set aside as a try spent.
                    _ => AsideKind::Spent,
                };
                Self::Aside(Aside::new(kind, given_up))
            }
        }
    }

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
    /// stopped half way, and a try after the last is not made. Or its
    /// store refused to count another try, which is not made either.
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
    /// Why a message held to `tries` is set aside before its try numbered
    /// `attempt`, where that is past the last: the try before it was the
    /// last, and stopped without an answer, as [`AsideKind::Lapsed`] says.
    #[must_use]
    pub fn lapsed(tries: &Tries, attempt: u32) -> Option<Self> {
        let most = tries.most();
        (attempt > most).then(|| {
            let said = format!("its last try, {most} of {most}, stopped without an answer");
            Self::new(AsideKind::Lapsed, said)
        })
    }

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
