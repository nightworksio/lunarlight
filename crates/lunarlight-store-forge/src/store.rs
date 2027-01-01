//! A branch, as a key-value store.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_forge::MOST_FILE_PATH;
use lunarlight_forge::{
    Change, Committed, Committing, CompareStatus, Error, Forge, Kind, Repository, Revision,
};
use lunarlight_http::{Http, run};
use lunarlight_rand::Random;
use lunarlight_store::{
    FailedKind, Kv, MOST_KEY_BYTES, Pair, Stamped, StoreError, Versionstamp, key_held, value_held,
};

use crate::error::store_error;
use crate::key::{mark, path, path_kept, taken};
use crate::no_branch::NoBranch;
use crate::remembered::Remembered;
use crate::stored::{STAMP, drawn, foreign, read, too_long, written};

mod listing;
mod moving;

pub use listing::Listing;
pub use moving::{Moved, Moving};

/// How many times a write is tried where the forge refuses it as a conflict
/// while the file still holds what the caller expects. GitHub refuses a
/// write when the branch moved on while it was made, even by a commit of
/// another file, so a write among others is tried again; one refused this
/// many times is given up, as something keeps refusing it.
const MOST_TRIES: usize = 5;

/// The message of each commit a write makes, where the caller names none.
const MESSAGE: &str = "Write the stored values";

/// How many bytes an answer that holds a file is taken to hold beside it, at
/// most: its shas, its links and its headers' worth of members.
const BESIDE: usize = 4096;

/// How many times over an answer is taken to hold a file's path, at most:
/// alone and in each of its links, where each byte may be escaped in three.
const PATHS: usize = 32;

/// What names the commit of each write of a key.
type Naming = Box<dyn Fn(&[String]) -> String + Send + Sync>;

/// For each commit of the store's own writes a listing asked of, the
/// branch's head where it holds that commit, or none where it does not
/// yet: asked once for each commit, as an import makes many values by one.
type Heads = BTreeMap<String, Option<String>>;

/// What a file of the store holds where it is read to be written: its stamp
/// and the revision a write names to replace it.
struct Held {
    stamp: Versionstamp,
    revision: Revision,
}

/// A key-value store kept in one branch of a repository on GitHub, GitLab
/// or Forgejo.
///
/// The value of a key is the file `value` in a directory of each of its
/// parts, below the store's directory: `["jobs", "Nightly"]` is kept in
/// `_jobs/_%4Eightly/value`. Each part is written with `_` before it, and
/// with every byte but a lower-case letter, a digit, `-` and `_` escaped, so
/// a key is one path on any file system the branch is checked out to. A part
/// written in more than the 255 bytes a file's name takes goes on in a
/// directory below its first, whose name starts with `-`, and a key whose
/// path is longer than `lunarlight-forge`'s
/// [`MOST_FILE_PATH`](lunarlight_forge::MOST_FILE_PATH) is refused. Each
/// file holds the 32 hexadecimal digits of its write stamp, a line feed, and
/// the value as it was given.
///
/// A write reads the file, compares its stamp, and writes it with a new one,
/// naming the revision it read, so the forge refuses it where another write
/// came between. GitLab checks that revision apart from the commit it then
/// makes, so on GitLab each value's directory holds a mark of its stamp
/// beside it, the file `stamp-` and the stamp, and a write deletes the mark
/// of the stamp it read and makes its own in the same commit: GitLab makes
/// that commit on the branch's head, refusing it where the mark is gone, so
/// of two writes that read one stamp one alone is taken. Where the branch
/// moved on but the file did not, the write is tried again, up to five
/// times in all. A list reads the tree of the
/// prefix's directory, and is refused where it is longer than the API's
/// [`Limits`] read or than GitHub answers whole; then its values, through
/// GitHub's and GitLab's GraphQL APIs a hundred to a query, and through the
/// REST API one request each where the forge has none, refuses the query,
/// or answers a file that is not text, or not whole. [`keys`](Kv::keys)
/// reads the tree alone.
///
/// A value is kept where an answer of the API's [`Limits`] holds its file
/// written in base64, some 6 MB of the 8 MB they read as they are, and a
/// longer one is refused before it is written.
///
/// A file another wrote at a key's path, one longer than is read among them,
/// is refused as [`Foreign`](lunarlight_store::FailedKind::Foreign), and a
/// [`listing`](BranchKv::listing) passes over it and names its key; one
/// anywhere else in the branch is passed over by both.
///
/// [`Limits`]: lunarlight_forge::Limits
pub struct BranchKv<H, R> {
    repository: Repository,
    branch: String,
    root: String,
    message: String,
    // What names the commit of a key's write, where it is not `message`.
    naming: Option<Naming>,
    http: H,
    random: R,
    // Whether the branch was found, so each write does not ask again; one
    // refused as a conflict asks again, in case the branch went away.
    found: AtomicBool,
    // The first commit of the branch, where the store makes it where it is
    // not there.
    making: Option<Change>,
    // What the store wrote on GitHub, so it reads its own writes back.
    remembered: Remembered,
}

