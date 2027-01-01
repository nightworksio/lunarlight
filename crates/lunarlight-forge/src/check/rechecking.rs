//! A commit's checks asked again by the validators each page of their
//! listings was answered with, which reads them again only where one
//! changed.

use lunarlight_http::{Flow, Request, Response, Step, Validators};

use super::{Check, Checking, Lists};
use crate::error::Error;
use crate::list::Listed;
use crate::relisted::{Relisted, Relisting};

/// The validators each page of a commit's checks was answered with: those
/// of GitHub's check runs, and those of the statuses, each the first
/// page's first, kept apart as each is a listing of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckValidators {
    runs: Vec<Validators>,
    statuses: Vec<Validators>,
}

impl CheckValidators {
    /// The validators of the pages of the check runs `runs`, none where the
    /// forge lists no check runs, and of the statuses `statuses`.
    #[must_use]
    pub const fn new(runs: Vec<Validators>, statuses: Vec<Validators>) -> Self {
        Self { runs, statuses }
    }

    /// Those of the pages of GitHub's check runs.
    #[must_use]
    pub fn runs(&self) -> &[Validators] {
        &self.runs
    }

    /// Those of the pages of the statuses.
    #[must_use]
    pub fn statuses(&self) -> &[Validators] {
        &self.statuses
    }
}

/// What a commit's checks asked again found: that no page of either
/// listing changed, or every check, with the validators of each page read,
/// for the next time they are asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rechecked {
    /// No page changed, and none was added: the checks the caller kept are
    /// the commit's checks.
    Unchanged,
    /// A page changed, or one was added: every check, read again, as
    /// [`Checking`] finds them.
    Listed {
        /// The checks found.
        listed: Listed<Check>,
        /// The validators of each page read.
        validators: CheckValidators,
    },
}

/// What one listing asked again came to.
#[derive(Debug)]
enum Came {
    /// None of its pages changed.
    Unchanged,
    /// Its checks, whether they are all it lists, and its pages'
    /// validators.
    Read(Vec<Check>, bool, Vec<Validators>),
}

impl Came {
    /// What the listing found: `None` where the forge has no such commit,
    /// which the second listing reads as one that lists nothing.
    fn of(found: Option<Relisted<Check>>) -> Option<Self> {
        Some(match found? {
            Relisted::Unchanged => Self::Unchanged,
            Relisted::Listed { listed, validators } => {
                let whole = listed.whole();
                Self::Read(listed.into_items(), whole, validators)
            }
        })
    }
}

/// Which listing is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asking {
    /// GitHub's check runs, by their validators.
    Runs,
    /// The statuses, by their validators.
    Statuses,
    /// The statuses whatever they hold, as the check runs changed.
    StatusesWhole,
    /// GitHub's check runs whatever they hold, as the statuses changed.
    RunsWhole,
}

/// The flow of a commit's checks asked again by their pages' validators, as
/// [`Checking::relisted`] makes it: that nothing changed, or every check,
/// or nothing where the forge has no such repository or commit, or shows
/// none to the token.
///
/// On GitHub the check runs are asked first, each page by its validators as
/// [`List::relisted`](crate::List::relisted) asks one. Where they changed,
/// the statuses are read whole; where they did not, the statuses are asked
/// by their own validators, and where those changed, the check runs are
/// read whole after them, as every check is then needed. Elsewhere the
/// statuses alone are asked.
#[derive(Debug)]
pub struct Rechecking {
    lists: Lists,
    validators: CheckValidators,
    /// Whether each listing ended with the last page its validators name.
    ended: bool,
    /// The relisting of what is asked first, which every run starts with.
    first: Relisting<Check>,
    /// The relisting of what is asked after it, once it is.
    then: Option<Relisting<Check>>,
    asking: Asking,
    runs: Option<Came>,
    statuses: Option<Came>,
}

/// What is asked first of what `lists` lists: GitHub's check runs, where
/// they are asked, or else the statuses.
const fn first(lists: &Lists) -> Asking {
    if lists.runs.is_some() {
        Asking::Runs
    } else {
        Asking::Statuses
    }
}

/// The relisting of what `asking` asks of what `lists` lists, by the
/// validators of `validators` where it is asked by them.
fn relisting(
    lists: &Lists,
    validators: &CheckValidators,
    asking: Asking,
) -> Result<Relisting<Check>, Error> {
    let (list, known) = match (asking, lists.runs()) {
        (Asking::Runs, Some(runs)) => (runs, validators.runs.clone()),
        (Asking::RunsWhole, Some(runs)) => (runs, Vec::new()),
        (Asking::StatusesWhole, _) => (lists.statuses(), Vec::new()),
        _ => (lists.statuses(), validators.statuses.clone()),
    };
    list.relisted(known)
}

