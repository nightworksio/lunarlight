//! Why an index may not take the place of the published one.

use std::fmt;

use super::Entry;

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
}

impl Refusal {
    /// How a published code may not become what it is `now`, if it may not.
    pub(super) fn of(was: &Entry, now: Option<&Entry>) -> Option<Self> {
        let code = || was.code.clone();
        let Some(now) = now else {
            return Some(Self::Removed(code()));
        };
        if was.retired.is_some() && now.retired.is_none() {
            return Some(Self::Revived(code()));
        }
        (was.title != now.title && was.docs != now.docs).then(|| Self::Reused(code()))
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Removed(code) => write!(
                f,
                "{code} was published and is gone; declare it again, and say when it was retired"
            ),
            Self::Revived(code) => write!(
                f,
                "{code} was retired and is raised again; give the problem a code of its own"
            ),
            Self::Reused(code) => write!(
                f,
                "{code} has another title and other docs than were published; give a new problem a code of its own, or reword one at a time"
            ),
            Self::Twice(code) => write!(
                f,
                "{code} is declared more than once; give each problem a code of its own"
            ),
            Self::Unexplained(code) => write!(
                f,
                "{code:?} explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank"
            ),
        }
    }
}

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