impl<H: Http, R: Random> BranchKv<H, R> {
    /// The store at the root of `branch` in `repository`, whose requests are
    /// sent through `http` with the token `repository`'s API holds. `random`
    /// draws each write's stamp.
    ///
    /// The branch must be there before a write, or the store make it, as
    /// [`making_branch`](Self::making_branch) says: each store's first write
    /// reads it, and is refused where it is not, as a forge that is asked to
    /// write on no branch answers as if the file had changed.
    ///
    /// # Errors
    ///
    /// Where `branch` names no branch a forge is asked for: empty, `.` or
    /// `..`, or longer than is read.
    pub fn new(
        repository: Repository,
        branch: &str,
        http: H,
        random: R,
    ) -> Result<Self, StoreError> {
        repository.branch(branch).map_err(store_error)?;
        Ok(Self {
            repository,
            branch: branch.to_owned(),
            root: String::new(),
            message: MESSAGE.to_owned(),
            naming: None,
            http,
            random,
            found: AtomicBool::new(false),
            making: None,
            remembered: Remembered::default(),
        })
    }

    /// The same store, which makes its branch where a write finds it not
    /// there, with no history, its first commit `change`, of files each
    /// made where none is, such as a README that says what the branch
    /// holds: the branch is kept apart from the repository's other files
    /// and workflows, none of which ride on it. Its files are kept out of
    /// the store's paths, so that what the store lists is what it wrote:
    /// none is the store's directory or one it is below, and none is below
    /// the store's directory in a directory whose name starts with `_`, as
    /// a key's does. A file beside the directory, or below it by another
    /// name, such as `README.md`, the store passes over.
    ///
    /// Of two stores that make one branch, one alone makes it; the other
    /// reads the branch the first made, and writes on it. GitHub makes the
    /// branch in a repository that holds a commit, and GitLab and Forgejo
    /// in one that holds none, where the first write makes the repository's
    /// first commit; a write on another of theirs is refused as
    /// [`NoBranch`], as neither makes a branch with no history there, until the branch is made by
    /// hand, such as with `git switch --orphan`.
    ///
    /// # Errors
    ///
    /// Where `change` is no first commit of a branch: it writes no file,
    /// has a blank message, writes more than
    /// [`MOST_CHANGED`](lunarlight_forge::MOST_CHANGED) files or one twice,
    /// names a path that is not a file's or one of the store's, or replaces
    /// or removes a file; and
    /// where the branch's name is no name git gives a branch.
    pub fn making_branch(mut self, change: Change) -> Result<Self, StoreError> {
        self.repository
            .create_orphan_branch(&self.branch, &change)
            .map_err(store_error)?;
        apart(&self.root, &change)?;
        self.making = Some(change);
        Ok(self)
    }

    /// The same store, kept below `directory` of the branch, a path such as
    /// `state/jobs`, and nothing else of the branch taken for its own.
    ///
    /// # Errors
    ///
    /// Where `directory` is not a path the forge names a file by: empty,
    /// starting or ending with `/`, or holding an empty, `.` or `..` name;
    /// and where the store makes its branch with a first commit of a file
    /// at one of the store's paths below `directory`, as
    /// [`making_branch`](Self::making_branch) says.
    pub fn below(mut self, directory: &str) -> Result<Self, StoreError> {
        self.repository
            .tree(&self.branch, Some(directory))
            .map_err(store_error)?;
        if let Some(change) = &self.making {
            apart(directory, change)?;
        }
        directory.clone_into(&mut self.root);
        Ok(self)
    }

