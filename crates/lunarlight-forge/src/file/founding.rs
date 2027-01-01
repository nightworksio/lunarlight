//! A branch made with no history from as many files as there are, which
//! appears in one step.
//!
//! [`Repository::create_orphan_branch`] makes one from a
//! [`Change`](super::Change), which holds no more files than a person would
//! review. What is published first, such as a site or a dataset, is of any
//! number, and a branch made of it part by part would stand half published
//! between the parts.
//!
//! On GitHub its files that are text go in the tree's requests, a request
//! for each [`MOST_TREE_TEXT`](super::MOST_TREE_TEXT) of them, each tree made
//! on the one before, and each other file is a blob of its own. The branch is
//! made at the commit of the whole tree, so it appears in one step, and a
//! first publication that stops leaves no branch behind.
//!
//! GitLab and Forgejo make a branch with no history only as the first commit
//! of a repository that holds none, as [`create_orphan_branch`] says. There
//! every file goes in the one request of that commit, GitLab's commits API
//! or Forgejo's API of changed files, as a second would publish the first
//! half alone: what one request takes is the operator's to say.
//!
//! [`create_orphan_branch`]: Repository::create_orphan_branch

use lunarlight_http::{Flow, Method, Request, Response, Step};
use serde_json::{Value, json};

use super::empty::empty;
use super::known::{Files, Making, checked_known, making, tree};
use super::{Committed, HubSha, committed, encoded};
use crate::answer::{checked, json, written};
use crate::api::Forge;
use crate::branch::{HEADS, branch_name};
use crate::error::{Error, Kind};
use crate::repository::Repository;

/// Where a branch made from its files stands.
#[derive(Debug)]
enum Stage {
    /// GitLab's or Forgejo's repository is read, to know it holds no
    /// commit.
    Read,
    /// GitLab's or Forgejo's one request of the first commit.
    Whole,
    /// The blob of the file of this index is made.
    Blob(usize),
    /// The tree of the files before this index is made.
    Tree(usize),
    /// The commit is made.
    Commit,
    /// The branch is made at this commit.
    Reference(String),
}

/// The flow that makes a branch with no history, its first commit
/// [`Files`] alone. On GitHub: a blob of each file that is no text, the
/// tree of every file, those that are text written in it, a commit with no
/// parent, and the branch made at it. On GitLab and Forgejo, in a
/// repository that holds no commit: the repository read to know it, and the
/// one request of the first commit, which makes the branch.
///
/// Of two flows that make one branch on GitHub, one alone makes it, and the
/// other is refused. On GitLab and Forgejo a second that read the repository
/// before the first made its commit writes its own on the branch then there,
/// and is refused where that holds a file it makes. Its requests are not said
/// to be repeatable: sent twice, the branch is there the second time.
#[derive(Debug)]
pub struct Founding {
    repository: Repository,
    branch: String,
    files: Files,
    /// The blob of each file that is no text, once it is made.
    blobs: Vec<Option<String>>,
    stage: Stage,
}

impl Founding {
    /// The blob of the first file from `at` on that is no text, or the tree
    /// where none is left.
    fn making(&mut self, at: usize) -> Request {
        let (next, request) = making(&self.repository, &self.files, &self.blobs, at);
        self.stage = match next {
            Making::Blob(at) => Stage::Blob(at),
            Making::Tree(end) => Stage::Tree(end),
        };
        request
    }

    /// GitLab's or Forgejo's one request of the first commit, which makes
    /// the branch with every file.
    fn whole(&self) -> Request {
        let (branch, message) = (self.branch.as_str(), self.files.message());
        match self.repository.forge() {
            Forge::GitLab => {
                let actions: Vec<Value> = self
                    .files
                    .held()
                    .map(|(path, content)| {
                        json!({
                            "action": "create", "file_path": path,
                            "content": encoded(content), "encoding": "base64",
                        })
                    })
                    .collect();
                let body =
                    json!({ "branch": branch, "commit_message": message, "actions": actions });
                let body = self.files.signed.onto(Forge::GitLab, body);
                self.repository
                    .sealed(Method::Post, "/repository/commits", &body)
            }
            Forge::GitHub | Forge::Forgejo => {
                let files: Vec<Value> = self
                    .files
                    .held()
                    .map(|(path, content)| {
                        json!({ "operation": "create", "path": path, "content": encoded(content) })
                    })
                    .collect();
                let body = json!({ "branch": branch, "message": message, "files": files });
                let body = self.files.signed.onto(Forge::Forgejo, body);
                self.repository.sealed(Method::Post, "/contents", &body)
            }
        }
    }
}

impl Flow for Founding {
    type Output = Committed;
    type Error = Error;

