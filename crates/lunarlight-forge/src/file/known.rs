//! Files written on a GitHub branch from what the caller knows of its head:
//! some of them, or its whole tree.
//!
//! A caller that has read a branch at a commit knows every file there, so
//! comparing each again by its revision asks what is known. It names the
//! commit instead, and the branch moves from that commit alone: what stood
//! at the head is what the caller knew, and a write made in between is
//! refused rather than lost.
//!
//! Both writes end in a mutation of GitHub's GraphQL API, which compares the
//! head itself: `createCommitOnBranch` by its `expectedHeadOid`
//! (<https://docs.github.com/en/graphql/reference/mutations>), and
//! `updateRefs` as [`moving`] says.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_http::{Flow, Method, Request, Response, Step};
use serde_json::{Value, json};

use super::author::{Author, Signed};
use super::graphed::{landed, writes};
use super::ladder::blob;
use super::{Committed, HubSha, PLAIN, checked_path, moving};
use crate::answer::{checked, json};
use crate::api::{Forge, github_alone};
use crate::branch::full_sha;
use crate::error::{Error, Kind};
use crate::issue::blank;
use crate::query::answered;
use crate::repository::{Repository, segment};

/// A file as it is to be: its path, and what it holds, or nothing where it
/// is to be gone.
#[derive(Clone, PartialEq, Eq)]
struct Held {
    path: String,
    content: Option<Vec<u8>>,
}

impl fmt::Debug for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Held")
            .field("path", &self.path)
            .field("content", &self.content.as_ref().map(Vec::len))
            .finish()
    }
}

/// Files as a commit is to leave them, whatever each held before, with the
/// commit's message: what [`Repository::commit_at`] and
/// [`Repository::replace_tree`] write from a head the caller knows.
///
/// Its `Debug` shows each file's content by its length alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Files {
    message: String,
    /// Each file as the commit is to leave it.
    left: Vec<Held>,
    /// Who the commit names.
    pub(super) signed: Signed,
}

impl Files {
    /// No files yet, to be committed with `message`.
    #[must_use]
    pub fn new(message: &str) -> Self {
        Self {
            message: message.to_owned(),
            left: Vec::new(),
            signed: Signed::default(),
        }
    }

    /// The same files, their commit saying `author` wrote it, in place of
    /// the token's account, where the write takes one, as
    /// [`Change::by`](super::Change::by) says.
    #[must_use]
    pub fn by(mut self, author: Author) -> Self {
        self.signed.author = Some(author);
        self
    }

    /// The same files, their commit saying `committer` committed it, where
    /// the write takes one, as
    /// [`Change::committed_by`](super::Change::committed_by) says.
    #[must_use]
    pub fn committed_by(mut self, committer: Author) -> Self {
        self.signed.committer = Some(committer);
        self
    }

    /// The same files, and one at `path` that holds `content`.
    #[must_use]
    pub fn hold(mut self, path: &str, content: impl Into<Vec<u8>>) -> Self {
        self.left.push(Held {
            path: path.to_owned(),
            content: Some(content.into()),
        });
        self
    }

    /// The same files, and none at `path`.
    #[must_use]
    pub fn remove(mut self, path: &str) -> Self {
        self.left.push(Held {
            path: path.to_owned(),
            content: None,
        });
        self
    }

    /// The commit's message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// How many files it names.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.left.len()
    }

    /// Whether it names no file.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.left.is_empty()
    }

    /// Each file that holds something, its path and what it holds.
    pub(super) fn held(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.left
            .iter()
            .filter_map(|file| Some((file.path.as_str(), file.content.as_deref()?)))
    }
}

/// The most bytes of a text written in a tree itself: a longer one is made
/// a blob of its own, so that no one file makes a request of a tree long.
pub const MOST_INLINE_TEXT: usize = 1 << 20;

/// The most bytes of text one request of a tree writes in it: the files past
/// it go in a tree made on that one, request by request, so a tree of any
/// size is made within what GitHub takes of one request.
pub const MOST_TREE_TEXT: usize = 4 << 20;

