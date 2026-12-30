//! Files on a branch: one read with what a write names to replace it and
//! the `ETag` it was answered with, and a change of one file or several
//! written as one commit, compare-and-set.
//!
//! A write names what it expects of each file: that none is there, or the
//! revision it replaces or removes. The forge compares that with what the
//! branch holds and refuses where they differ, which is the compare-and-set.
//! A blob sha is the hash of a file's content, so a file written back as it
//! was carries the sha it had before: a caller that must tell every write
//! from every other writes something new into each, such as a count or a
//! random id beside its value.

use std::fmt;

use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_http::{
    Flow, Method, Request, Response, Step, TooLong, Validators, encode_segment, is_segment_value,
    status,
};
use lunarlight_secret::SecretText;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::answer::{checked, json, number, written};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::issue::blank;
use crate::repository::{MOST_NAME, Repository, queried, segment};

mod author;
#[cfg(any(feature = "contents", feature = "graphql"))]
mod empty;
#[cfg(feature = "graphql")]
mod founding;
#[cfg(feature = "graphql")]
mod graphed;
#[cfg(feature = "graphql")]
mod known;
mod ladder;
#[cfg(feature = "graphql")]
mod many;
mod moving;
#[cfg(feature = "contents")]
mod orphan;
#[cfg(feature = "contents")]
mod set;
mod swap;
#[cfg(feature = "graphql")]
mod texts;

use author::Signed;
pub(crate) use ladder::moved;
use ladder::{Head, Ladder};

pub use author::Author;
#[cfg(feature = "graphql")]
pub use founding::Founding;
#[cfg(feature = "graphql")]
pub use graphed::CommittingGraphed;
#[cfg(feature = "graphql")]
pub use known::{
    CommittingAt, Files, MOST_INLINE_TEXT, MOST_TREE_ENTRIES, MOST_TREE_TEXT, Replacing,
};
#[cfg(feature = "graphql")]
pub use many::{FileRead, ReadingFiles};
#[cfg(feature = "contents")]
pub use orphan::{Ensured, Ensuring, Orphaning};
#[cfg(feature = "contents")]
pub use set::{MOST_WRITTEN, Wanted, WriteError, Writing};
pub use swap::MovingFrom;
#[cfg(feature = "graphql")]
pub use texts::{FileAt, MOST_TEXTS, ReadingTexts};

/// The most bytes of a file's path read: as long a path as git and the
/// file systems it checks out to take.
pub const MOST_FILE_PATH: usize = 4096;

/// The most files one change writes. Each is a request of its own on
/// GitHub, which takes several only through its Git data API, so a change
/// stays one a person would review.
pub const MOST_CHANGED: usize = 100;

/// GitHub's media type of a blob's bytes as they are, which it answers for
/// a blob of up to 100 MB where its JSON answer holds none of them.
pub(crate) const GITHUB_RAW: &str = "application/vnd.github.raw+json";

/// What GitLab names the default branch by, where a read must name a
/// reference and the caller names none.
pub(crate) const HEAD: &str = "HEAD";

/// The mode of a plain file, which a file GitHub's Git data API writes is.
const PLAIN: &str = "100644";

/// What a write names to replace or remove a file, as its forge compares
/// it: the file's blob sha on GitHub and Forgejo; on GitLab the last
/// commit that changed it, which GitLab's writes compare in place of a
/// blob sha.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Revision(String);

impl Revision {
    /// The revision `text`, as a [`File`] read gave it or a caller kept it.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A file on a branch, as the forge holds it.
///
/// Its `Debug` shows its content by its length alone: a file may hold
/// anything, a credential among it.
#[derive(Clone, PartialEq, Eq)]
pub struct File {
    path: String,
    sha: String,
    revision: Revision,
    content: Vec<u8>,
    etag: Option<String>,
}

impl File {
    /// Its path, from the repository's root.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The sha of its blob, the hash of its content.
    #[must_use]
    pub fn sha(&self) -> &str {
        &self.sha
    }

