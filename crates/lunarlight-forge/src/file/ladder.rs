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
//!
//! The Git data API moves a reference to any commit that follows on from
//! where it is, so by itself it would undo a branch set back to an older
//! commit while the change was made. So the branch is moved through GitHub's
//! GraphQL API, which compares it with the head, as
//! [`moving`] says. Every GitHub Enterprise Server GitHub
//! documents has the mutation, but a token may be let in to the REST API
//! alone, or a proxy pass no other. The read of the repository's node id,
//! which the mutation names it by, tells: where it is refused, the reference
//! is moved through the Git data API, which refuses a branch that moved on
//! and not one that was set back.

use lunarlight_http::{Method, Request, Response, Step};
use serde_json::{Value, json};

use super::{Change, Changed, Committed, HubSha, PLAIN, encoded, moving, path_segments};
use crate::answer::{checked, json, written};
use crate::api::Forge;
use crate::branch::HEADS;
use crate::error::{Error, Kind};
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
    /// The commit is made, and the repository read for its node id, which
    /// the branch is moved by where its head is compared.
    Identified(String),
    /// The branch is moved from the head alone, by the repository's node id,
    /// to the commit.
    Compared { id: String, commit: String },
    /// The move to the commit was not said to be made, for this reason, and
    /// the branch is read for what became of it.
    Unsaid(String, Box<Error>),
    /// The branch's reference names the commit, by the Git data API.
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
    /// with content that has none yet, or the tree where each has one.
    /// `blob` is that of the first file with content, where it is made
    /// already.
    pub(super) fn climbed(
        repository: &Repository,
        branch: &str,
        change: &Change,
        head: Option<Head>,
        mut blob: Option<String>,
    ) -> (Self, Request) {
        let mut ladder = Self {
            head,
            rung: Rung::Tree,
            tree: String::new(),
            blobs: change
                .files
                .iter()
                .map(|file| file.content().and_then(|_| blob.take()))
                .collect(),
        };
        let rung = ladder.unmade(change);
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

    /// The commit of the head it is climbed on: none, which no reference is
    /// at, where it is climbed from nothing.
    fn head_commit(&self) -> &str {
        self.head.as_ref().map_or("", |head| head.commit.as_str())
    }

    /// The rung of the first file with content that has no blob yet, or the
    /// tree where each has one.
    fn unmade(&self, change: &Change) -> Rung {
        change
            .files
            .iter()
            .zip(&self.blobs)
            .position(|(file, blob)| file.content().is_some() && blob.is_none())
            .map_or(Rung::Tree, Rung::Blob)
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
                blob(repository, content)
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
                let body = change.signed.onto(Forge::GitHub, body);
                repository.send(Method::Post, "/git/commits", &body)
            }
            Rung::Identified(_) | Rung::Unsaid(..) => moving::reading(repository, branch),
            Rung::Compared { id, commit } => {
                let head = self.head_commit();
                moving::onto(repository, id, branch, head, commit)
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
    /// reference that is not at the head, or made where it is there, as a
    /// [`Kind::Conflict`].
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
                self.unmade(change)
            }
            Rung::Tree => {
                let tree: HubSha = json(checked(forge, response)?)?;
                self.tree = tree.sha;
                Rung::Commit
            }
            Rung::Commit => {
                let commit: HubSha = json(checked(forge, response)?)?;
                match self.head {
                    Some(_) => Rung::Identified(commit.sha),
                    None => Rung::Reference(commit.sha),
                }
            }
            Rung::Identified(commit) => match moving::identified(response) {
                Ok(id) => Rung::Compared { id, commit },
                // The GraphQL API may answer later, and nothing is moved
                // meanwhile: only one that will not answer is done without.
                Err(error) if error.transient() => return Err(error),
                Err(_) => Rung::Reference(commit),
            },
            Rung::Compared { commit, .. } => match moving::unsaid(response) {
                None => return Ok(Step::Done(Committed { commit })),
                Some(unsaid) => Rung::Unsaid(commit, Box::new(unsaid)),
            },
            Rung::Unsaid(commit, unsaid) => {
                let head = self.head_commit();
                return moving::settled(head, commit, *unsaid, response)
                    .map(Step::Done)
                    .map_err(contested);
            }
            Rung::Reference(commit) => {
                written(forge, response)?;
                return Ok(Step::Done(Committed { commit }));
            }
        };
        Ok(Step::Send(self.go(repository, branch, change, next)))
    }
}

/// The request that makes a blob of `content`.
pub(super) fn blob(repository: &Repository, content: &[u8]) -> Request {
    let body = json!({ "content": encoded(content), "encoding": "base64" });
    repository.sealed(Method::Post, "/git/blobs", &body)
}

/// `error`, why a branch was not moved, with a move GitHub refused told as a
/// [`Kind::Conflict`], as the Git data API's own refusal of one is. GitHub may
/// answer the read after it as the branch was before another's write, so a
/// branch read at the head is no proof that it was not the head that differed.
fn contested(error: Error) -> Error {
    match error.reason() {
        Kind::Declined => error.told(Kind::Conflict),
        _ => error,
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
