//! A GitHub branch made with no history from as many files as there are.
//!
//! [`Repository::create_orphan_branch`] makes one from a
//! [`Change`](super::Change), which holds no more files than a person would
//! review. What is published first, such as a site or a dataset, is of any
//! number: its files that are text go in the tree's one request, each other
//! is a blob of its own, and the branch is made at the commit of them once
//! it is whole, so a first publication that stops leaves no branch behind.
//!
//! GitLab and Forgejo make a branch with no history only as the first commit
//! of a repository that holds none, which `create_orphan_branch` makes, and
//! any commit after it is written on the branch that is then there.

use lunarlight_http::{Flow, Method, Request, Response, Step};
use serde_json::json;

use super::known::{Files, Making, checked_files, making};
use super::{Committed, HubSha};
use crate::answer::{checked, json, written};
use crate::api::Forge;
use crate::branch::{HEADS, branch_name};
use crate::error::{Error, Kind};
use crate::repository::Repository;

/// Where a branch made from its files stands.
#[derive(Debug)]
enum Stage {
    /// The blob of the file of this index is made.
    Blob(usize),
    /// The tree is made.
    Tree,
    /// The commit is made.
    Commit,
    /// The branch is made at this commit.
    Reference(String),
}

/// The flow that makes a GitHub branch with no history, its first commit
/// [`Files`] alone: a blob of each file that is no text, the tree of every
/// file, those that are text written in it, a commit with no parent, and the
/// branch made at it.
///
/// Of two flows that make one branch, one alone makes it. Its requests are
/// not said to be repeatable: sent twice, the branch is there the second
/// time.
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
            Making::Tree => Stage::Tree,
        };
        request
    }
}

impl Flow for Founding {
    type Output = Committed;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.blobs = vec![None; self.files.held().count()];
        self.making(0)
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the branch is there; and as the forge
    /// refuses a request, or answers what is not what it made. The branch is
    /// made by the last request, so no error before it made the branch.
    /// GitHub makes nothing through its Git data API in a repository that
    /// holds no commit, and refuses it there as the status it answers says.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let made = || -> Result<String, Error> {
            let made: HubSha = json(checked(Forge::GitHub, &response)?)?;
            Ok(made.sha)
        };
        let next = match std::mem::replace(&mut self.stage, Stage::Tree) {
            Stage::Blob(at) => {
                let blob = made()?;
                if let Some(slot) = self.blobs.get_mut(at) {
                    *slot = Some(blob);
                }
                self.making(at.saturating_add(1))
            }
            Stage::Tree => {
                let parents: [&str; 0] = [];
                let body =
                    json!({ "message": self.files.message(), "tree": made()?, "parents": parents });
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
    /// The flow that makes the GitHub branch `name` with no history, its
    /// first commit `files` and nothing else, however many they are, as
    /// [`create_orphan_branch`](Self::create_orphan_branch) makes one from
    /// a change.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is no name git gives a branch;
    /// [`Kind::BadPath`] where a path is not a file's; [`Kind::Empty`] where
    /// the message is blank or `files` holds none; [`Kind::TooMany`] where one
    /// is named twice; and [`Kind::Unsupported`] on GitLab and Forgejo.
    pub fn found_branch(&self, name: &str, files: &Files) -> Result<Founding, Error> {
        checked_files(self, name, files, None)?;
        branch_name(name)?;
        if files.held().next().is_none() {
            return Err(Error::new(Kind::Empty));
        }
        Ok(Founding {
            repository: self.clone(),
            branch: name.to_owned(),
            files: files.clone(),
            blobs: Vec::new(),
            stage: Stage::Tree,
        })
    }
}

#[cfg(test)]
mod tests;
