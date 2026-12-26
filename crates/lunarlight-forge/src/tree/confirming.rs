//! A tree whose absence is confirmed: a listing that finds nothing only
//! where nothing is there, for a caller that acts on a tree it is told is
//! empty.
//!
//! GitHub and GitLab answer a tree that is not there by a status that says
//! so. Forgejo answers `400` of every tree it did not read, one that is
//! not there and one it could not read alike, so its answer alone does not
//! say which it was.

use lunarlight_http::{Flow, Request, Response, Step, status};

use super::{Entry, EntryKind};
use crate::answer;
use crate::error::Error;
use crate::list::{List, Listed};
use crate::repository::Repository;

/// The flow that lists a tree and confirms that one it finds nothing of is
/// not there, as [`Repository::confirmed_tree`] and
/// [`Repository::confirmed_directory`] make it.
///
/// Where Forgejo answers `400`, the directory above the one asked for is
/// listed, and the one above that where it is not read either, up to the
/// root. The first that is read says whether the directory below it is
/// there. Where the root is not read, the commit of the reference is asked
/// for, which Forgejo answers `404` where there is none.
///
/// GitHub and GitLab are asked for the tree alone, as
/// [`Repository::tree`] asks them.
#[derive(Debug)]
pub struct Confirming {
    repository: Repository,
    reference: String,
    path: Option<String>,
    listed: List<Entry>,
    doubt: Option<Doubt>,
}

/// What stands open once Forgejo answered that it did not read the tree.
#[derive(Debug)]
struct Doubt {
    /// Its refusal of the tree asked for, which is the flow's error where
    /// the tree is there.
    refused: Error,
    /// The directory being listed for whether it holds one below it, or
    /// none where the commit is asked for.
    above: Option<Above>,
}

/// A directory listed for whether it holds one below it.
#[derive(Debug)]
struct Above {
    listed: List<Entry>,
    /// Its path, or none where it is the root.
    path: Option<String>,
    /// The path of the directory below it that was not read.
    below: String,
}

impl Above {
    /// Whether what it `listed` leaves open that a directory is at the path
    /// below it: it names one there, or it was not listed whole and names
    /// nothing there.
    fn may_hold(&self, listed: &Listed<Entry>) -> bool {
        listed
            .items()
            .iter()
            .find(|entry| entry.path() == self.below)
            .map_or(!listed.whole(), |entry| {
                entry.kind() == EntryKind::Directory
            })
    }
}

impl Confirming {
    /// The flow that confirms what `listed`, the listing of `path` of
    /// `repository` at `reference`, does not find.
    fn new(
        repository: &Repository,
        reference: &str,
        path: Option<&str>,
        listed: List<Entry>,
    ) -> Self {
        Self {
            repository: repository.clone(),
            reference: reference.to_owned(),
            path: path.map(str::to_owned),
            listed,
            doubt: None,
        }
    }

    /// The refusal `response` is, where it is Forgejo's of a tree it did not
    /// read: on another forge a listing fails at a `400` itself.
    fn unread(&self, response: &Response) -> Option<Error> {
        (response.status == status::BAD_REQUEST)
            .then(|| answer::refused(self.repository.forge(), response))
    }

    /// Asks what is above `unread`, the path of a directory that was not
    /// read, or none for the root: the listing of the directory it is in, or
    /// the commit where it is the root. `refused` is the refusal of the tree
    /// the caller asked for.
    fn ask_above(
        &mut self,
        refused: Error,
        unread: Option<String>,
    ) -> Result<Step<Option<Listed<Entry>>>, Error> {
        let Some(below) = unread else {
            let request = self.repository.commit(&self.reference)?.start();
            self.doubt = Some(Doubt {
                refused,
                above: None,
            });
            return Ok(Step::Send(request));
        };
        let path = below.rsplit_once('/').map(|(above, _)| above.to_owned());
        let mut listed = self
            .repository
            .directory(&self.reference, path.as_deref())?;
        let request = listed.start();
        self.doubt = Some(Doubt {
            refused,
            above: Some(Above {
                listed,
                path,
                below,
            }),
        });
        Ok(Step::Send(request))
    }
}

impl Flow for Confirming {
    type Output = Option<Listed<Entry>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.doubt = None;
        self.listed.start()
    }

    /// # Errors
    ///
    /// As a [`List`]'s; and Forgejo's own refusal of the tree where a
    /// directory above it that is read names it, or is longer than is read
    /// and does not, or where none is read and the commit is there.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let unread = self.unread(&response);
        let Some(Doubt { refused, above }) = self.doubt.take() else {
            return match (self.listed.answer(response)?, unread) {
                (Step::Done(None), Some(refused)) => self.ask_above(refused, self.path.clone()),
                (step, _) => Ok(step),
            };
        };
        let Some(mut above) = above else {
            if response.status == status::NOT_FOUND {
                return Ok(Step::Done(None));
            }
            answer::checked(self.repository.forge(), &response)?;
            return Err(refused);
        };
        match above.listed.answer(response)? {
            Step::Send(request) => {
                self.doubt = Some(Doubt {
                    refused,
                    above: Some(above),
                });
                Ok(Step::Send(request))
            }
            Step::Done(None) if unread.is_some() => self.ask_above(refused, above.path),
            Step::Done(Some(listed)) if above.may_hold(&listed) => Err(refused),
            Step::Done(_) => Ok(Step::Done(None)),
        }
    }
}

impl Repository {
    /// The flow that lists what [`tree`](Self::tree) lists, and finds
    /// nothing only where nothing is there: for a caller that acts on a
    /// tree it is told is empty, as one that keeps its state in it does.
    ///
    /// Forgejo answers a tree it could not read as it answers one that is
    /// not there. So where it says so, the directories above are asked, and
    /// a tree one of them names is refused in place of found empty.
    ///
    /// # Errors
    ///
    /// As [`tree`](Self::tree).
    pub fn confirmed_tree(&self, reference: &str, path: Option<&str>) -> Result<Confirming, Error> {
        let listed = self.tree(reference, path)?;
        Ok(Confirming::new(self, reference, path, listed))
    }

    /// The flow that lists what [`directory`](Self::directory) lists, and
    /// finds nothing only where nothing is there, as
    /// [`confirmed_tree`](Self::confirmed_tree) says.
    ///
    /// # Errors
    ///
    /// As [`tree`](Self::tree).
    pub fn confirmed_directory(
        &self,
        reference: &str,
        path: Option<&str>,
    ) -> Result<Confirming, Error> {
        let listed = self.directory(reference, path)?;
        Ok(Confirming::new(self, reference, path, listed))
    }
}

#[cfg(test)]
mod tests;