    /// What a write names to replace or remove it.
    #[must_use]
    pub const fn revision(&self) -> &Revision {
        &self.revision
    }

    /// Its bytes.
    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }

    /// Its bytes, taken.
    #[must_use]
    pub fn into_content(self) -> Vec<u8> {
        self.content
    }

    /// The `ETag` the forge answered it with, where it answered one a
    /// request can carry back: a caller that reads the file again by its
    /// bytes alone asks [`raw`](Repository::raw) conditional on it.
    #[must_use]
    pub fn etag(&self) -> Option<&str> {
        self.etag.as_deref()
    }
}

impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("File")
            .field("path", &self.path)
            .field("sha", &self.sha)
            .field("revision", &self.revision)
            .field("content", &format_args!("{} bytes", self.content.len()))
            .field("etag", &self.etag)
            .finish()
    }
}

/// One file a [`Change`] writes, and what it expects of it.
#[derive(Clone, PartialEq, Eq)]
enum Changed {
    /// Made where no file is.
    Create { path: String, content: Vec<u8> },
    /// Replacing the file at its revision.
    Update {
        path: String,
        content: Vec<u8>,
        revision: Revision,
    },
    /// Removing the file at its revision.
    Delete { path: String, revision: Revision },
}

impl Changed {
    fn path(&self) -> &str {
        match self {
            Self::Create { path, .. } | Self::Update { path, .. } | Self::Delete { path, .. } => {
                path
            }
        }
    }

    /// The bytes it writes, where it writes any.
    fn content(&self) -> Option<&[u8]> {
        match self {
            Self::Create { content, .. } | Self::Update { content, .. } => Some(content),
            Self::Delete { .. } => None,
        }
    }

    /// The revision it expects, where it expects a file there.
    const fn revision(&self) -> Option<&Revision> {
        match self {
            Self::Create { .. } => None,
            Self::Update { revision, .. } | Self::Delete { revision, .. } => Some(revision),
        }
    }

    /// The word each forge has for what it does: GitLab's action and
    /// Forgejo's operation.
    const fn word(&self) -> &'static str {
        match self {
            Self::Create { .. } => "create",
            Self::Update { .. } => "update",
            Self::Delete { .. } => "delete",
        }
    }
}

impl fmt::Debug for Changed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct(self.word());
        shown.field("path", &self.path());
        if let Some(content) = self.content() {
            shown.field("content", &format_args!("{} bytes", content.len()));
        }
        if let Some(revision) = self.revision() {
            shown.field("revision", revision);
        }
        shown.finish()
    }
}

/// Files written on a branch as one commit, with its message: each made,
/// replaced or removed only where the branch holds what it expects.
///
/// Its `Debug` shows each file's content by its length alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    message: String,
    files: Vec<Changed>,
    signed: Signed,
}

impl Change {
    /// A change of no files yet, to be committed with `message`.
    #[must_use]
    pub fn new(message: &str) -> Self {
        Self {
            message: message.to_owned(),
            files: Vec::new(),
            signed: Signed::default(),
        }
    }

    /// The same change, its commit saying `author` wrote it, in place of
    /// the token's account: on GitHub's REST API, GitLab's and Forgejo's.
    #[must_use]
    pub fn by(mut self, author: Author) -> Self {
        self.signed.author = Some(author);
        self
    }

    /// The same change, its commit saying `committer` committed it, in
    /// place of the token's account: on GitHub's REST API and Forgejo's.
    #[must_use]
    pub fn committed_by(mut self, committer: Author) -> Self {
        self.signed.committer = Some(committer);
        self
    }

    /// Who its commit says wrote it, where it names anyone.
    #[must_use]
    pub const fn author(&self) -> Option<&Author> {
        self.signed.author.as_ref()
    }