    /// The same store, each of its commits made with `message`, but where
    /// [`message_for`](Self::message_for) names a key's: one a CI
    /// that runs on every push passes over, such as GitHub's and GitLab's
    /// `[skip ci]`, keeps the store's writes from running it.
    ///
    /// # Errors
    ///
    /// Where `message` is blank, which a commit's message may not be.
    pub fn message(mut self, message: &str) -> Result<Self, StoreError> {
        self.message = said(message.to_owned())?;
        Ok(self)
    }

    /// The same store, the commit that writes or deletes the value of a key
    /// made with the message `message` answers of the key, so the branch's
    /// history says what each commit wrote. A commit of many values, as
    /// [`import`](Self::import) makes, has no one key, and is made with the
    /// store's own [`message`](Self::message).
    ///
    /// The message is read by whoever may read the branch, as each key's
    /// path is. A key for which it answers a blank one, which a commit's
    /// message may not be, is refused before anything is asked of the
    /// forge.
    #[must_use]
    pub fn message_for(
        mut self,
        message: impl Fn(&[String]) -> String + Send + Sync + 'static,
    ) -> Self {
        self.naming = Some(Box::new(message));
        self
    }

    /// The message of the commit that writes or deletes the value of `key`.
    ///
    /// # Errors
    ///
    /// Where the caller answers a blank one.
    fn message_of(&self, key: &[String]) -> Result<String, StoreError> {
        match &self.naming {
            Some(naming) => said(naming(key)),
            None => Ok(self.message.clone()),
        }
    }

    /// The file at `path`, its stamp read, where there is one: read at the
    /// branch, or on GitHub at the commit of the store's own last write of
    /// it where the branch answers it as it was before that write.
    ///
    /// Where the store made the file and the branch answers none, the
    /// branch's head says which: while it does not hold the write, the
    /// answer is from before it, and once it does, another removed the
    /// file, and the path is read at that head, which a read of the branch
    /// answered late is not.
    async fn held(&self, path: &str) -> Result<Option<(Stamped, Revision)>, StoreError> {
        let read = self.read_at(&self.branch, path).await?;
        let Some(wrote) = self.remembered.get(path) else {
            return Ok(read);
        };
        if !wrote.before(read.as_ref().map(|(_, revision)| revision)) {
            self.remembered.forget(path);
            return Ok(read);
        }
        if wrote.gone {
            return Ok(None);
        }
        if read.is_none()
            && let Some(head) = self.moved_past(&wrote.commit).await?
        {
            self.remembered.forget(path);
            return self.read_at(&head, path).await;
        }
        self.read_at(&wrote.commit, path).await
    }

    /// The branch's head where it holds `commit`, one of the store's own
    /// writes, as that commit or one after it, and none where it does not
    /// yet: where the head is before it, or GitHub does not find the branch
    /// or the commit, as it may not right after the write.
    ///
    /// # Errors
    ///
    /// Where the forge refuses or does not answer.
    async fn moved_past(&self, commit: &str) -> Result<Option<String>, StoreError> {
        let flow = self.repository.branch(&self.branch).map_err(store_error)?;
        let Some(branch) = run(flow, &self.http).await.map_err(store_error)? else {
            return Ok(None);
        };
        let head = branch.sha();
        let flow = self.repository.compare(commit, head).map_err(store_error)?;
        let compared = run(flow, &self.http).await.map_err(store_error)?;
        let status = compared.and_then(|compared| compared.status());
        if matches!(status, None | Some(CompareStatus::Behind)) {
            return Ok(None);
        }
        Ok(Some(head.to_owned()))
    }

    /// [`moved_past`](Self::moved_past) of `commit`, asked once of `heads`.
    ///
    /// # Errors
    ///
    /// As [`moved_past`](Self::moved_past).
    async fn past(&self, commit: &str, heads: &mut Heads) -> Result<Option<String>, StoreError> {
        if let Some(head) = heads.get(commit) {
            return Ok(head.clone());
        }
        let head = self.moved_past(commit).await?;
        heads.insert(commit.to_owned(), head.clone());
        Ok(head)
    }

