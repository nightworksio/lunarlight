//! Many values written at once, or moved in from files of an application's
//! own: each commit of as many files as a forge takes, and what is known of
//! it where the forge answers late.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use lunarlight_forge::{Change, Error, Forge, Kind, MOST_CHANGED, Revision};
use lunarlight_http::Http;
use lunarlight_http::run;
use lunarlight_rand::Random;
use lunarlight_store::{Pair, Stamped, StoreError, Versionstamp};

use super::listing::{self, Found, Listed};
use super::{BranchKv, conflicting};
use crate::error::store_error;
use crate::key::{path, taken};
use crate::stored::{drawn, written};

/// A value an application kept in files of its own form, to be moved into
/// the store.
#[derive(Clone, PartialEq, Eq)]
pub struct Moving {
    /// The key it is to be kept at, and the value as the store is to hold
    /// it.
    pub pair: Pair,
    /// Each file it was kept in, by its path from the repository's root,
    /// and the revision the value was read at.
    pub old: Vec<(String, Revision)>,
}

impl Moving {
    /// The value of `pair`, kept in no file yet.
    #[must_use]
    pub const fn new(pair: Pair) -> Self {
        Self {
            pair,
            old: Vec::new(),
        }
    }

    /// The same value, kept in the file at `path` too, as it was read at
    /// `revision`.
    #[must_use]
    pub fn kept_in(mut self, path: &str, revision: Revision) -> Self {
        self.old.push((path.to_owned(), revision));
        self
    }
}

/// The files are counted and not named: a path of an application's own is
/// often the key.
impl fmt::Debug for Moving {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Moving")
            .field("pair", &self.pair)
            .field("old", &self.old.len())
            .finish()
    }
}

/// What became of a value that was to be moved.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Moved {
    /// The store holds it, at this versionstamp, and its old files are gone:
    /// one commit did both.
    Made(Versionstamp),
    /// The store held the same value already, at this versionstamp, and its
    /// old files are gone.
    Same(Versionstamp),
    /// The key holds another value, or what the store did not write.
    /// Neither it nor the old files were touched, so nothing is lost, and
    /// the caller says which of the two stands.
    Other,
}

/// What stands at each key: a value, and the commit it was read at where
/// that is not the branch, or nothing where it is not the store's.
type Kept = BTreeMap<Vec<String>, Option<(Stamped, Option<String>)>>;

/// The parts every one of `keys` begins with, none where there is no key: a
/// tree read below them lists each, and no more of the branch than it must.
fn shared<'k>(mut keys: impl Iterator<Item = &'k [String]>) -> &'k [String] {
    let first = keys.next().unwrap_or_default();
    keys.fold(first, |shared, key| {
        let same = shared
            .iter()
            .zip(key)
            .take_while(|(one, other)| one == other);
        shared.get(..same.count()).unwrap_or_default()
    })
}