    /// Who its commit says committed it, where it names anyone.
    #[must_use]
    pub const fn committer(&self) -> Option<&Author> {
        self.signed.committer.as_ref()
    }

    /// The same change, making a file at `path` that holds `content`,
    /// where no file is.
    #[must_use]
    pub fn create(mut self, path: &str, content: impl Into<Vec<u8>>) -> Self {
        self.files.push(Changed::Create {
            path: path.to_owned(),
            content: content.into(),
        });
        self
    }

    /// The same change, replacing the file at `path` with `content`, where
    /// it is still at `revision`.
    #[must_use]
    pub fn update(mut self, path: &str, content: impl Into<Vec<u8>>, revision: Revision) -> Self {
        self.files.push(Changed::Update {
            path: path.to_owned(),
            content: content.into(),
            revision,
        });
        self
    }

    /// The same change, removing the file at `path`, where it is still at
    /// `revision`.
    #[must_use]
    pub fn delete(mut self, path: &str, revision: Revision) -> Self {
        self.files.push(Changed::Delete {
            path: path.to_owned(),
            revision,
        });
        self
    }

    /// Its message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// How many files it writes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether it writes no file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The path of each file it writes, in the order each was named: for a
    /// caller that keeps some of a branch's paths for its own, to know a
    /// change keeps out of them.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(Changed::path)
    }
}

/// What a change came to: the commit it made on the branch.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Committed {
    commit: String,
}

impl Committed {
    /// The sha of the commit it made.
    #[must_use]
    pub fn commit(&self) -> &str {
        &self.commit
    }
}

/// `path`, a file's, where each forge reads it: names joined by `/`.
///
/// # Errors
///
/// [`Kind::BadPath`] where it is empty, longer than [`MOST_FILE_PATH`],
/// starts or ends with `/`, or holds an empty, `.` or `..` name, or a NUL.
pub(crate) fn checked_path(path: &str) -> Result<&str, Error> {
    let named = path
        .split('/')
        .all(|name| is_segment_value(name) && !name.contains('\0'));
    if path.len() > MOST_FILE_PATH || !named {
        return Err(Error::new(Kind::BadPath));
    }
    Ok(path)
}

/// `path` as the path of a URL, each of its names one segment.
pub(crate) fn path_segments(path: &str) -> String {
    path.split('/')
        .map(encode_segment)
        .collect::<Vec<_>>()
        .join("/")
}

/// `bytes` as the base64 every forge takes a file's content in.
fn encoded(bytes: &[u8]) -> String {
    encode_base64(bytes)
}

/// The bytes `text` holds as base64, which GitHub breaks into lines.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not base64.
fn decoded(text: &str) -> Result<Vec<u8>, Error> {
    let joined: String = text.chars().filter(|c| !matches!(c, '\n' | '\r')).collect();
    decode_base64(&joined).ok_or_else(|| Error::new(Kind::Malformed))
}

/// `content`, whose length the forge said was `size`.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is another length.
fn sized(content: Vec<u8>, size: u64) -> Result<Vec<u8>, Error> {
    if u64::try_from(content.len()).ok() != Some(size) {
        return Err(Error::new(Kind::Malformed));
    }
    Ok(content)
}

/// What is at a path, as GitHub's and Forgejo's contents API answers it.
#[derive(Deserialize)]
struct HubContent {
    #[serde(rename = "type")]
    kind: String,
    sha: String,
    #[serde(deserialize_with = "number")]
    size: u64,
    content: Option<String>,
}

/// A file, as GitLab's repository files API answers it.
#[derive(Deserialize)]
struct LabFile {
    blob_id: String,
    last_commit_id: String,
    #[serde(deserialize_with = "number")]
    size: u64,
    encoding: String,
    content: String,
}

/// The file the contents API answered with, or the sha and size of one it
/// answered without its bytes.
enum Read {
    Whole(File),
    Without { sha: String, size: u64 },
}

