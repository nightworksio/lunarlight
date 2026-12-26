//! Many values written at once: each commit of as many files as a forge
//! takes, and what is known of it where the forge answers late.

use std::collections::BTreeSet;

use lunarlight_forge::{Change, Error, Forge, MOST_CHANGED, run};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_store::{Kv, Pair, StoreError, Versionstamp};

use super::{BranchKv, conflicting, failed};
use crate::key::path;
use crate::stored::{drawn, written};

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
    /// or a path longer than a file's may be, or the store holds more
    /// than a tree is read of, as [`keys`](Kv::keys) is refused. Where
    /// the forge refuses a commit, as where another wrote a key the import
    /// makes while it ran, it is unavailable, and the commits before it
    /// stand.
    ///
    /// On GitHub the commits are made through its GraphQL API, in two
    /// requests each, and where the token may not use it through its REST
    /// API, in two for each file and a few more. The store reads what it
    /// imported right after, though the branch still answers without it.
    pub async fn import(&self, pairs: Vec<Pair>) -> Result<Vec<Option<Versionstamp>>, StoreError> {
        let mut paths = BTreeSet::new();
        for pair in &pairs {
            if !paths.insert(path(&self.root, &pair.key)?) {
                return Err(StoreError::refused("a key is imported twice"));
            }
        }
        self.found().await?;
        let held: BTreeSet<Vec<String>> = self.keys(&[]).await?.into_iter().collect();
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
            .map_err(failed)?;
        self.answered(run(flow, &self.http).await)
    }
}