    /// Where a listing reads the file at `path`, which the store made by
    /// `commit` and the tree the listing read does not hold: at `commit`
    /// while the branch's head does not hold it, as
    /// [`held`](Self::held) says; and once it does, at that head where a
    /// file stands there, as the tree may have been read before it, with
    /// the path forgotten. None where no file stands there: another
    /// removed it.
    ///
    /// # Errors
    ///
    /// Where the forge refuses or does not answer.
    async fn unlisted(
        &self,
        path: &str,
        commit: &str,
        heads: &mut Heads,
    ) -> Result<Option<String>, StoreError> {
        let Some(head) = self.past(commit, heads).await? else {
            return Ok(Some(commit.to_owned()));
        };
        self.remembered.forget(path);
        match self.read_at(&head, path).await {
            Ok(None) => Ok(None),
            Err(error) if error.failed() != FailedKind::Foreign => Err(error),
            // What another wrote there is the listing's to pass over.
            Ok(Some(_)) | Err(_) => Ok(Some(head)),
        }
    }

    /// The file at `path` at `reference`, a branch or a commit, its stamp
    /// read, where there is one.
    async fn read_at(
        &self,
        reference: &str,
        path: &str,
    ) -> Result<Option<(Stamped, Revision)>, StoreError> {
        let flow = self.repository.file(reference, path).map_err(store_error)?;
        let file = match run(flow, &self.http).await {
            Ok(Some(file)) => file,
            Ok(None) => return Ok(None),
            Err(error) => {
                return Err(match error.reason() {
                    Kind::NotAFile => foreign(),
                    Kind::TooLong => too_long(),
                    _ => store_error(error),
                });
            }
        };
        let revision = file.revision().clone();
        Ok(Some((read(file.into_content())?, revision)))
    }

    /// Reads the branch where it was not found yet, and makes it where it
    /// is not there and the store makes it.
    ///
    /// # Errors
    ///
    /// As [`NoBranch`] where it is not there, and the store does not make it
    /// or the forge makes none there; and where its make is refused, or the
    /// forge does not answer.
    async fn found(&self) -> Result<(), StoreError> {
        if self.found.load(Ordering::Acquire) {
            return Ok(());
        }
        if let Some(change) = &self.making {
            self.made(change).await?;
        } else {
            let flow = self.repository.branch(&self.branch).map_err(store_error)?;
            if run(flow, &self.http).await.map_err(store_error)?.is_none() {
                return Err(NoBranch::refused());
            }
        }
        self.found.store(true, Ordering::Release);
        Ok(())
    }

    /// Makes sure the branch is there, made with no history, its first
    /// commit `change`, where it is not: another store's make between this
    /// one's read and its own is taken where the branch is read there
    /// after.
    ///
    /// # Errors
    ///
    /// As [`NoBranch`] where the forge makes no branch with no history in the
    /// repository; where it refuses this one, or does not answer; and where
    /// it is refused as a conflict and the branch is not read there, which
    /// is unavailable, as GitHub may answer a read of a branch just made as
    /// though it were not there.
    async fn made(&self, change: &Change) -> Result<(), StoreError> {
        let flow = self
            .repository
            .ensure_orphan_branch(&self.branch, change)
            .map_err(store_error)?;
        match run(flow, &self.http).await {
            Ok(_) => Ok(()),
            Err(error) if matches!(error.reason(), Kind::Conflict) => {
                Err(StoreError::unavailable(format_args!(
                    "another made the store's branch, which is not read there yet: {error}"
                )))
            }
            // The forge makes none here, so a branch made by hand mends it.
            Err(error) if matches!(error.reason(), Kind::Unsupported) => Err(NoBranch::refused()),
            Err(error) => Err(store_error(error)),
        }
    }

    /// Whether the store could read `value` back once it is written, at
    /// the longest path a key it keeps may have.
    ///
    /// # Errors
    ///
    /// Where it is larger than [`most_value`](Kv::most_value), in the
    /// sentence every store gives.
    fn fits(&self, value: &[u8]) -> Result<(), StoreError> {
        value_held(value, self.most_value())
    }

    /// `change`, which writes the value at `path`, with the marks it
    /// writes on GitLab beside it: the mark of the stamp `held` deleted
    /// where the value was held, and the mark of `made` made where the
    /// write stamps a value. GitLab compares the revision of each file
    /// apart from the commit it makes, and refuses a commit that deletes a
    /// file not there on the head it makes it on, so the mark makes the
    /// write a compare-and-set; GitHub and Forgejo compare in the commit
    /// itself, and take the value's file alone.
    fn marked(
        &self,
        change: Change,
        path: &str,
        held: Option<&Held>,
        made: Option<&str>,
    ) -> Change {
        if self.repository.forge() != Forge::GitLab {
            return change;
        }
        // The mark was made by the commit that wrote the value as it was
        // read, which is the last commit that changed either.
        let change = match held {
            Some(held) => change.delete(&mark(path, &held.stamp.0), held.revision.clone()),
            None => change,
        };
        match made {
            Some(stamp) => change.create(&mark(path, stamp), stamp.as_bytes().to_vec()),
            None => change,
        }
    }

