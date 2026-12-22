//! A branch made with no history: its first commit, of files each made
//! where none is, with no parent, so none of the repository's other files
//! or workflows ride on it.
//!
//! GitHub makes one through its Git data API: a commit with no parents is a
//! root commit ("If omitted or empty, the commit will be written as a root
//! commit", <https://docs.github.com/en/rest/git/commits#create-a-commit>),
//! and the branch is a reference made at it
//! (<https://docs.github.com/en/rest/git/refs#create-a-reference>), which
//! GitHub refuses where it is there. GitLab and Forgejo make a new branch
//! only from a commit: GitLab's commits API takes "either `start_branch` or
//! `start_sha`" to make one
//! (<https://docs.gitlab.com/api/commits/#create-a-commit-with-multiple-files-and-actions>),
//! and Forgejo's `new_branch` "will make a new branch from `branch`"
//! (`ChangeFilesOptions` and `CreateFileOptions` of
//! <https://codeberg.org/api/swagger>). Each makes the branch with its first
//! commit only in a repository that has none, which its repository says it
//! is: GitLab's project by `empty_repo`
//! (<https://docs.gitlab.com/api/projects/>) and Forgejo's repository by
//! `empty`.

use lunarlight_http::{Flow, Request, Response, Step, status};
use serde::Deserialize;

use super::{Change, Changed, Committed, Ladder, checked_change, committed};
use crate::answer::{checked, json, written};
use crate::api::Forge;
use crate::branch::branch_name;
use crate::error::{Error, Kind};
use crate::repository::Repository;

/// A repository, as Forgejo describes one: whether it holds no commit.
#[derive(Deserialize)]
struct HubRepository {
    empty: bool,
}

/// A project, as GitLab describes one: whether its repository holds no
/// commit.
#[derive(Deserialize)]
struct LabProject {
    empty_repo: bool,
}

/// Where a branch made with no history stands: on GitHub its commit with no
/// parent made through the Git data API, and the branch made at it; on
/// GitLab and Forgejo the repository read, and the one request that makes
/// the branch with its first commit.
#[derive(Debug)]
enum Stage {
    /// GitLab's or Forgejo's repository is read, to know it holds no
    /// commit.
    Read,
    /// GitLab's or Forgejo's one request of the first commit.
    Whole,
    /// GitHub's commit with no parent is made, and the branch at it.
    Climbing(Ladder),
}

/// The flow that makes a branch with no history, its first commit a
/// [`Change`] of files each made where none is: GitHub's Git data API in
/// any repository that holds a commit, and GitLab's commits API or
/// Forgejo's contents API in one that holds none.
///
/// Of two flows that make one branch, one alone makes it. GitHub refuses
/// the reference of the other, a [`Kind::Conflict`]. On GitLab and Forgejo
/// the other's commit is written on the branch the first made, each of its
/// files compared as [`commit_files`](Repository::commit_files) compares
/// one, so it is refused as a conflict where a file it makes is there.
///
/// Its requests are not said to be repeatable: sent twice, the branch is
/// there the second time.
#[derive(Debug)]
pub struct Orphaning {
    repository: Repository,
    branch: String,
    change: Change,
    whole: Request,
    stage: Stage,
}

impl Orphaning {
    /// Whether `response` says GitLab's or Forgejo's repository holds no
    /// commit.
    ///
    /// # Errors
    ///
    /// [`Kind::Missing`] where the repository is not there, and as the
    /// forge refuses, or answers what is not a repository.
    fn empty(&self, response: &Response) -> Result<bool, Error> {
        let forge = self.repository.forge();
        if response.status == status::NOT_FOUND {
            return Err(Error::new(Kind::Missing));
        }
        let body = checked(forge, response)?;
        Ok(match forge {
            Forge::GitLab => json::<LabProject>(body)?.empty_repo,
            Forge::GitHub | Forge::Forgejo => json::<HubRepository>(body)?.empty,
        })
    }
}

impl Flow for Orphaning {
    type Output = Committed;
    type Error = Error;

    fn start(&mut self) -> Request {
        match self.repository.forge() {
            Forge::GitHub => {
                let (ladder, request) =
                    Ladder::climbed(&self.repository, &self.branch, &self.change, None);
                self.stage = Stage::Climbing(ladder);
                request
            }
            Forge::GitLab | Forge::Forgejo => {
                self.stage = Stage::Read;
                self.repository.get("")
            }
        }
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the branch is there on GitHub, or on GitLab
    /// and Forgejo holds a file the change makes; [`Kind::Unsupported`]
    /// where GitLab's or Forgejo's repository holds a commit, as neither
    /// makes a branch with no history there; [`Kind::Missing`] where the
    /// repository is not there; and as the forge refuses, or answers what
    /// is not what it made. GitHub makes no reference in a repository that
    /// holds no commit ("You are unable to create new references for empty
    /// repositories"), and refuses its Git data API there as the status it
    /// answers says.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        let stage = std::mem::replace(&mut self.stage, Stage::Read);
        match stage {
            Stage::Read => {
                if !self.empty(&response)? {
                    return Err(Error::new(Kind::Unsupported));
                }
                self.stage = Stage::Whole;
                Ok(Step::Send(self.whole.clone()))
            }
            Stage::Whole => Ok(Step::Done(committed(forge, written(forge, &response)?)?)),
            Stage::Climbing(mut ladder) => {
                let step =
                    ladder.answer(&self.repository, &self.branch, &self.change, &response)?;
                self.stage = Stage::Climbing(ladder);
                Ok(step)
            }
        }
    }
}

impl Repository {
    /// The flow that makes the branch `name` with no history, its first
    /// commit `change`, each of whose files is made where none is: for a
    /// caller that keeps what it writes on a branch of its own, apart from
    /// the repository's files and workflows.
    ///
    /// GitHub makes it through its Git data API: a blob of each file, a
    /// tree of them alone, a commit with no parent, and the branch made at
    /// it, which GitHub refuses where it is there, so of two flows that
    /// make one branch one alone makes it. GitLab and Forgejo make a branch
    /// with its first commit only in a repository that holds none, through
    /// GitLab's commits API and Forgejo's contents API, and the repository
    /// is read first to know it holds none; in one that holds a commit,
    /// neither API makes a branch with no history.
    ///
    /// # Errors
    ///
    /// As [`commit_files`](Self::commit_files) is refused;
    /// [`Kind::BadName`] where `name` is no name git gives a branch, as
    /// `git check-ref-format --branch` holds one, which GitHub would refuse
    /// as it refuses a branch that is there; and [`Kind::Conflict`] where
    /// the change replaces or removes a file, which a branch with no
    /// history holds none of.
    pub fn create_orphan_branch(&self, name: &str, change: &Change) -> Result<Orphaning, Error> {
        let first = checked_change(name, change)?;
        branch_name(name)?;
        if change
            .files
            .iter()
            .any(|file| !matches!(file, Changed::Create { .. }))
        {
            return Err(Error::new(Kind::Conflict));
        }
        Ok(Orphaning {
            whole: self.whole(name, change, first),
            repository: self.clone(),
            branch: name.to_owned(),
            change: change.clone(),
            stage: Stage::Read,
        })
    }
}

#[cfg(test)]
mod tests;
