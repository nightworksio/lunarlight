//! What the store wrote on GitHub, so it reads its own writes back.
//!
//! GitHub may answer a read of a branch with a file as it was before a
//! write it has just taken, while it checks each write against the
//! branch's head: a store that read its own write back so would find its
//! stamp gone, and take its own write for another's. So the store keeps,
//! for each path it wrote, the commit its last write of it made and the
//! revisions the path had before. A read of the branch that answers one of
//! those is from before the write, and the path is read at the commit; a
//! read that answers anything else is of the write or of a later one, and
//! the path is forgotten. A revision on GitHub is a blob sha, the hash of
//! what the file holds, and each file holds a stamp of its own, so no
//! revision a path had comes back.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_forge::Revision;

/// How many paths are kept: past it the one written longest ago is
/// forgotten, and read at the branch again.
const MOST_PATHS: usize = 1024;

/// How many revisions a path had before the store's writes are kept: a
/// path written over and over while GitHub answers each read late keeps
/// the newest.
const MOST_BEFORE: usize = 16;

/// The store's last write of a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wrote {
    /// The commit it made.
    pub(crate) commit: String,
    /// Whether it removed the file.
    pub(crate) gone: bool,
    /// The revisions the path had before it and the writes of it the
    /// store made before, none where it held no file.
    before: Vec<Option<Revision>>,
    /// When it was written, counted in writes.
    order: u64,
}

impl Wrote {
    /// Whether `seen`, the revision a read of the branch found, or none
    /// where it found no file, is from before the write.
    pub(crate) fn before(&self, seen: Option<&Revision>) -> bool {
        self.before.iter().any(|before| before.as_ref() == seen)
    }
}

/// The paths the store wrote, each with its last write.
#[derive(Debug, Default)]
pub(crate) struct Remembered {
    paths: Mutex<Paths>,
}

#[derive(Debug, Default)]
struct Paths {
    wrote: BTreeMap<String, Wrote>,
    next: u64,
}

impl Remembered {
    fn paths(&self) -> MutexGuard<'_, Paths> {
        // A panic while it was held leaves whole entries alone.
        self.paths.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The store's last write of `path`, where it is kept.
    pub(crate) fn get(&self, path: &str) -> Option<Wrote> {
        self.paths().wrote.get(path).cloned()
    }

    /// Each path below `directory`, or every path where it is empty, with
    /// the store's last write of it.
    pub(crate) fn below(&self, directory: &str) -> Vec<(String, Wrote)> {
        self.paths()
            .wrote
            .iter()
            .filter(|(path, _)| {
                directory.is_empty()
                    || path
                        .strip_prefix(directory)
                        .is_some_and(|rest| rest.starts_with('/'))
            })
            .map(|(path, wrote)| (path.clone(), wrote.clone()))
            .collect()
    }

    /// Keeps that the store wrote `path` by `commit`, over the file at
    /// `replaced`, or where no file was, and removed it where `gone` says.
    pub(crate) fn wrote(&self, path: &str, commit: &str, replaced: Option<Revision>, gone: bool) {
        let mut paths = self.paths();
        let order = paths.next;
        paths.next = order.wrapping_add(1);
        let mut before = paths
            .wrote
            .remove(path)
            .map(|wrote| wrote.before)
            .unwrap_or_default();
        before.push(replaced);
        let extra = before.len().saturating_sub(MOST_BEFORE);
        before.drain(..extra);
        if paths.wrote.len() >= MOST_PATHS {
            let oldest = paths
                .wrote
                .iter()
                .min_by_key(|(_, wrote)| wrote.order)
                .map(|(path, _)| path.clone());
            if let Some(oldest) = oldest {
                paths.wrote.remove(&oldest);
            }
        }
        let wrote = Wrote {
            commit: commit.to_owned(),
            gone,
            before,
            order,
        };
        paths.wrote.insert(path.to_owned(), wrote);
    }

    /// Forgets `path`, which is read at the branch from then on.
    pub(crate) fn forget(&self, path: &str) {
        self.paths().wrote.remove(path);
    }

    /// Forgets `path` where the store's last write of it is still the one
    /// that made `commit`: a write of it the store made since stands.
    pub(crate) fn forget_at(&self, path: &str, commit: &str) {
        let mut paths = self.paths();
        if paths
            .wrote
            .get(path)
            .is_some_and(|wrote| wrote.commit == commit)
        {
            paths.wrote.remove(path);
        }
    }
}

#[cfg(test)]
mod tests;