    /// Writes `change`, which names the revision each file was read at.
    /// Answers the commit it made where the forge took it, and nothing
    /// where it refused it as a conflict, or as naming what is not there,
    /// which a file deleted since it was read is.
    async fn wrote(&self, change: &Change) -> Result<Option<String>, StoreError> {
        let flow: Committing = self
            .repository
            .commit_files(&self.branch, change)
            .map_err(store_error)?;
        self.answered(run(flow, &self.http).await)
    }

    /// The commit a write was `answered` with, or nothing where the forge
    /// refused it as [`wrote`](Self::wrote) says.
    fn answered(&self, answered: Result<Committed, Error>) -> Result<Option<String>, StoreError> {
        match answered {
            Ok(committed) => Ok(Some(committed.commit().to_owned())),
            Err(error) if conflicting(&error) => {
                self.found.store(false, Ordering::Release);
                Ok(None)
            }
            Err(error) => Err(store_error(error)),
        }
    }

    /// Keeps, on GitHub, that the store wrote `path` by `commit` over the
    /// file at `replaced`, or where none was, and removed it where `gone`
    /// says; GitLab and Forgejo answer a read of a branch with its head.
    fn remember(&self, path: &str, commit: &str, replaced: Option<Revision>, gone: bool) {
        if self.repository.forge() == Forge::GitHub {
            self.remembered.wrote(path, commit, replaced, gone);
        }
    }

    /// Writes what `write` makes of the file at `path` as it is held, its
    /// stamp and its revision, where `write` makes a change of it, which
    /// removes the file where `gone` says: tried again while the forge
    /// refuses it and the file still holds what was read. Answers what
    /// `write` answered with, or nothing where it made no change.
    ///
    /// A write that made no commit, refused or not answered, sends the
    /// path's next read to the branch, where it read the path at the
    /// commit of the store's own last write.
    async fn tried<T>(
        &self,
        path: &str,
        gone: bool,
        write: impl Fn(Option<Held>) -> Result<Option<(Change, T)>, StoreError>,
    ) -> Result<Option<T>, StoreError> {
        for _ in 0..MOST_TRIES {
            self.found().await?;
            let held = self.held(path).await?.map(|(stamped, revision)| Held {
                stamp: stamped.versionstamp,
                revision,
            });
            let replaced = held.as_ref().map(|held| held.revision.clone());
            // The commit the file was read at, where it was not read at the
            // branch.
            let read_by = self.remembered.get(path).map(|wrote| wrote.commit);
            let Some((change, answer)) = write(held)? else {
                return Ok(None);
            };
            let committed = self.wrote(&change).await;
            if let (Ok(None) | Err(_), Some(commit)) = (&committed, &read_by) {
                self.remembered.forget_at(path, commit);
            }
            if let Some(commit) = committed? {
                self.remember(path, &commit, replaced, gone);
                return Ok(Some(answer));
            }
        }
        Err(StoreError::unavailable(format_args!(
            "the forge refused a write {MOST_TRIES} times while the file held what it expected"
        )))
    }
}

/// Whether the forge refused a write as the branch holds other than it
/// expects: a file changed, or is not there, or the branch moved on.
fn conflicting(error: &Error) -> bool {
    matches!(error.reason(), Kind::Conflict | Kind::Missing)
}

/// `message`, where a commit may be made with it.
///
/// # Errors
///
/// Where it is blank.
fn said(message: String) -> Result<String, StoreError> {
    if message.trim().is_empty() {
        return Err(StoreError::refused("a commit's message is empty"));
    }
    Ok(message)
}

/// Whether `change`, a branch's first commit, keeps out of the paths the
/// store kept below `root` takes for its own.
///
/// # Errors
///
/// Where it writes a file at one of them.
fn apart(root: &str, change: &Change) -> Result<(), StoreError> {
    if change.paths().any(|written| taken(root, written)) {
        return Err(StoreError::refused(
            "the branch's first commit writes a file at a path the store keeps for its own",
        ));
    }
    Ok(())
}