/// The most files one request of a tree names: those past it go in a tree
/// made on that one, as past [`MOST_TREE_TEXT`].
pub const MOST_TREE_ENTRIES: usize = 1_000;

/// `content` as a text a tree is written with, where it is one: UTF-8 with
/// no NUL, which not every reader of JSON keeps, and no longer than
/// [`MOST_INLINE_TEXT`].
fn inline(content: &[u8]) -> Option<&str> {
    if content.len() > MOST_INLINE_TEXT {
        return None;
    }
    std::str::from_utf8(content)
        .ok()
        .filter(|text| !text.contains('\0'))
}

/// What is made next of a tree of files alone.
#[derive(Debug)]
pub(super) enum Making {
    /// The blob of the file of this index, which is no text.
    Blob(usize),
    /// The tree of every file before this index, on the tree made before it
    /// where there is one.
    Tree(usize),
}

/// The request that makes the blob of the first of `files`, from `at` on,
/// that is no text, or the first part of their tree where none is left, with
/// each blob of `blobs`: a file that is text is written in the tree itself,
/// so that text alone is one request, or one for each [`MOST_TREE_TEXT`] of
/// it.
pub(super) fn making(
    repository: &Repository,
    files: &Files,
    blobs: &[Option<String>],
    at: usize,
) -> (Making, Request) {
    let next = files
        .held()
        .enumerate()
        .skip(at)
        .find(|(_, (_, content))| inline(content).is_none());
    if let Some((at, (_, content))) = next {
        return (Making::Blob(at), blob(repository, content));
    }
    let (end, request) = tree(repository, files, blobs, 0, None);
    (Making::Tree(end), request)
}

/// The request that makes the tree of `files` from `from` on, as many as one
/// request takes, on the tree `base` where it names one, with each blob of
/// `blobs`; and the index of the first file it leaves for the next.
pub(super) fn tree(
    repository: &Repository,
    files: &Files,
    blobs: &[Option<String>],
    from: usize,
    base: Option<&str>,
) -> (usize, Request) {
    let mut entries: Vec<Value> = Vec::new();
    let mut text = 0_usize;
    let mut end = from;
    for ((path, content), blob) in files.held().zip(blobs).skip(from) {
        let written = inline(content);
        let more = text.saturating_add(written.map_or(0, str::len));
        if !entries.is_empty() && (more > MOST_TREE_TEXT || entries.len() >= MOST_TREE_ENTRIES) {
            break;
        }
        entries.push(match written {
            Some(held) => json!({ "path": path, "mode": PLAIN, "type": "blob", "content": held }),
            None => json!({ "path": path, "mode": PLAIN, "type": "blob", "sha": blob }),
        });
        text = more;
        end = end.saturating_add(1);
    }
    let body = match base {
        Some(base) => json!({ "base_tree": base, "tree": entries }),
        None => json!({ "tree": entries }),
    };
    (end, repository.sealed(Method::Post, "/git/trees", &body))
}

/// The flow that writes [`Files`] on a GitHub branch as one commit made on
/// the head the caller names, in one request.
///
/// It is not said to be repeatable: sent twice, it is refused the second
/// time, as the branch is at the commit the first made.
#[derive(Debug)]
pub struct CommittingAt {
    request: Request,
}

impl Flow for CommittingAt {
    type Output = Committed;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the branch is not at the head named, and
    /// [`Kind::Missing`] where the repository or the branch is not there;
    /// [`Kind::Declined`] where GitHub refuses the commit for another
    /// reason, such as a rule of the branch or a file to remove that is not
    /// there, saying what GitHub said; [`Kind::Malformed`] where it answers
    /// no commit and says nothing; and as a query of the GraphQL API is
    /// refused.
    ///
    /// GitHub made no commit where the reason is one of the first three. Any
    /// other answer, such as a gateway's `502`, may come after it made the
    /// commit and moved the branch, as may none at all: the caller reads the
    /// branch to know.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        landed(response.status, &answered(Forge::GitHub, &response)?).map(Step::Done)
    }
}

