//! Why an index may not take the place of the published one.

use std::fmt;

use lunarlight_said::Message;

use super::Entry;
use crate::messages;

/// One way an index may not take the place of the published one. Each holds
/// the code it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The code was published and is gone. Somebody still searches for it.
    Removed(String),
    /// The code was retired and is raised again.
    Revived(String),
    /// Neither the title nor the docs of the code are what they were, so it
    /// reads as another problem. Either may be reworded, one at a time.
    Reused(String),
    /// The code is declared more than once.
    Twice(String),
    /// What is declared about the code does not explain it.
    Unexplained(String),
    /// The code's `type` is not what was published. A program that reads
    /// a problem keeps its `type` and matches on it, so it no longer finds
    /// the code.
    Moved(String),
    /// The code is answered with another HTTP status than was published,
    /// which a program that reads a problem acts on: a code that is retried
    /// on a 503 is not retried on a 400.
    Recast(String),
    /// The code's `type` does not end in `#` and the code in lower case,
    /// the place of its heading on the page.
    Misplaced(String),
}

impl Refusal {
    /// Each way a published code may not become what it is `now`.
    pub(super) fn of(was: &Entry, now: Option<&Entry>) -> Vec<Self> {
        let Some(now) = now else {
            return vec![Self::Removed(was.code.clone())];
        };
        let refused: [(bool, fn(String) -> Self); 4] = [
            (
                was.retired.is_some() && now.retired.is_none(),
                Self::Revived,
            ),
            (was.uri != now.uri, Self::Moved),
            (was.status != now.status, Self::Recast),
            (was.title != now.title && was.docs != now.docs, Self::Reused),
        ];
        refused
            .into_iter()
            .filter(|(refused, _)| *refused)
            .map(|(_, refusal)| refusal(was.code.clone()))
            .collect()
    }
}

impl Refusal {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Removed(code) => messages::index_removed(code),
            Self::Revived(code) => messages::index_revived(code),
            Self::Reused(code) => messages::index_reused(code),
            Self::Twice(code) => messages::index_twice(code),
            Self::Unexplained(code) => messages::index_unexplained(code),
            Self::Moved(code) => messages::index_moved(code),
            Self::Recast(code) => messages::index_recast(code),
            Self::Misplaced(code) => messages::index_misplaced(code),
        }
    }
}

lunarlight_said::says!(Refusal);

/// Every way an index may not take the place of the published one, and at
/// least one: all of them, so they are put right in one go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    reason: Refusal,
    refusals: Vec<Refusal>,
}

impl Refused {
    /// Each of `refusals`, when there is one: an index that nothing refuses
    /// takes the place of the published one.
    pub(super) fn of(refusals: Vec<Refusal>) -> Option<Self> {
        let reason = refusals.first()?.clone();
        Some(Self { reason, refusals })
    }

    /// The first way it may not, which [`refusals`](Self::refusals) begins
    /// with: the one a caller that answers a single reason answers.
    #[must_use]
    pub const fn reason(&self) -> &Refusal {
        &self.reason
    }

    /// Each way it may not.
    #[must_use]
    pub fn refusals(&self) -> &[Refusal] {
        &self.refusals
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one; each
    /// [`Refusal`] says what was refused.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "index_refused"
    }
}

/// A line for each.
impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines: Vec<String> = self.refusals.iter().map(ToString::to_string).collect();
        f.write_str(&lines.join("\n"))
    }
}

impl std::error::Error for Refused {}