/// The values one commit makes, before it is made.
struct Batch {
    change: Change,
    /// The path of each value it makes.
    made: Vec<String>,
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
    /// Where `key` has no part, or its path is longer than a file's may be,
    /// or the value is longer than could be read back, and where the host has
    /// no randomness to give, which may pass.
    pub fn creating(
        &self,
        change: Change,
        key: &[String],
        value: &[u8],
    ) -> Result<(Change, Versionstamp), StoreError> {
        let path = path(&self.root, key)?;
        self.fits(value)?;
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
    /// or a path longer than a file's may be, a value is longer than could be
    /// read back, or the store holds more
    /// below the parts all the keys begin with than a tree is read of, as
    /// [`keys`](lunarlight_store::Kv::keys) is refused. Where
    /// the forge refuses a commit, as where another wrote a key the import
    /// makes while it ran, it is unavailable, and the commits before it
    /// stand.
    ///
    /// On GitHub the commits are made through its GraphQL API, in two
    /// requests each, and where the token may not use it through its REST
    /// API, in two for each file and a few more. The store reads what it
    /// imported right after, though the branch still answers without it.
    /// A token that may not write is refused after a few requests, whatever
    /// the values.
    pub async fn import(&self, pairs: Vec<Pair>) -> Result<Vec<Option<Versionstamp>>, StoreError> {
        let mut paths = BTreeSet::new();
        for pair in &pairs {
            let path = path(&self.root, &pair.key)?;
            self.fits(&pair.value)?;
            if !paths.insert(path) {
                return Err(StoreError::refused("a key is imported twice"));
            }
        }
        if pairs.is_empty() {
            return Ok(Vec::new());
        }
        self.found().await?;
        let shared = shared(pairs.iter().map(|pair| pair.key.as_slice()));
        let standing = self.standing_from(shared, shared.len()).await?;
        let written = standing.files.into_iter().map(|listed| listed.key);
        let held: BTreeSet<Vec<String>> = written.chain(standing.others).collect();
        let mut stamps = Vec::with_capacity(pairs.len());
        let mut batch = self.batch();
        for pair in pairs {
            if held.contains(&pair.key) {
                stamps.push(None);
                continue;
            }
            batch = self.with_room(batch, self.files()).await?;
            let (more, stamp) = self.adding(batch, &pair)?;
            batch = more;
            stamps.push(Some(stamp));
        }
        self.batched(batch).await?;
        Ok(stamps)
    }

    /// Moves each of `moves` into the store: its value is made at its key,
    /// where none is, in the commit that removes its old files, so every
    /// commit leaves each value in one place alone. Answers what became of
    /// each, in the order of `moves`.
    ///
    /// Each commit takes at most [`MOST_CHANGED`] files, and whole values:
    /// a value is one file, two on GitLab, beside its old ones. A move that
    /// stops between two commits, as where the process ends, leaves each
    /// value either moved or as it was, and the move of what is left
    /// finishes it: the old files that still stand, or all of them again,
    /// as one that is gone is passed over where the key holds its value.
    ///
    /// Where a key holds the same value already, its old files alone are
    /// removed. Where it holds another, as where a program that knows only
    /// the old files wrote them after a move, neither is touched and the
    /// answer is [`Moved::Other`]. A caller that keeps the store's value
    /// moves that one with the same old files, which removes them; one that
    /// keeps the old one writes it with [`set_if`](lunarlight_store::Kv::set_if), and moves
    /// it then.
    ///
    /// Each old file is compared with the revision it was read at, and one
    /// that was written since refuses the commit, so no write of it is
    /// lost. GitLab compares it apart from the commit it makes, so there a
    /// write that lands between the two, over a file of the same name, is
    /// in the branch's history alone. The caller sees that no other writes
    /// the old files.
    ///
    /// On GitHub the store reads each value it moved right after, though
    /// the branch still answers as it was before, as
    /// [`import`](Self::import) says. Another store of the same branch, as
    /// in another process, knows of no such write: one that finds the
    /// store empty looks for old files before it believes it, and a move
    /// it starts from an answer that is late is refused.
    ///
    /// # Errors
    ///
    /// Before anything is written, where a key or an old file is given
    /// twice, a key has no part or a path longer than a file's may be, an
    /// old file's path is no file's or is one the store keeps for its own, a
    /// value is longer than could be read back,
    /// a value and its old files are more than one commit takes, or the
    /// store holds more below the parts all the keys begin with than a tree
    /// is read of. Where the forge refuses a
    /// commit, as where an old file was written since it was read, it is
    /// unavailable, and the commits before it stand: the caller reads the
    /// old files again and moves what they hold. A move that fails is not
    /// taken for one that is done: until it is, the store does not hold
    /// every value.
    pub async fn moving(&self, moves: Vec<Moving>) -> Result<Vec<Moved>, StoreError> {
        self.movable(&moves)?;
        if moves.is_empty() {
            return Ok(Vec::new());
        }
        self.found().await?;
        let mut held = self.held_of(&moves).await?;
        let mut answers = Vec::with_capacity(moves.len());
        let mut batch = self.batch();
        for Moving { pair, old } in moves {
            let removed = match held.remove(&pair.key) {
                None => {
                    let files = self.files().saturating_add(old.len());
                    batch = self.with_room(batch, files).await?;
                    let (more, stamp) = self.adding(batch, &pair)?;
                    batch = more;
                    answers.push(Moved::Made(stamp));
                    old
                }
                Some(Some((stamped, at))) if stamped.value == pair.value => {
                    let left = self.left(old, at.as_deref()).await?;
                    batch = self.with_room(batch, left.len()).await?;
                    answers.push(Moved::Same(stamped.versionstamp));
                    left
                }
                Some(_) => {
                    answers.push(Moved::Other);
                    Vec::new()
                }
            };
            for (path, revision) in removed {
                batch.change = batch.change.delete(&path, revision);
            }
        }
        self.batched(batch).await?;
        Ok(answers)
    }

    /// Whether `moves` can each be moved whole, one apart from the other.
    ///
    /// # Errors
    ///
    /// As [`moving`](Self::moving) says of what is refused before anything
    /// is written.
    fn movable(&self, moves: &[Moving]) -> Result<(), StoreError> {
        let mut paths = BTreeSet::new();
        for Moving { pair, old } in moves {
            let new = path(&self.root, &pair.key)?;
            self.fits(&pair.value)?;
            if !paths.insert(new) {
                return Err(StoreError::refused("a key is moved to twice"));
            }
            for (path, _) in old {
                self.repository
                    .file(&self.branch, path)
                    .map_err(store_error)?;
                if taken(&self.root, path) {
                    return Err(StoreError::refused(
                        "an old file is at a path the store keeps for its own",
                    ));
                }
                if !paths.insert(path.clone()) {
                    return Err(StoreError::refused("an old file is given twice"));
                }
            }
            if self.files().saturating_add(old.len()) > MOST_CHANGED {
                return Err(StoreError::refused(format_args!(
                    "a value and its old files are more than the {MOST_CHANGED} files of a commit"
                )));
            }
        }
        Ok(())
    }

    /// What stands at the key of each of `moves` that holds anything: the
    /// value and the commit it was read at, where that is not the branch,
    /// or nothing where it is not a value of the store's.
    ///
    /// The tree of the parts the keys share is read, and not the store's: a
    /// caller that moves its values some at a time reads the rest of the
    /// store at none of them.
    async fn held_of(&self, moves: &[Moving]) -> Result<Kept, StoreError> {
        let keys: BTreeSet<&[String]> = moves.iter().map(|one| one.pair.key.as_slice()).collect();
        let shared = shared(keys.iter().copied());
        let listing::Standing { files, others } = self.standing_from(shared, shared.len()).await?;
        let files: Vec<Listed> = files
            .into_iter()
            .filter(|listed| keys.contains(listed.key.as_slice()))
            .collect();
        let values = self.values(&files).await?;
        let mut held: Kept = others.into_iter().map(|key| (key, None)).collect();
        for (Listed { key, at, .. }, value) in files.into_iter().zip(values) {
            match value {
                Found::Value(stamped) => held.insert(key, Some((stamped, at))),
                Found::Foreign => held.insert(key, None),
                // Deleted since the tree was read, so the key is free.
                Found::Nothing => None,
            };
        }
        Ok(held)
    }

    /// Those of `old` that still stand at `at`, the store's own commit, or
    /// at the branch: what a move that was stopped has removed is gone, and
    /// a commit that removes it once more would be refused.
    async fn left(
        &self,
        old: Vec<(String, Revision)>,
        at: Option<&str>,
    ) -> Result<Vec<(String, Revision)>, StoreError> {
        let mut left = Vec::with_capacity(old.len());
        for (path, revision) in old {
            let file = self
                .repository
                .file(at.unwrap_or(&self.branch), &path)
                .map_err(store_error)?;
            // What is there and is not read as a file was written since: it
            // stands, and the commit that removes it is refused.
            let stands = match run(file, &self.http).await {
                Ok(file) => file.is_some(),
                Err(error) if matches!(error.reason(), Kind::NotAFile | Kind::TooLong) => true,
                Err(error) => return Err(store_error(error)),
            };
            if stands {
                left.push((path, revision));
            }
        }
        Ok(left)
    }

    /// How many files a value is written in.
    fn files(&self) -> usize {
        match self.repository.forge() {
            Forge::GitLab => 2,
            Forge::GitHub | Forge::Forgejo => 1,
        }
    }

    /// A batch of no values yet.
    fn batch(&self) -> Batch {
        Batch {
            change: Change::new(&self.message),
            made: Vec::new(),
        }
    }

    /// `batch`, or where `files` more are more than one commit takes, one
    /// of no values yet, after `batch` is committed.
    ///
    /// # Errors
    ///
    /// As [`batched`](Self::batched).
    async fn with_room(&self, batch: Batch, files: usize) -> Result<Batch, StoreError> {
        if batch.change.len().saturating_add(files) <= MOST_CHANGED {
            return Ok(batch);
        }
        self.batched(batch).await?;
        Ok(self.batch())
    }

    /// `batch`, which also makes the value of `pair`, and its versionstamp.
    ///
    /// # Errors
    ///
    /// As [`creating`](Self::creating).
    fn adding(&self, batch: Batch, pair: &Pair) -> Result<(Batch, Versionstamp), StoreError> {
        let Batch { change, mut made } = batch;
        let (change, stamp) = self.creating(change, &pair.key, &pair.value)?;
        made.push(path(&self.root, &pair.key)?);
        Ok((Batch { change, made }, stamp))
    }

    /// Commits `batch`, where it writes a file, and keeps that the store
    /// made its values.
    ///
    /// # Errors
    ///
    /// Where the forge refuses it, which is unavailable, as what is run
    /// again finishes, or does not answer.
    async fn batched(&self, batch: Batch) -> Result<(), StoreError> {
        let Batch { change, made } = batch;
        if change.is_empty() {
            return Ok(());
        }
        let Some(commit) = self.wrote_many(&change).await? else {
            return Err(StoreError::unavailable(
                "the forge refused a commit of many values, as a file it makes or removes was \
                 written meanwhile or the branch moved on: the commits before it stand, and what \
                 is run again writes the rest",
            ));
        };
        if self.repository.forge() == Forge::GitHub {
            self.remembered.wrote_many(made, &commit);
        }
        Ok(())
    }

    /// Writes `change`, of many files, as [`wrote`](Self::wrote) writes
    /// one: on GitHub through its GraphQL API, in two requests whatever the
    /// files, where the token may use it, and else file by file.
    ///
    /// GitHub may answer a read of the branch as it was before the store's
    /// own last commit, as in the middle of an import, and a commit made
    /// from that answer is refused. So one that is refused is made once
    /// more, from the store's own last commit, which GitHub takes where the
    /// branch is still at it.
    async fn wrote_many(&self, change: &Change) -> Result<Option<String>, StoreError> {
        // The other forges have no such API, and `wrote` says what is wrong
        // with a change none is asked to write.
        if let Ok(flow) = self.repository.commit_files_graphed(&self.branch, change) {
            let answered = run(flow, &self.http).await;
            let unused = |error: &Error| !error.transient() && !conflicting(error);
            if !answered.as_ref().is_err_and(unused) {
                if let Some(commit) = self.answered(answered)? {
                    return Ok(Some(commit));
                }
                return self.wrote_on_own(change).await;
            }
        }
        if let Some(commit) = self.wrote(change).await? {
            return Ok(Some(commit));
        }
        self.wrote_on_own(change).await
    }

    /// Writes `change` from the store's own last commit, and nothing where
    /// it is not known to have made one, or the forge refuses it.
    async fn wrote_on_own(&self, change: &Change) -> Result<Option<String>, StoreError> {
        let Some(last) = self.remembered.last() else {
            return Ok(None);
        };
        let flow = self
            .repository
            .commit_files_from(&self.branch, change, &last)
            .map_err(store_error)?;
        self.answered(run(flow, &self.http).await)
    }
}