/// Where a tree replaced stands.
#[derive(Debug)]
enum Stage {
    /// The repository's node id is read.
    Read,
    /// The blob of the file of this index is made.
    Blob(usize),
    /// The tree of the files before this index is made.
    Tree(usize),
    /// The commit is made.
    Commit,
    /// The branch is moved on to this commit.
    Move(String),
    /// The move to this commit was not said to be made, for this reason, and
    /// the branch is read for what became of it.
    Unsaid(String, Error),
}

/// The flow that replaces the whole tree of a GitHub branch in one commit
/// made on the head the caller names: the repository read for its node id, a
/// blob made of each file that is no text, the tree of every file, those that
/// are text written in it, the commit on the head, and the branch moved on to
/// it from that head alone.
///
/// GitHub does not say by what error it refuses a move from a head the
/// branch is not at, and an answer that is no refusal may come after the
/// branch moved. So any answer that does not say the branch moved is followed
/// by a read of the branch: at the commit it is moved, elsewhere another
/// moved it, and at the head the answer's own error stands.
///
/// Its requests that write are not said to be repeatable.
#[derive(Debug)]
pub struct Replacing {
    repository: Repository,
    branch: String,
    head: String,
    files: Files,
    /// The repository's node id, once it is read.
    id: String,
    /// The blob of each file that is no text, once it is made.
    blobs: Vec<Option<String>>,
    stage: Stage,
}

impl Replacing {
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
}

impl Flow for Replacing {
    type Output = Committed;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = Stage::Read;
        self.blobs = vec![None; self.files.held().count()];
        moving::reading(&self.repository, &self.branch)
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the branch is not at the head named, and
    /// [`Kind::Missing`] where the repository or the branch is not there;
    /// [`Kind::Declined`] where GitHub refuses to move the branch for
    /// another reason, such as a rule of it, saying what GitHub said; and as
    /// the forge refuses a request, or answers what is not what it made.
    ///
    /// The branch is moved by the last request that writes, so no error
    /// before it moved the branch, and none that is [`Kind::Declined`] did.
    /// Two things stay unknown after it. Another error stands where the
    /// branch was read at the head, or was not read either: GitHub may
    /// answer that read as the branch was before a move it has just made, so
    /// the caller reads the branch again to know. And a [`Kind::Conflict`]
    /// may be of a branch that was moved to the commit and then on from it,
    /// where the commit is in the branch's history. Where nothing answers
    /// the request that moves the branch, the flow is not asked to go on,
    /// and the caller reads the branch as well.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let made = || -> Result<String, Error> {
            let made: HubSha = json(checked(Forge::GitHub, &response)?)?;
            Ok(made.sha)
        };
        let next = match std::mem::replace(&mut self.stage, Stage::Read) {
            Stage::Read => {
                self.id = moving::identified(&response)?;
                self.making(0)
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
                let body = json!({
                    "message": self.files.message, "tree": made, "parents": [self.head],
                });
                let body = self.files.signed.onto(Forge::GitHub, body);
                self.stage = Stage::Commit;
                self.repository.send(Method::Post, "/git/commits", &body)
            }
            Stage::Commit => {
                let commit = made()?;
                let (id, head) = (&self.id, &self.head);
                let request = moving::onto(&self.repository, id, &self.branch, head, &commit);
                self.stage = Stage::Move(commit);
                request
            }
            Stage::Move(commit) => {
                let Some(unsaid) = moving::unsaid(&response) else {
                    return Ok(Step::Done(Committed { commit }));
                };
                self.stage = Stage::Unsaid(commit, unsaid);
                moving::reading(&self.repository, &self.branch)
            }
            Stage::Unsaid(commit, unsaid) => {
                return moving::settled(&self.head, commit, unsaid, &response).map(Step::Done);
            }
        };
        Ok(Step::Send(next))
    }
}

