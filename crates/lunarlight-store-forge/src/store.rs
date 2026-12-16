//! A branch, as a key-value store.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_forge::{
    Change, Committing, EntryKind, Error, Forge, Kind, MOST_CHANGED, Repository, Revision,
};
use lunarlight_http::{Http, run};
use lunarlight_rand::Random;
use lunarlight_store::{FailedKind, Kv, Pair, Stamped, StoreError, Versionstamp};
use serde_json::Value;

use crate::graphql::{self, Asked, MOST_AT_ONCE};
use crate::key::{directory, key_of, mark, path, taken};
use crate::remembered::Remembered;
use crate::stored::{drawn, read, written};

/// How many times a write is tried where the forge refuses it as a conflict
/// while the file still holds what the caller expects. GitHub refuses a
/// write when the branch moved on while it was made, even by a commit of
/// another file, so a write among others is tried again; one refused this
/// many times is given up, as something keeps refusing it.
const MOST_TRIES: usize = 5;

/// The message of each commit a write makes, where the caller names none.
const MESSAGE: &str = "Write the stored values";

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
/// a key is one path on any file system the branch is checked out to, and a
/// part is written in no more than the 255 bytes a file's name takes. Each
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
/// reads the tree alone. A file another wrote at a key's path is refused,
/// so keep the store below a directory of its own.
///
/// [`Limits`]: lunarlight_forge::Limits
pub struct BranchKv<H, R> {
    repository: Repository,
    branch: String,
    root: String,
    message: String,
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
        repository.branch(branch).map_err(failed)?;
        Ok(Self {
            repository,
            branch: branch.to_owned(),
            root: String::new(),
            message: MESSAGE.to_owned(),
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
    /// first commit; a write on another of theirs is refused, as neither
    /// makes a branch with no history there, until the branch is made by
    /// hand, such as with `git switch --orphan`.
    ///
    /// # Errors
    ///
    /// Where `change` is no first commit of a branch: it writes no file,
    /// has a blank message, writes more than
    /// [`MOST_CHANGED`] files or one twice, names a path that is not a
    /// file's or one of the store's, or replaces or removes a file; and
    /// where the branch's name is no name git gives a branch.
    pub fn making_branch(mut self, change: Change) -> Result<Self, StoreError> {
        self.repository
            .create_orphan_branch(&self.branch, &change)
            .map_err(failed)?;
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
            .map_err(failed)?;
        if let Some(change) = &self.making {
            apart(directory, change)?;
        }
        directory.clone_into(&mut self.root);
        Ok(self)
    }

    /// The same store, each of its commits made with `message`: one a CI
    /// that runs on every push passes over, such as GitHub's and GitLab's
    /// `[skip ci]`, keeps the store's writes from running it.
    ///
    /// # Errors
    ///
    /// Where `message` is blank, which a commit's message may not be.
    pub fn message(mut self, message: &str) -> Result<Self, StoreError> {
        if message.trim().is_empty() {
            return Err(StoreError::refused("a commit's message is empty"));
        }
        message.clone_into(&mut self.message);
        Ok(self)
    }

    /// The file at `path`, its stamp read, where there is one: read at the
    /// branch, or on GitHub at the commit of the store's own last write of
    /// it where the branch answers it as it was before that write.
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
        self.read_at(&wrote.commit, path).await
    }

    /// The file at `path` at `reference`, a branch or a commit, its stamp
    /// read, where there is one.
    async fn read_at(
        &self,
        reference: &str,
        path: &str,
    ) -> Result<Option<(Stamped, Revision)>, StoreError> {
        let flow = self.repository.file(reference, path).map_err(failed)?;
        let Some(file) = run(flow, &self.http).await.map_err(failed)? else {
            return Ok(None);
        };
        let revision = file.revision().clone();
        Ok(Some((read(file.into_content())?, revision)))
    }

    /// Reads the branch where it was not found yet, and makes it where it
    /// is not there and the store makes it.
    ///
    /// # Errors
    ///
    /// Where it is not there and the store does not make it, it cannot be
    /// made, or the forge does not answer.
    async fn found(&self) -> Result<(), StoreError> {
        if self.found.load(Ordering::Acquire) {
            return Ok(());
        }
        if !self.branched().await? {
            let Some(change) = &self.making else {
                return Err(StoreError::refused(
                    "the store's branch is not there, or the token is not shown it",
                ));
            };
            self.made(change).await?;
        }
        self.found.store(true, Ordering::Release);
        Ok(())
    }

    /// Whether the branch is there, as the forge shows it to the token.
    async fn branched(&self) -> Result<bool, StoreError> {
        let flow = self.repository.branch(&self.branch).map_err(failed)?;
        Ok(run(flow, &self.http).await.map_err(failed)?.is_some())
    }

    /// Makes the branch with no history, its first commit `change`, where
    /// another store did not make it first: one refused as a conflict, as
    /// GitHub refuses a branch that is there and GitLab and Forgejo a file
    /// made where one is, is taken as made where the branch is read there.
    /// So is one GitLab or Forgejo cannot make, as the repository holds a
    /// commit: another store's first commit, made between this one's read
    /// of the branch and of the repository, makes the repository hold one,
    /// and the branch with it.
    ///
    /// # Errors
    ///
    /// Where the forge refuses it otherwise, or does not answer; where it
    /// is refused as a conflict and the branch is not read there, which is
    /// unavailable, as GitHub may answer a read of a branch just made as
    /// though it were not there; and where the forge cannot make it and the
    /// branch is not read there either, which is refused, as GitLab and
    /// Forgejo answer a read of a branch just made with it.
    async fn made(&self, change: &Change) -> Result<(), StoreError> {
        let flow = self
            .repository
            .create_orphan_branch(&self.branch, change)
            .map_err(failed)?;
        match run(flow, &self.http).await {
            Ok(_) => Ok(()),
            Err(error) if matches!(error.reason(), Kind::Conflict) => {
                if self.branched().await? {
                    Ok(())
                } else {
                    Err(StoreError::unavailable(format_args!(
                        "another made the store's branch, which is not read there yet: {error}"
                    )))
                }
            }
            Err(error) if matches!(error.reason(), Kind::Unsupported) => {
                if self.branched().await? {
                    Ok(())
                } else {
                    Err(failed(error))
                }
            }
            Err(error) => Err(failed(error)),
        }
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
            .map_err(failed)?;
        match run(flow, &self.http).await {
            Ok(committed) => Ok(Some(committed.commit().to_owned())),
            Err(error) if matches!(error.reason(), Kind::Conflict | Kind::Missing) => {
                self.found.store(false, Ordering::Release);
                Ok(None)
            }
            Err(error) => Err(failed(error)),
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

impl<H: Http, R: Random> BranchKv<H, R> {
    /// `change`, which also makes the files that hold `value` at `key`,
    /// each only where no file is: the value's, stamped as each write's
    /// is, and on GitLab the mark of its stamp. A caller that moves values
    /// into the store from files of its own commits each with the change
    /// that removes its old file, so every commit leaves each value in one
    /// place alone. Answers the change and the value's versionstamp.
    ///
    /// # Errors
    ///
    /// Where `key` has no part, or a part longer than a file's name may be,
    /// and where the host has no randomness to give, which may pass.
    pub fn creating(
        &self,
        change: Change,
        key: &[String],
        value: &[u8],
    ) -> Result<(Change, Versionstamp), StoreError> {
        let path = path(&self.root, key)?;
        let stamp = drawn(&self.random)?;
        let change = change.create(&path, written(&stamp, value));
        let change = self.marked(change, &path, None, Some(stamp.as_str()));
        Ok((change, Versionstamp(stamp)))
    }

    /// Writes each of `pairs` whose key holds no value, in as few commits
    /// as the forge takes, each of at most [`MOST_CHANGED`] files: a file
    /// for each value, and on GitLab the mark of its stamp beside it. A key
    /// that holds a value, or a file another wrote at its path, is left as
    /// it is, so an import that stopped part of the way is run again to
    /// finish. Answers the versionstamp of each value written, in the
    /// order of `pairs`, and nothing for each key left.
    ///
    /// # Errors
    ///
    /// Before anything is written, where a key is given twice, has no part
    /// or a part longer than a file's name may be, or the store holds more
    /// than a tree is read of, as [`keys`](Kv::keys) is refused. Where
    /// the forge refuses a commit, as where another wrote a key the import
    /// makes while it ran, it is unavailable, and the commits before it
    /// stand.
    pub async fn import(&self, pairs: Vec<Pair>) -> Result<Vec<Option<Versionstamp>>, StoreError> {
        let mut paths = BTreeSet::new();
        for pair in &pairs {
            if !paths.insert(path(&self.root, &pair.key)?) {
                return Err(StoreError::refused("a key is imported twice"));
            }
        }
        self.found().await?;
        let held: BTreeSet<Vec<String>> = self.keys(&[]).await?.into_iter().collect();
        let files = if self.repository.forge() == Forge::GitLab {
            2
        } else {
            1
        };
        let mut stamps = Vec::with_capacity(pairs.len());
        let mut change = Change::new(&self.message);
        let mut made = Vec::new();
        for pair in pairs {
            if held.contains(&pair.key) {
                stamps.push(None);
                continue;
            }
            if change.len().saturating_add(files) > MOST_CHANGED {
                let full = std::mem::replace(&mut change, Change::new(&self.message));
                self.imported(&full, &mut made).await?;
            }
            let (more, stamp) = self.creating(change, &pair.key, &pair.value)?;
            change = more;
            made.push(path(&self.root, &pair.key)?);
            stamps.push(Some(stamp));
        }
        if !change.is_empty() {
            self.imported(&change, &mut made).await?;
        }
        Ok(stamps)
    }

    /// Commits `change`, which makes the values whose files are at `made`,
    /// and keeps that the store made them.
    ///
    /// # Errors
    ///
    /// Where the forge refuses it, which is unavailable, as an import run
    /// again finishes, or does not answer.
    async fn imported(&self, change: &Change, made: &mut Vec<String>) -> Result<(), StoreError> {
        let Some(commit) = self.wrote(change).await? else {
            return Err(StoreError::unavailable(
                "the forge refused a commit of the import, as a key it makes was written \
                 while it ran or the branch moved on: the commits before it stand, and \
                 the import run again finishes",
            ));
        };
        for path in made.drain(..) {
            self.remember(&path, &commit, None, false);
        }
        Ok(())
    }

    /// The value of each of `listed`, read through the forge's GraphQL API
    /// a hundred at a time where it has one that reads them, and through
    /// its REST API where it has none, refuses the query, or answers a file
    /// it does not hold whole as text; none where the file is gone.
    ///
    /// # Errors
    ///
    /// Where a file is not one the store wrote, or the forge does not
    /// answer, or answers that it may later.
    async fn values(&self, listed: &[Listed]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        let mut values = Vec::with_capacity(listed.len());
        for some in listed.chunks(MOST_AT_ONCE) {
            let asked: Vec<Asked<'_>> = some
                .iter()
                .map(|listed| Asked {
                    reference: listed.at.as_deref().unwrap_or(&self.branch),
                    path: &listed.path,
                })
                .collect();
            let answered = match graphql::query(&self.repository, &asked) {
                Some((query, variables)) => self.queried(&query, &variables, &asked).await?,
                None => vec![None; asked.len()],
            };
            for (answered, file) in answered.into_iter().zip(&asked) {
                let value = match answered {
                    Some(content) => Some(read(content)?.value),
                    None => self
                        .read_at(file.reference, file.path)
                        .await?
                        .map(|(stamped, _)| stamped.value),
                };
                values.push(value);
            }
        }
        Ok(values)
    }

    /// What the forge's GraphQL API answers `query` with of each of
    /// `asked`: nothing of any where it refuses the query, as where the
    /// token may not use it, so each is read through the REST API.
    ///
    /// # Errors
    ///
    /// Where it does not answer, or answers that it may later.
    async fn queried(
        &self,
        query: &str,
        variables: &Value,
        asked: &[Asked<'_>],
    ) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        let flow = self.repository.api().graphql(query, variables);
        match run(flow, &self.http).await {
            // A query answered with no data is refused, so an answer holds
            // some; were it none, each file would be read through REST.
            Ok(answered) => Ok(answered.data().map_or(vec![None; asked.len()], |data| {
                graphql::read(self.repository.forge(), data, asked)
            })),
            Err(error) => {
                let failed = failed(error);
                if failed.failed() == FailedKind::Unavailable {
                    return Err(failed);
                }
                Ok(vec![None; asked.len()])
            }
        }
    }

    /// The file of each value below `prefix`, longer than it, as the tree
    /// of the prefix's directory lists them, and where each is read: on
    /// GitHub, a file the store wrote that the tree lists as it was before
    /// the write is read at the write's commit, or passed over where the
    /// write removed it, and one it made that the tree does not list yet is
    /// read there too.
    ///
    /// # Errors
    ///
    /// Where the tree is longer than is read, or the forge does not answer.
    async fn listed(&self, prefix: &[String]) -> Result<Vec<Listed>, StoreError> {
        let below = directory(&self.root, prefix)?;
        let tree = self
            .repository
            .tree(
                &self.branch,
                Some(below.as_str()).filter(|below| !below.is_empty()),
            )
            .map_err(failed)?;
        let entries = match run(tree, &self.http).await.map_err(failed)? {
            Some(listed) if !listed.whole() => {
                return Err(StoreError::refused(
                    "the tree below the prefix is longer than is read: raise the API's limits",
                ));
            }
            Some(listed) => listed.into_items(),
            None => Vec::new(),
        };
        let mut files: BTreeMap<String, (Vec<String>, Option<Revision>)> = BTreeMap::new();
        for entry in entries {
            let Some(key) = key_of(&self.root, entry.path()) else {
                continue;
            };
            if entry.kind() == EntryKind::File && key.len() > prefix.len() {
                let revision = Revision::new(entry.sha());
                files.insert(entry.path().to_owned(), (key, Some(revision)));
            }
        }
        let mut at = BTreeMap::new();
        for (path, wrote) in self.remembered.below(&below) {
            let seen = files.get(&path).and_then(|(_, revision)| revision.as_ref());
            if !wrote.before(seen) {
                self.remembered.forget(&path);
                continue;
            }
            if wrote.gone {
                files.remove(&path);
                continue;
            }
            if let Some(key) = key_of(&self.root, &path).filter(|key| key.len() > prefix.len()) {
                files.entry(path.clone()).or_insert((key, None));
                at.insert(path, wrote.commit);
            }
        }
        Ok(files
            .into_iter()
            .map(|(path, (key, _))| Listed {
                key,
                at: at.remove(&path),
                path,
            })
            .collect())
    }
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

/// The file of a value a tree lists, and the commit it is read at where it
/// is not read at the branch.
struct Listed {
    key: Vec<String>,
    path: String,
    at: Option<String>,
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
        let path = path(&self.root, key)?;
        Ok(self.held(&path).await?.map(|(stamped, _)| stamped))
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let path = path(&self.root, key)?;
        let message = self.message.as_str();
        self.tried(&path, false, |held| {
            let change = Change::new(message);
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

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let path = path(&self.root, key)?;
        let message = self.message.as_str();
        let deleted = self
            .tried(&path, true, |held| {
                let held = held.filter(|held| held.stamp == expected);
                Ok(held.map(|held| {
                    let change = Change::new(message).delete(&path, held.revision.clone());
                    (self.marked(change, &path, Some(&held), None), ())
                }))
            })
            .await?;
        Ok(deleted.is_some())
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let listed = self.listed(prefix).await?;
        let values = self.values(&listed).await?;
        // A file deleted since the tree was read is passed over.
        Ok(listed
            .into_iter()
            .zip(values)
            .filter_map(|(listed, value)| {
                Some(Pair {
                    key: listed.key,
                    value: value?,
                })
            })
            .collect())
    }

    /// One read of the tree of the prefix's directory, with none of the
    /// values read: the tree is read page by page on GitLab and Forgejo,
    /// within the API's [`Limits`](lunarlight_forge::Limits), and a list
    /// reads it so before it reads every value.
    ///
    /// A file at a key's path is listed as the key's whoever wrote it, as
    /// its value is not read; [`get`](Kv::get) refuses one the store did
    /// not write.
    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let listed = self.listed(prefix).await?;
        Ok(listed.into_iter().map(|listed| listed.key).collect())
    }
}

/// What the store says of what the forge answered: unavailable where it may
/// answer otherwise later, as where nothing answered, its rate limit was
/// reached or it failed itself, and refused where it would refuse again, as
/// where a request was refused or no client sends it.
fn failed(error: Error) -> StoreError {
    let later = match error.reason() {
        Kind::Unanswered(kind) => !kind.refused_before_sending(),
        Kind::RateLimited => true,
        _ => error.status().is_some_and(|status| status >= 500),
    };
    if later {
        StoreError::unavailable(error)
    } else {
        StoreError::refused(error)
    }
}

#[cfg(test)]
mod tests;