    fn start(&mut self) -> Request {
        if self.repository.forge() != Forge::GitHub {
            self.stage = Stage::Read;
            return self.repository.get("");
        }
        self.blobs = vec![None; self.files.held().count()];
        self.making(0)
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the branch is there on GitHub;
    /// [`Kind::Unsupported`] where GitLab's or Forgejo's repository holds a
    /// commit, as neither makes a branch with no history there;
    /// [`Kind::Missing`] where the repository is not there; and as the forge
    /// refuses a request, or answers what is not what it made. The branch is
    /// made by the last request, so no error before it made the branch.
    /// GitHub makes nothing through its Git data API in a repository that
    /// holds no commit, and refuses it there as the status it answers says.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        let made = || -> Result<String, Error> {
            let made: HubSha = json(checked(Forge::GitHub, &response)?)?;
            Ok(made.sha)
        };
        let next = match std::mem::replace(&mut self.stage, Stage::Commit) {
            Stage::Read => {
                if !empty(forge, &response)? {
                    return Err(Error::new(Kind::Unsupported));
                }
                self.stage = Stage::Whole;
                self.whole()
            }
            Stage::Whole => {
                return Ok(Step::Done(committed(forge, written(forge, &response)?)?));
            }
            Stage::Blob(at) => {
                let blob = made()?;
                if let Some(slot) = self.blobs.get_mut(at) {
                    *slot = Some(blob);
                }
                self.making(at.saturating_add(1))
            }
            Stage::Tree(end) => {
                let made = made()?;
                if end < self.files.held().count() {
                    let (end, request) =
                        tree(&self.repository, &self.files, &self.blobs, end, Some(&made));
                    self.stage = Stage::Tree(end);
                    return Ok(Step::Send(request));
                }
                let parents: [&str; 0] = [];
                let body =
                    json!({ "message": self.files.message(), "tree": made, "parents": parents });
                let body = self.files.signed.onto(Forge::GitHub, body);
                self.stage = Stage::Commit;
                self.repository.send(Method::Post, "/git/commits", &body)
            }
            Stage::Commit => {
                let commit = made()?;
                let body = json!({ "ref": format!("{HEADS}{}", self.branch), "sha": commit });
                self.stage = Stage::Reference(commit);
                self.repository.send(Method::Post, "/git/refs", &body)
            }
            Stage::Reference(commit) => {
                written(Forge::GitHub, &response)?;
                return Ok(Step::Done(Committed { commit }));
            }
        };
        Ok(Step::Send(next))
    }
}

impl Repository {
    /// The flow that makes the branch `name` with no history, its first
    /// commit `files` and nothing else, however many they are, as
    /// [`create_orphan_branch`](Self::create_orphan_branch) makes one from
    /// a change, so that the branch appears in one step: on GitHub at the
    /// commit of its whole tree, and on GitLab and Forgejo, in a repository
    /// that holds no commit, with the one commit of every file.
    ///
    /// # Where it stops halfway
    ///
    /// The branch is made by the last request, so whoever reads the
    /// repository finds it whole or not there: a flow that stops before it
    /// leaves on GitHub blobs, trees and a commit that no branch names, and
    /// elsewhere nothing. Where that request is not answered, the caller reads
    /// the branch to know which it is. No file of a branch of that name is
    /// written over: GitHub refuses a reference that is there, and GitLab and
    /// Forgejo a file that is.
    ///
    /// # Whom the commit names, and whether it is signed
    ///
    /// The commit names the token's account as its author and its committer,
    /// or whom [`Files::by`] and [`Files::committed_by`] name. Whether it is
    /// signed is the forge's to say, as this crate signs none:
    ///
    /// - GitHub's Git data API, which makes this commit and
    ///   [`replace_tree`](Self::replace_tree)'s, signs one only for an app's
    ///   token, and only where it names no author and no committer
    ///   (<https://docs.github.com/en/authentication/managing-commit-signature-verification/about-commit-signature-verification#signature-verification-for-bots>).
    ///   It documents none for one that names either, or that a person's
    ///   token makes.
    /// - GitHub's `createCommitOnBranch`, which makes
    ///   [`commit_at`](Self::commit_at)'s commit, signs every one, names the
    ///   token's account as its author, and takes no other
    ///   (<https://docs.github.com/en/graphql/reference/commits>). It writes
    ///   on a branch that is there, so it makes none with no history.
    /// - GitLab signs one with its instance's key where the instance, the
    ///   group or the project has signing of web commits turned on. It then
    ///   refuses an author who is not the token's account
    ///   (<https://docs.gitlab.com/user/project/repository/signed_commits/web_commits/>).
    /// - Forgejo and Gitea sign one with their instance's key where the
    ///   operator's `CRUD_ACTIONS` allow it
    ///   (<https://forgejo.org/docs/latest/admin/advanced/signing/>,
    ///   <https://docs.gitea.com/administration/signing>).
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is no name git gives a branch;
    /// [`Kind::BadPath`] where a path is not a file's; [`Kind::Empty`] where
    /// the message is blank or `files` holds none; [`Kind::TooMany`] where
    /// one is named twice; [`Kind::Unsupported`] where it names a committer
    /// on GitLab; and as [`Change::by`](super::Change::by) and
    /// [`Change::committed_by`](super::Change::committed_by) are refused.
    pub fn found_branch(&self, name: &str, files: &Files) -> Result<Founding, Error> {
        checked_known(name, files, None)?;
        files.signed.checked(self.forge())?;
        branch_name(name)?;
        if files.held().next().is_none() {
            return Err(Error::new(Kind::Empty));
        }
        Ok(Founding {
            repository: self.clone(),
            branch: name.to_owned(),
            files: files.clone(),
            blobs: Vec::new(),
            stage: Stage::Read,
        })
    }
}

#[cfg(test)]
mod tests;