impl<H, R> fmt::Debug for BranchKv<H, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BranchKv")
            .field("forge", &self.repository.forge())
            .field("repository", &self.repository.path())
            .field("branch", &self.branch)
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl<H: Http, R: Random> Kv for BranchKv<H, R> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let Some(path) = path_kept(&self.root, key)? else {
            return Ok(None);
        };
        Ok(self.held(&path).await?.map(|(stamped, _)| stamped))
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        key_held(key, MOST_KEY_BYTES)?;
        let path = path(&self.root, key)?;
        self.fits(&value)?;
        let message = self.message_of(key)?;
        self.tried(&path, false, |held| {
            let change = Change::new(&message);
            let (change, stamp) = match (held, &expected) {
                (None, None) => {
                    // Drawn for each try, so no two files a write made are
                    // the same.
                    let stamp = drawn(&self.random)?;
                    let change = change.create(&path, written(&stamp, &value));
                    (
                        self.marked(change, &path, None, Some(stamp.as_str())),
                        stamp,
                    )
                }
                (Some(held), Some(expected)) if held.stamp == *expected => {
                    let stamp = drawn(&self.random)?;
                    let content = written(&stamp, &value);
                    let change = change.update(&path, content, held.revision.clone());
                    (
                        self.marked(change, &path, Some(&held), Some(stamp.as_str())),
                        stamp,
                    )
                }
                _ => return Ok(None),
            };
            Ok(Some((change, Versionstamp(stamp))))
        })
        .await
    }

    /// What an answer the API reads holds of a file at the longest path a
    /// key of this store has: the answer, less what it holds beside the
    /// file and the path in each of its places, in base64, which is four
    /// bytes for three, with the two bytes of JSON that end a line after
    /// every sixty, less the stamp the file starts with. A value of a
    /// shorter key could be longer, and is held to this all the same, so a
    /// value is kept at every key.
    fn most_value(&self) -> usize {
        // One part, each of whose bytes is escaped in three, is the longest
        // path a key of the most bytes has.
        let longest = [".".repeat(MOST_KEY_BYTES.saturating_sub(1))];
        let path = path(&self.root, &longest).map_or(MOST_FILE_PATH, |path| path.len());
        let most = self.repository.api().read_within().most_answer();
        let budget = most
            .saturating_sub(path.saturating_mul(PATHS))
            .saturating_sub(BESIDE);
        // The most bytes of base64 that take no more than the budget with
        // the ends of their lines: e + ceil(e / 30) <= budget.
        let encoded = budget.saturating_mul(30).saturating_sub(29) / 31;
        (encoded / 4)
            .saturating_mul(3)
            .saturating_sub(STAMP.saturating_add(1))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let Some(path) = path_kept(&self.root, key)? else {
            return Ok(false);
        };
        let message = self.message_of(key)?;
        let deleted = self
            .tried(&path, true, |held| {
                let held = held.filter(|held| held.stamp == expected);
                Ok(held.map(|held| {
                    let change = Change::new(&message).delete(&path, held.revision.clone());
                    (self.marked(change, &path, Some(&held), None), ())
                }))
            })
            .await?;
        Ok(deleted.is_some())
    }

    /// Every value below `prefix`, and refused as
    /// [`Foreign`](lunarlight_store::FailedKind::Foreign) where one path
    /// there holds what the store did not write, as a list has nowhere to
    /// say it left one out; [`listing`](Self::listing) passes over it and
    /// names it.
    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let listing = self.listing(prefix).await?;
        if listing.passed.is_empty() {
            Ok(listing.pairs)
        } else {
            Err(foreign())
        }
    }

    /// One read of the tree of the prefix's directory, with none of the
    /// values read: the tree is read page by page on GitLab and Forgejo,
    /// within the API's [`Limits`](lunarlight_forge::Limits), and a list
    /// reads it so before it reads every value.
    ///
    /// What stands at a key's path is listed as the key's whoever wrote it,
    /// as its value is not read; [`get`](Kv::get) refuses one the store did
    /// not write, as [`Foreign`](lunarlight_store::FailedKind::Foreign).
    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let standing = self.standing(prefix).await?;
        let written = standing.files.into_iter().map(|listed| listed.key);
        Ok(written.chain(standing.others).collect())
    }
}