/// What GitHub's or Forgejo's contents API answered for `path`.
fn hub(path: &str, body: &[u8]) -> Result<Read, Error> {
    let value: Value = json(body)?;
    if value.is_array() {
        return Err(Error::new(Kind::NotAFile));
    }
    // Read again from its bytes, where a member written twice is refused, as
    // in every other answer: a value has kept the last of them alone.
    let content: HubContent = json(body)?;
    if content.kind != "file" {
        return Err(Error::new(Kind::NotAFile));
    }
    let text = content.content.unwrap_or_default();
    if text.is_empty() && content.size > 0 {
        return Ok(Read::Without {
            sha: content.sha,
            size: content.size,
        });
    }
    Ok(Read::Whole(File {
        path: path.to_owned(),
        revision: Revision(content.sha.clone()),
        sha: content.sha,
        content: sized(decoded(&text)?, content.size)?,
        etag: None,
    }))
}

/// What GitLab's repository files API answered for `path`.
fn lab(path: &str, body: &[u8]) -> Result<File, Error> {
    let file: LabFile = json(body)?;
    if file.encoding != "base64" {
        return Err(Error::new(Kind::Malformed));
    }
    Ok(File {
        path: path.to_owned(),
        sha: file.blob_id,
        revision: Revision(file.last_commit_id),
        content: sized(decoded(&file.content)?, file.size)?,
        etag: None,
    })
}

/// The flow that reads a file on a branch: it, or nothing where there is no
/// such file, branch or repository, or none the token is shown.
///
/// Where GitHub's answer holds none of the file's bytes, as it holds none
/// of a file past 1 MB, they are asked of its blob, by the sha that answer
/// gave, so they are the bytes of that sha and of no later write, and the
/// file carries the `ETag` of the answer that gave it.
#[derive(Clone, Debug)]
pub struct ReadFile {
    repository: Repository,
    path: String,
    request: Request,
    blob: Option<(String, u64, Option<String>)>,
}

impl Flow for ReadFile {
    type Output = Option<File>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.blob = None;
        self.request.clone()
    }

    /// # Errors
    ///
    /// Where the forge refuses, answers what is too long or not a file's
    /// contents, or holds other than a file at the path: [`Kind::NotAFile`].
    /// Forgejo answers none of the bytes of a file past its operator's
    /// `[api] DEFAULT_MAX_BLOB_SIZE`, which is [`Kind::TooLong`].
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        if let Some((sha, size, etag)) = self.blob.take() {
            let content = sized(checked(forge, &response)?.to_vec(), size)?;
            return Ok(Step::Done(Some(File {
                path: self.path.clone(),
                revision: Revision(sha.clone()),
                sha,
                content,
                etag,
            })));
        }
        if response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        let etag = Validators::of(&response).etag().map(ToOwned::to_owned);
        let body = checked(forge, &response)?;
        let read = match forge {
            Forge::GitLab => Read::Whole(lab(&self.path, body)?),
            Forge::GitHub | Forge::Forgejo => hub(&self.path, body)?,
        };
        match read {
            Read::Whole(file) => Ok(Step::Done(Some(File { etag, ..file }))),
            Read::Without { sha, size } => {
                // Forgejo leaves out what its operator's limit holds back, and no limit of
                // ours held; GitHub's blob is past the most this reads, which held.
                if forge != Forge::GitHub {
                    return Err(Error::new(Kind::TooLong));
                }
                let most = self.repository.api().read_within().most_answer();
                if u64::try_from(most).is_ok_and(|most| size > most) {
                    return Err(Error::from(TooLong::new(most)));
                }
                let blob = self
                    .repository
                    .get(&format!("/git/blobs/{}", encode_segment(&sha)))
                    .replacing("Accept", SecretText::plain(GITHUB_RAW));
                self.blob = Some((sha, size, etag));
                Ok(Step::Send(blob))
            }
        }
    }
}