impl Rechecking {
    /// The same rechecking, told that both listings ended with the last
    /// page their validators name, as they did where the checks listed with
    /// them were [`whole`](Listed::whole): no page past those is asked where
    /// none of them changed, as
    /// [`Relisting::ended`](crate::Relisting::ended) says.
    #[must_use]
    pub fn ended(mut self) -> Self {
        self.ended = true;
        self.first = self.first.ended();
        self
    }

    /// The first request of what `asking` asks after what was asked first.
    fn ask(&mut self, asking: Asking) -> Result<Step<Option<Rechecked>>, Error> {
        let relisting = relisting(&self.lists, &self.validators, asking)?;
        let then = self.then.insert(if self.ended {
            relisting.ended()
        } else {
            relisting
        });
        self.asking = asking;
        Ok(Step::Send(then.start()))
    }

    /// Every check read, the check runs first, or that nothing changed.
    fn done(&mut self) -> Step<Option<Rechecked>> {
        let mut checks = Vec::new();
        let mut whole = true;
        let mut validators = CheckValidators::default();
        for (came, kept) in [
            (self.runs.take(), &mut validators.runs),
            (self.statuses.take(), &mut validators.statuses),
        ] {
            if let Some(Came::Read(read, all, pages)) = came {
                checks.extend(read);
                whole = whole && all;
                *kept = pages;
            }
        }
        Step::Done(Some(Rechecked::Listed {
            listed: Listed::new(checks, whole),
            validators,
        }))
    }
}

impl Flow for Rechecking {
    type Output = Option<Rechecked>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.runs = None;
        self.statuses = None;
        self.then = None;
        self.asking = first(&self.lists);
        self.first.start()
    }

    /// # Errors
    ///
    /// As each listing asked again is refused: where the forge refuses a
    /// page, answers one that is too long or not a listing, or answers that
    /// a page asked whatever it holds did not change.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let relisting = self.then.as_mut().unwrap_or(&mut self.first);
        let found = match relisting.answer(response)? {
            Step::Send(request) => return Ok(Step::Send(request)),
            Step::Done(found) => Came::of(found),
        };
        let first = match self.asking {
            Asking::Runs => true,
            Asking::Statuses => self.lists.runs.is_none(),
            Asking::StatusesWhole | Asking::RunsWhole => false,
        };
        // The first listing says whether there is such a commit; one after
        // it that answers there is none lists nothing.
        let Some(came) = found else {
            if first {
                return Ok(Step::Done(None));
            }
            return self.past(Came::Read(Vec::new(), true, Vec::new()));
        };
        self.past(came)
    }
}

impl Rechecking {
    /// What is asked after the listing asked came to `came`.
    fn past(&mut self, came: Came) -> Result<Step<Option<Rechecked>>, Error> {
        let unchanged = matches!(came, Came::Unchanged);
        match self.asking {
            Asking::Runs => {
                self.runs = Some(came);
                if unchanged {
                    self.ask(Asking::Statuses)
                } else {
                    self.ask(Asking::StatusesWhole)
                }
            }
            Asking::Statuses if unchanged => Ok(Step::Done(Some(Rechecked::Unchanged))),
            Asking::Statuses if self.lists.runs.is_some() => {
                self.statuses = Some(came);
                self.ask(Asking::RunsWhole)
            }
            Asking::Statuses | Asking::StatusesWhole => {
                self.statuses = Some(came);
                Ok(self.done())
            }
            Asking::RunsWhole => {
                self.runs = Some(came);
                Ok(self.done())
            }
        }
    }
}

impl Checking {
    /// The same checks, asked again by `validators`, those each page of
    /// their listings was answered with when they were last read, as a
    /// [`Rechecked::Listed`] hands them back: a poll of a commit's checks,
    /// which reads them again only where a page changed. Given none, they
    /// are read whole, as [`Checking`] reads them.
    ///
    /// # Errors
    ///
    /// None the forges here give; the listings of checks are not of a
    /// GraphQL connection, which a relisting refuses.
    pub fn relisted(self, validators: CheckValidators) -> Result<Rechecking, Error> {
        let asking = first(&self.lists);
        Ok(Rechecking {
            first: relisting(&self.lists, &validators, asking)?,
            then: None,
            lists: self.lists,
            validators,
            ended: false,
            asking,
            runs: None,
            statuses: None,
        })
    }
}

#[cfg(test)]
mod tests;
