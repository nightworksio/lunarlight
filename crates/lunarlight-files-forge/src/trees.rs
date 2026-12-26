//! The tree a handle listed last, kept for the pages of one walk.
//!
//! A walk that goes deep reads the whole tree below its directory, and
//! each of its pages is a call of its own. A commit's tree never changes,
//! so the handle keeps the last one it listed, by the commit and the
//! directory it is of, and the pages after the first ask the forge
//! nothing.
//!
//! It is kept as the heads a handle remembers are: behind a lock of the
//! standard library, held for the look and the swap alone and across no
//! wait, so it needs no runtime. It is the handle's own, gone with it, and
//! another handle of the same branch keeps its own.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many entries the tree a handle keeps between the pages of a walk
/// holds at most: twice as many as a walk names files, as a walk reads
/// names. A larger tree is listed anew for each page.
pub const MOST_KEPT_ENTRIES: usize = 20_000;

/// The last tree listed, where it is within [`MOST_KEPT_ENTRIES`].
pub(crate) struct Trees<T> {
    last: Mutex<Option<Kept<T>>>,
}

/// A tree: the commit and the directory it is of, and its entries.
struct Kept<T> {
    commit: String,
    below: String,
    entries: Arc<Vec<T>>,
}

impl<T> Default for Trees<T> {
    fn default() -> Self {
        Self {
            last: Mutex::new(None),
        }
    }
}

impl<T> Trees<T> {
    /// What is kept. A caller that panicked while it held the lock left it
    /// whole: it is swapped in one statement.
    fn last(&self) -> MutexGuard<'_, Option<Kept<T>>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The entries of the tree below `below` at `commit`, where that is
    /// the tree kept.
    pub(crate) fn kept(&self, commit: &str, below: &str) -> Option<Arc<Vec<T>>> {
        let last = self.last();
        let kept = last.as_ref()?;
        (kept.commit == commit && kept.below == below).then(|| Arc::clone(&kept.entries))
    }

    /// Keeps `entries` as the tree below `below` at `commit`, in place of
    /// the one kept, and hands them back. One of more than
    /// [`MOST_KEPT_ENTRIES`] is not kept, and neither is the one before
    /// it, which nothing is walking then.
    pub(crate) fn keep(&self, commit: &str, below: &str, entries: Vec<T>) -> Arc<Vec<T>> {
        let entries = Arc::new(entries);
        let kept = (entries.len() <= MOST_KEPT_ENTRIES).then(|| Kept {
            commit: commit.to_owned(),
            below: below.to_owned(),
            entries: Arc::clone(&entries),
        });
        *self.last() = kept;
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_tree_is_kept_by_its_commit_and_its_directory() {
        let trees = Trees::default();
        assert_eq!(trees.kept("c1", "a"), None);
        let handed = trees.keep("c1", "a", vec![1_u8, 2]);
        assert_eq!(*handed, [1, 2]);
        assert_eq!(trees.kept("c1", "a").as_deref(), Some(&vec![1, 2]));
        // Another commit's, or another directory's, is not the one kept.
        assert_eq!(trees.kept("c2", "a"), None);
        assert_eq!(trees.kept("c1", ""), None);
        assert_eq!(trees.kept("c1", "a/b"), None);
        // The next one kept takes its place.
        trees.keep("c2", "", vec![3]);
        assert_eq!(trees.kept("c1", "a"), None);
        assert_eq!(trees.kept("c2", "").as_deref(), Some(&vec![3]));
    }

    #[test]
    fn a_tree_past_the_bound_is_handed_back_and_not_kept() {
        let trees = Trees::default();
        let full = trees.keep("c1", "", vec![0_u8; MOST_KEPT_ENTRIES]);
        assert_eq!(full.len(), MOST_KEPT_ENTRIES);
        assert_eq!(
            trees.kept("c1", "").map(|kept| kept.len()),
            Some(MOST_KEPT_ENTRIES)
        );
        let over = trees.keep("c2", "", vec![0_u8; MOST_KEPT_ENTRIES.saturating_add(1)]);
        assert_eq!(over.len(), MOST_KEPT_ENTRIES.saturating_add(1));
        assert_eq!(trees.kept("c2", ""), None);
        // The one before it is let go of too.
        assert_eq!(trees.kept("c1", ""), None);
    }

    #[test]
    fn a_lock_a_panic_left_is_still_read() {
        let trees = Trees::default();
        trees.keep("c1", "", vec![1_u8]);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = trees.last();
            panic!("a caller panicked with the lock held");
        }));
        assert!(caught.is_err());
        assert_eq!(trees.kept("c1", "").as_deref(), Some(&vec![1]));
    }
}