/// A commit, as GitHub's and Forgejo's contents API answer one they made.
#[derive(Deserialize)]
struct HubWritten {
    commit: HubSha,
}

/// An object GitHub or Forgejo named by its sha.
#[derive(Deserialize)]
struct HubSha {
    sha: String,
}

/// A commit, as GitLab's commits API answers one it made.
#[derive(Deserialize)]
struct LabCommitted {
    id: String,
}

/// The commit `forge` answered it made.
fn committed(forge: Forge, body: &[u8]) -> Result<Committed, Error> {
    let commit = match forge {
        Forge::GitLab => json::<LabCommitted>(body)?.id,
        Forge::GitHub | Forge::Forgejo => json::<HubWritten>(body)?.commit.sha,
    };
    Ok(Committed { commit })
}

/// A branch, as GitHub answers one: its head and the tree it holds.
#[derive(Deserialize)]
struct HubBranch {
    commit: HubHead,
}

#[derive(Deserialize)]
struct HubHead {
    sha: String,
    commit: HubTree,
}

#[derive(Deserialize)]
struct HubTree {
    tree: HubSha,
}

/// Where a change written through GitHub's Git data API stands: each step
/// is one request, the branch's head read, the first file's blob made, each
/// file compared at the head, and then the commit made on it through the Git
/// data API, which moves the branch on to it only where it is still at that
/// head.
#[derive(Debug)]
enum Stage {
    /// The one request of a change the forge takes whole.
    Whole,
    /// The branch's head is read.
    Branch,
    /// The commit the caller names as the head, read for its tree.
    Pinned(String),
    /// The blob of the first file with content is made: nothing names it
    /// until the commit does, so a token that may not write is refused
    /// before each file is compared, and the branch holds what it held.
    Tried(Head),
    /// The file of this index is compared with what it expects at the head,
    /// the blob of the first file with content made, where there is one.
    Compared(usize, Head, Option<String>),
    /// The commit is made on the head.
    Climbing(Ladder),
}

/// The flow that writes a [`Change`] on a branch as one commit: the forge's
/// contents API for one file on GitHub and Forgejo, GitLab's commits API,
/// Forgejo's for several files, and GitHub's Git data API for several,
/// whose files are compared at the branch's head and whose commit moves
/// the branch on from that head alone.
///
/// Each file is compared in a request of its own there. So where the change
/// writes content, the blob of its first file is made before they are: a
/// token that may read and not write is refused at once, and not after as
/// many requests as the change has files.
///
/// GitHub's Git data API compares no head: it moves a branch to any commit
/// that follows on from where it is, one set back to an older commit since it
/// was read among them. So GitHub's GraphQL API is asked to move it. Where
/// that API refuses the token, or is not there, the Git data API moves it
/// after all, and a branch set back while the change was made is moved
/// forward again, over the commit it was set back to.
///
/// Its requests are not said to be repeatable: sent twice, a change that
/// expects no file there is refused the second time.
#[derive(Debug)]
pub struct Committing {
    repository: Repository,
    branch: String,
    change: Change,
    first: Request,
    /// The commit the caller read the branch at, where it names one.
    pinned: Option<String>,
    stage: Stage,
}

/// A commit, as GitHub's Git data API answers one: the tree it holds.
#[derive(Deserialize)]
struct HubPinned {
    tree: HubSha,
}

impl Committing {
    /// The request after the branch's `head` is known: the blob of the first
    /// file with content, or where the change writes none, the compare of its
    /// first file.
    fn begin(&mut self, head: Head) -> Request {
        let content = self.change.files.iter().find_map(Changed::content);
        match content.map(|content| ladder::blob(&self.repository, content)) {
            Some(request) => {
                self.stage = Stage::Tried(head);
                request
            }
            None => self.compare(0, head, None),
        }
    }