impl Repository {
    /// The flow that writes `files` on the GitHub branch `branch` as one
    /// commit made on `head`, the commit the caller read the branch at, in
    /// one request whatever the files: each file it holds is made or
    /// replaced, each it removes is gone, and every other stays as it is.
    ///
    /// No file is compared, as the caller knows what each held at `head`:
    /// the branch is moved from `head` alone, so a write made since is a
    /// [`Kind::Conflict`] and not written over. A caller that does not know
    /// the head writes a [`Change`](super::Change), which names what it
    /// expects of each file.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `branch` names nothing, or `head` is not a
    /// commit's full sha in lower case; [`Kind::BadPath`] where a path is
    /// not a file's; [`Kind::Empty`] where the message is blank or no file is
    /// named; [`Kind::TooMany`] where one is named twice; and
    /// [`Kind::Unsupported`] on GitLab and Forgejo, neither of whose APIs
    /// compares a branch's head before it writes, and where the files name
    /// an author or a committer, which GitHub's GraphQL API does not take.
    pub fn commit_at(
        &self,
        branch: &str,
        files: &Files,
        head: &str,
    ) -> Result<CommittingAt, Error> {
        checked_files(self, branch, files, Some(head))?;
        files.signed.unnamed()?;
        let named = files
            .left
            .iter()
            .map(|file| (file.path.as_str(), file.content.as_deref()));
        Ok(CommittingAt {
            request: writes(self, branch, &files.message, head, named),
        })
    }

    /// The flow that replaces the whole tree of the GitHub branch `branch`
    /// with `files` in one commit made on `head`, the commit the caller read
    /// the branch at: every file the branch held that `files` does not hold
    /// is gone, and each it holds is a plain file.
    ///
    /// The files that are text go in one request together, or one for each
    /// [`MOST_TREE_TEXT`] of them or [`MOST_TREE_ENTRIES`] files, each tree
    /// made on the one before; each other file, and each text longer than
    /// [`MOST_INLINE_TEXT`], is a request of its own. As
    /// [`commit_at`](Self::commit_at), it compares no file and moves the
    /// branch from `head` alone, so a write made since
    /// is a [`Kind::Conflict`] and not written over. The commit is made where
    /// the tree is the one the head holds too.
    ///
    /// # Errors
    ///
    /// As [`commit_at`](Self::commit_at) refuses, but for an author or a
    /// committer, which it names, as [`Change::by`](super::Change::by) is
    /// refused; and [`Kind::Empty`] where `files` holds none, as GitHub
    /// makes no empty tree.
    pub fn replace_tree(
        &self,
        branch: &str,
        files: &Files,
        head: &str,
    ) -> Result<Replacing, Error> {
        checked_files(self, branch, files, Some(head))?;
        files.signed.checked(Forge::GitHub)?;
        if files.held().next().is_none() {
            return Err(Error::new(Kind::Empty));
        }
        Ok(Replacing {
            repository: self.clone(),
            branch: branch.to_owned(),
            head: head.to_owned(),
            files: files.clone(),
            id: String::new(),
            blobs: Vec::new(),
            stage: Stage::Read,
        })
    }
}

/// That `files` can be written on `branch` of `repository`, from `head`
/// where the write names one.
///
/// # Errors
///
/// As [`Repository::commit_at`] says.
pub(super) fn checked_files(
    repository: &Repository,
    branch: &str,
    files: &Files,
    head: Option<&str>,
) -> Result<(), Error> {
    checked_known(branch, files, head)?;
    github_alone(repository.forge())
}

/// That `files` can be written on `branch` of any forge, from `head` where
/// the write names one.
///
/// # Errors
///
/// As [`Repository::commit_at`] says, but on any forge.
pub(super) fn checked_known(branch: &str, files: &Files, head: Option<&str>) -> Result<(), Error> {
    segment(branch)?;
    if head.is_some_and(|head| !full_sha(head)) {
        return Err(Error::new(Kind::BadName));
    }
    if files.is_empty() || blank(&files.message) {
        return Err(Error::new(Kind::Empty));
    }
    let mut paths = BTreeSet::new();
    for file in &files.left {
        if !paths.insert(checked_path(&file.path)?) {
            return Err(Error::new(Kind::TooMany));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
