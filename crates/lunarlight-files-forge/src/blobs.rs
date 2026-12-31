//! The blobs a handle read, kept by their sha.
//!
//! A blob's sha is the hash of what it holds, so what was read under one
//! sha is what that sha holds at every commit and every path. On GitHub
//! and Forgejo the sha is also the revision a write names, so a file
//! whose blob the handle kept is read again with no request. GitLab's
//! revision is the last commit that changed the file, which a blob does
//! not say, so there nothing is kept.
//!
//! It is kept as the trees are: behind a lock of the standard library,
//! held for the look and the swap alone and across no wait, so it needs no
//! runtime. It is the handle's own and gone with it, and its `Debug`, which
//! the handle does not show, is written by no one: what a blob holds may be
//! a credential.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many bytes of blobs a handle keeps at most, together: past it the
/// one kept longest ago is let go of first. A blob larger than this alone
/// is not kept.
pub const MOST_KEPT_BLOB_BYTES: usize = 4 << 20;

/// The blobs a handle read, by their sha.
#[derive(Default)]
pub(crate) struct Blobs {
    kept: Mutex<Kept>,
}

/// What is kept: each blob by its sha, the shas the oldest first, and how
/// many bytes they hold together.
#[derive(Default)]
struct Kept {
    by_sha: HashMap<String, Arc<[u8]>>,
    order: VecDeque<String>,
    bytes: usize,
}

impl Blobs {
    /// What is kept. A caller that panicked while it held the lock left
    /// it whole: each blob is let go of before its bytes are counted off,
    /// and counted on after it is in.
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the blob `sha` holds, where it is kept.
    pub(crate) fn get(&self, sha: &str) -> Option<Arc<[u8]>> {
        self.kept().by_sha.get(sha).map(Arc::clone)
    }

    /// Keeps `contents` as what the blob `sha` holds, letting go of the
    /// oldest until it fits within [`MOST_KEPT_BLOB_BYTES`].
    pub(crate) fn keep(&self, sha: &str, contents: &[u8]) {
        if contents.len() > MOST_KEPT_BLOB_BYTES {
            return;
        }
        let mut kept = self.kept();
        if kept.by_sha.contains_key(sha) {
            return;
        }
        // What is kept is never past the bound, and `contents` is within
        // it, so the oldest run out only once it fits.
        while kept.bytes.saturating_add(contents.len()) > MOST_KEPT_BLOB_BYTES
            && let Some(oldest) = kept.order.pop_front()
        {
            if let Some(gone) = kept.by_sha.remove(&oldest) {
                kept.bytes = kept.bytes.saturating_sub(gone.len());
            }
        }
        kept.by_sha.insert(sha.to_owned(), Arc::from(contents));
        kept.order.push_back(sha.to_owned());
        kept.bytes = kept.bytes.saturating_add(contents.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blob_is_kept_by_its_sha() {
        let blobs = Blobs::default();
        assert!(blobs.get("b1").is_none());
        blobs.keep("b1", b"one");
        assert_eq!(blobs.get("b1").as_deref(), Some(&b"one"[..]));
        // A sha holds what it held: a second keep changes nothing.
        blobs.keep("b1", b"other");
        assert_eq!(blobs.get("b1").as_deref(), Some(&b"one"[..]));
        assert!(blobs.get("b2").is_none());
    }

    #[test]
    fn the_oldest_is_let_go_of_past_the_bound() {
        let blobs = Blobs::default();
        let half = vec![0_u8; MOST_KEPT_BLOB_BYTES.div_ceil(2)];
        blobs.keep("b1", &half);
        blobs.keep("b2", &half);
        assert!(blobs.get("b1").is_some());
        blobs.keep("b3", b"x");
        assert!(blobs.get("b1").is_none());
        assert!(blobs.get("b2").is_some());
        assert!(blobs.get("b3").is_some());
        assert_eq!(blobs.kept().bytes, half.len().saturating_add(1));
    }

    #[test]
    fn a_blob_past_the_bound_alone_is_not_kept() {
        let blobs = Blobs::default();
        blobs.keep("b1", b"one");
        blobs.keep("b2", &vec![0_u8; MOST_KEPT_BLOB_BYTES.saturating_add(1)]);
        assert!(blobs.get("b2").is_none());
        assert!(blobs.get("b1").is_some());
        let whole = vec![0_u8; MOST_KEPT_BLOB_BYTES];
        blobs.keep("b3", &whole);
        assert!(blobs.get("b3").is_some());
        assert!(blobs.get("b1").is_none());
    }
}