    /// The request that compares the file of index `at` at `head`, which is
    /// where the flow stands after it, with the first `blob` made kept.
    fn compare(&mut self, at: usize, head: Head, blob: Option<String>) -> Request {
        let path = self.change.files.get(at).map_or("", Changed::path);
        let request = self.repository.get(&format!(
            "/contents/{}?ref={}",
            path_segments(path),
            encode_segment(&head.commit)
        ));
        self.stage = Stage::Compared(at, head, blob);
        request
    }

    /// Whether `response` shows the file of index `at` as the change
    /// expects it at the branch's head.
    fn holds(&self, at: usize, response: &Response) -> Result<bool, Error> {
        let forge = self.repository.forge();
        let expected = self.change.files.get(at).and_then(Changed::revision);
        if response.status == status::NOT_FOUND {
            return Ok(expected.is_none());
        }
        let body = checked(forge, response)?;
        let Some(expected) = expected else {
            return Ok(false);
        };
        let value: Value = json(body)?;
        Ok(value.get("type").and_then(Value::as_str) == Some("file")
            && value.get("sha").and_then(Value::as_str) == Some(expected.as_str()))
    }
}

impl Flow for Committing {
    type Output = Committed;
    type Error = Error;

    fn start(&mut self) -> Request {
        let several = self.repository.forge() == Forge::GitHub && self.change.files.len() >= 2;
        if !several {
            self.stage = Stage::Whole;
            return self.first.clone();
        }
        // A commit never changes, so its tree is read as it is whatever
        // GitHub answers of the branch meanwhile.
        if let Some(head) = &self.pinned {
            self.stage = Stage::Pinned(head.clone());
            let head = encode_segment(head);
            return self.repository.get(&format!("/git/commits/{head}"));
        }
        self.stage = Stage::Branch;
        let branch = encode_segment(&self.branch);
        self.repository.get(&format!("/branches/{branch}"))
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the branch holds other than the change
    /// expects, naming the file that differs where the files are compared
    /// one by one, or moved on while it was written; [`Kind::Missing`]
    /// where the repository or the branch is not there; and as the forge
    /// refuses, or answers what is not what it made.
    ///
    /// An answer that is no refusal of the last request that writes, such as
    /// a gateway's `502`, may come after the branch moved. GitHub's branch is
    /// read after it where its GraphQL API was asked to move it, and the
    /// error stands where that finds the head, or finds nothing. The caller
    /// reads the branch to know, as after a request nothing answers.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        let stage = std::mem::replace(&mut self.stage, Stage::Whole);
        match stage {
            Stage::Whole => Ok(Step::Done(committed(forge, written(forge, &response)?)?)),
            Stage::Branch => {
                let branch: HubBranch = json(written(forge, &response)?)?;
                let head = Head {
                    commit: branch.commit.sha,
                    tree: branch.commit.commit.tree.sha,
                };
                Ok(Step::Send(self.begin(head)))
            }
            Stage::Pinned(commit) => {
                let pinned: HubPinned = json(written(forge, &response)?)?;
                let head = Head {
                    commit,
                    tree: pinned.tree.sha,
                };
                Ok(Step::Send(self.begin(head)))
            }
            Stage::Tried(head) => {
                let blob: HubSha = json(checked(forge, &response)?)?;
                Ok(Step::Send(self.compare(0, head, Some(blob.sha))))
            }
            Stage::Compared(at, head, blob) => {
                if !self.holds(at, &response)? {
                    let path = self.change.files.get(at).map_or("", Changed::path);
                    return Err(Error::new(Kind::Conflict).of_file(path));
                }
                let next = at.saturating_add(1);
                if next < self.change.files.len() {
                    return Ok(Step::Send(self.compare(next, head, blob)));
                }
                let (ladder, request) = Ladder::climbed(
                    &self.repository,
                    &self.branch,
                    &self.change,
                    Some(head),
                    blob,
                );
                self.stage = Stage::Climbing(ladder);
                Ok(Step::Send(request))
            }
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
    /// The flow that reads the file at `path` on `branch`, a branch, a tag
    /// or a commit, with what a write names to replace it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `branch` is empty or longer than is read, and
    /// [`Kind::BadPath`] where `path` is not a file's path.
    pub fn file(&self, branch: &str, path: &str) -> Result<ReadFile, Error> {
        self.file_at(path, Some(branch))
    }

    /// The flow that reads the file at `path` at `reference`, a branch, a
    /// tag or a commit, or on the default branch where it names none, with
    /// what a write names to replace it, as [`file`](Self::file) reads it:
    /// GitHub and Forgejo are asked with no reference, and GitLab, which
    /// must be asked one, for its `HEAD`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `reference` is empty or longer than is
    /// read, and [`Kind::BadPath`] where `path` is not a file's path.
    pub fn file_at(&self, path: &str, reference: Option<&str>) -> Result<ReadFile, Error> {
        let path = checked_path(path)?;
        let reference = reference.map(queried).transpose()?;
        let tail = match (self.forge(), reference) {
            (Forge::GitLab, reference) => format!(
                "/repository/files/{}?ref={}",
                encode_segment(path),
                reference.as_deref().unwrap_or(HEAD)
            ),
            (Forge::GitHub | Forge::Forgejo, Some(reference)) => {
                format!("/contents/{}?ref={reference}", path_segments(path))
            }
            (Forge::GitHub | Forge::Forgejo, None) => format!("/contents/{}", path_segments(path)),
        };
        Ok(ReadFile {
            repository: self.clone(),
            path: path.to_owned(),
            request: self.get(&tail),
            blob: None,
        })
    }

    /// The flow that writes `change` on `branch` as one commit, each of its
    /// files compared with what it expects.
    ///
    /// GitHub takes one file through its contents API and several through
    /// its Git data API, which writes each file as a plain file, and moves
    /// the branch as [`Committing`] says; Forgejo
    /// takes one through its contents API and several through its own API
    /// of changed files; GitLab takes any through its commits API.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `branch` names nothing, a revision is empty
    /// or longer than is read, or an author is not as git writes one;
    /// [`Kind::BadPath`] where a path is not a file's; [`Kind::Empty`] where
    /// the message is blank, the change writes no file or an author is blank; [`Kind::TooMany`] where it
    /// writes more than [`MOST_CHANGED`] files or one twice; and
    /// [`Kind::Unsupported`] where it names a committer on GitLab.
    pub fn commit_files(&self, branch: &str, change: &Change) -> Result<Committing, Error> {
        let first = checked_change(branch, change)?;
        change.signed.checked(self.forge())?;
        Ok(Committing {
            first: self.whole(branch, change, first),
            repository: self.clone(),
            branch: branch.to_owned(),
            change: change.clone(),
            pinned: None,
            stage: Stage::Whole,
        })
    }

    /// The flow that writes `change` on `branch` as one commit made on
    /// `head`, the commit the caller read the branch at, as
    /// [`commit_files`](Self::commit_files) writes one.
    ///
    /// GitHub may answer a read of a branch with the head it had before a
    /// write it has just taken. A commit of several files that started
    /// from that answer would compare its files at a commit the caller
    /// did not read, and be refused. So the caller that knows the head
    /// names it: the commit's tree is read from the commit itself, which
    /// never changes, each file is compared at it, and the branch is moved
    /// on only where it is still at it. A branch that moved on from `head`
    /// is a [`Kind::Conflict`], as one that moved on while it was written.
    ///
    /// Only GitHub's commit of several files starts from a head: every
    /// other write compares its files in the commit itself, and is written
    /// as [`commit_files`](Self::commit_files) writes it, whatever `head`
    /// names.
    ///
    /// # Errors
    ///
    /// As [`commit_files`](Self::commit_files), and [`Kind::BadName`]
    /// where `head` is empty, `.` or `..`, or longer than is read.
    pub fn commit_files_from(
        &self,
        branch: &str,
        change: &Change,
        head: &str,
    ) -> Result<Committing, Error> {
        segment(head)?;
        let mut flow = self.commit_files(branch, change)?;
        flow.pinned = Some(head.to_owned());
        Ok(flow)
    }

    /// The one request that writes `change` on `branch`, where the forge
    /// takes it whole; on GitHub, of its `first` file alone, which is all
    /// it writes where it is the one file the change writes.
    fn whole(&self, branch: &str, change: &Change, first: &Changed) -> Request {
        let message = change.message.as_str();
        match self.forge() {
            Forge::GitLab => {
                let actions: Vec<Value> = change
                    .files
                    .iter()
                    .map(|file| {
                        let named = [("action", file.word()), ("file_path", file.path())];
                        let written = file.content().map(encoded);
                        let content = written
                            .as_deref()
                            .into_iter()
                            .flat_map(|written| [("content", written), ("encoding", "base64")]);
                        let revision = file.revision().map(|r| ("last_commit_id", r.as_str()));
                        object(named.into_iter().chain(content).chain(revision))
                    })
                    .collect();
                let body =
                    json!({ "branch": branch, "commit_message": message, "actions": actions });
                let body = change.signed.onto(Forge::GitLab, body);
                self.sealed(Method::Post, "/repository/commits", &body)
            }
            Forge::Forgejo if change.files.len() > 1 => {
                let files: Vec<Value> = change
                    .files
                    .iter()
                    .map(|file| {
                        let named = [("operation", file.word()), ("path", file.path())];
                        let written = file.content().map(encoded);
                        let content = written.as_deref().map(|written| ("content", written));
                        let revision = file.revision().map(|r| ("sha", r.as_str()));
                        object(named.into_iter().chain(content).chain(revision))
                    })
                    .collect();
                let body = json!({ "branch": branch, "message": message, "files": files });
                let body = change.signed.onto(Forge::Forgejo, body);
                self.sealed(Method::Post, "/contents", &body)
            }
            forge => {
                let method = match (forge, first) {
                    (_, Changed::Delete { .. }) => Method::Delete,
                    (Forge::Forgejo, Changed::Create { .. }) => Method::Post,
                    _ => Method::Put,
                };
                let named = [("message", message), ("branch", branch)];
                let written = first.content().map(encoded);
                let content = written.as_deref().map(|written| ("content", written));
                let revision = first.revision().map(|r| ("sha", r.as_str()));
                let body = object(named.into_iter().chain(content).chain(revision));
                let body = change.signed.onto(forge, body);
                let tail = format!("/contents/{}", path_segments(first.path()));
                self.sealed(method, &tail, &body)
            }
        }
    }
}

/// The first file `change` writes on `branch`, where a forge is asked to
/// write it there.
///
/// # Errors
///
/// As [`Repository::commit_files`] says.
fn checked_change<'c>(branch: &str, change: &'c Change) -> Result<&'c Changed, Error> {
    segment(branch)?;
    let (Some(first), false) = (change.files.first(), blank(&change.message)) else {
        return Err(Error::new(Kind::Empty));
    };
    if change.files.len() > MOST_CHANGED {
        return Err(Error::new(Kind::TooMany));
    }
    let mut paths = std::collections::BTreeSet::new();
    for file in &change.files {
        if !paths.insert(checked_path(file.path())?) {
            return Err(Error::new(Kind::TooMany));
        }
        if let Some(revision) = file.revision()
            && (revision.0.is_empty() || revision.0.len() > MOST_NAME)
        {
            return Err(Error::new(Kind::BadName));
        }
    }
    Ok(first)
}

/// The object of `members`, each a name and a text.
fn object<'a>(members: impl Iterator<Item = (&'a str, &'a str)>) -> Value {
    Value::Object(
        members
            .map(|(name, value)| (name.to_owned(), Value::from(value)))
            .collect(),
    )
}

#[cfg(test)]
mod tests;
