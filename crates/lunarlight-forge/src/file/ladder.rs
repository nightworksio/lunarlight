//! A commit of files written through GitHub's Git data API, one rung a
//! request: a blob of each file with content, a tree of them, a commit of
//! the tree, and the branch's reference at the commit.
//!
//! A change on a branch climbs it from the branch's head: its tree is made
//! on the head's, its commit has the head as its parent, and the branch is
//! moved on to it only where it is still at that head. A branch with no
//! history climbs it from nothing: its tree holds its files alone, its
//! commit has no parent, and its reference is made, which GitHub refuses
//! where it is there.

use lunarlight_http::{Method, Request, Response, Step};
use serde_json::{Value, json};

use super::{Change, Changed, Committed, HubSha, PLAIN, encoded, path_segments};
use crate::answer::{checked, json, written};
use crate::branch::HEADS;
use crate::error::Error;
use crate::repository::Repository;

/// The head a change is written on: its commit, the parent of the one
/// made, and its tree, the base of the one made.
#[derive(Debug)]
pub(super) struct Head {
    pub(super) commit: String,
    pub(super) tree: String,
}

/// Where a commit through the Git data API stands.
#[derive(Debug)]
enum Rung {
    /// The blob of the file of this index is made.
    Blob(usize),
    /// The tree is made.
    Tree,
    /// The commit is made.
    Commit,
    /// The branch's reference names the commit.
    Reference(String),
}

/// A commit through the Git data API, on a head or on nothing. The change
/// and the branch it is written for are handed to each step, so that the
/// flow that climbs it keeps them alone.
#[derive(Debug)]
pub(super) struct Ladder {
    head: Option<Head>,
    rung: Rung,
    tree: String,
    blobs: Vec<Option<String>>,
}

impl Ladder {
    /// The ladder of `change` on `head`, or with no history where there is
    /// none, and the request of its first rung: the blob of the first file
    /// with content, or the tree where none has any.
    pub(super) fn climbed(
        repository: &Repository,
        branch: &str,
        change: &Change,
        head: Option<Head>,
    ) -> (Self, Request) {
        let mut ladder = Self {
            head,
            rung: Rung::Tree,
            tree: String::new(),
            blobs: vec![None; change.files.len()],
        };
        let rung = Self::blob_from(change, 0);
        let request = ladder.go(repository, branch, change, rung);
        (ladder, request)
    }

    /// The request of `rung`, which is where the ladder stands after it.
    fn go(
        &mut self,
        repository: &Repository,
        branch: &str,
        change: &Change,
        rung: Rung,
    ) -> Request {
        let request = self.request_of(repository, branch, change, &rung);
        self.rung = rung;
        request
    }

    /// The rung of the first file from `at` on that writes a blob, or the
    /// tree where none is left.
    fn blob_from(change: &Change, at: usize) -> Rung {
        change
            .files
            .iter()
            .enumerate()
            .skip(at)
            .find(|(_, file)| file.content().is_some())
            .map_or(Rung::Tree, |(at, _)| Rung::Blob(at))
    }

    /// The request `rung` sends.
    fn request_of(
        &self,
        repository: &Repository,
        branch: &str,
        change: &Change,
        rung: &Rung,
    ) -> Request {
        match rung {
            Rung::Blob(at) => {
                let content = change
                    .files
                    .get(*at)
                    .and_then(Changed::content)
                    .unwrap_or_default();
                let body = json!({ "content": encoded(content), "encoding": "base64" });
                repository.sealed(Method::Post, "/git/blobs", &body)
            }
            Rung::Tree => {
                // A file with no blob is one the change removes.
                let entries: Vec<Value> = change
                    .files
                    .iter()
                    .zip(&self.blobs)
                    .map(|(file, blob)| {
                        json!({ "path": file.path(), "mode": PLAIN, "type": "blob", "sha": blob })
                    })
                    .collect();
                let body = match &self.head {
                    Some(head) => json!({ "base_tree": head.tree, "tree": entries }),
                    None => json!({ "tree": entries }),
                };
                repository.send(Method::Post, "/git/trees", &body)
            }
            Rung::Commit => {
                let parents: Vec<&str> =
                    self.head.iter().map(|head| head.commit.as_str()).collect();
                let body = json!({
                    "message": change.message,
                    "tree": self.tree,
                    "parents": parents,
                });
                repository.send(Method::Post, "/git/commits", &body)
            }
            Rung::Reference(commit) => match self.head {
                Some(_) => moved(repository, branch, commit, false),
                None => repository.send(
                    Method::Post,
                    "/git/refs",
                    &json!({ "ref": format!("{HEADS}{branch}"), "sha": commit }),
                ),
            },
        }
    }

    /// The step after `response` answered the rung the ladder stands at:
    /// the next rung's request, or the commit, once the branch names it.
    ///
    /// # Errors
    ///
    /// As the forge refuses, or answers what is not what it made: a
    /// reference moved on from the head, or made where it is there, as a
    /// [`Kind::Conflict`](crate::Kind::Conflict).
    pub(super) fn answer(
        &mut self,
        repository: &Repository,
        branch: &str,
        change: &Change,
        response: &Response,
    ) -> Result<Step<Committed>, Error> {
        let forge = repository.forge();
        let rung = std::mem::replace(&mut self.rung, Rung::Tree);
        let next = match rung {
            Rung::Blob(at) => {
                let blob: HubSha = json(checked(forge, response)?)?;
                if let Some(slot) = self.blobs.get_mut(at) {
                    *slot = Some(blob.sha);
                }
                Self::blob_from(change, at.saturating_add(1))
            }
            Rung::Tree => {
                let tree: HubSha = json(checked(forge, response)?)?;
                self.tree = tree.sha;
                Rung::Commit
            }
            Rung::Commit => {
                let commit: HubSha = json(checked(forge, response)?)?;
                Rung::Reference(commit.sha)
            }
            Rung::Reference(commit) => {
                written(forge, response)?;
                return Ok(Step::Done(Committed { commit }));
            }
        };
        Ok(Step::Send(self.go(repository, branch, change, next)))
    }
}

/// The request that moves `branch` on to `commit` through the Git data
/// API: only from a commit `commit` follows on from, unless `force` says
/// to move it wherever it is.
pub(crate) fn moved(repository: &Repository, branch: &str, commit: &str, force: bool) -> Request {
    repository.send(
        Method::Patch,
        &format!("/git/refs/heads/{}", path_segments(branch)),
        &json!({ "sha": commit, "force": force }),
    )
}
