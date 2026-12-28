//! A key-value store in this process's memory, which a stop empties.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Bound;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::current::Current;
use crate::error::StoreError;
use crate::kv::{Kv, Pair, Stamped, Versionstamp};
use crate::page::{Cursor, Page, PageSize};

/// A [`Kv`] in this process's memory, for a program that has no store of its
/// own.
///
/// **What it holds is gone once the program stops**, and no other process
/// sees it. It keeps the rest of the port's promises: of several writers that
/// expect the same, one wins, and a versionstamp is never given out twice.
///
/// It holds at most so many bytes, keys and values together, and a write there
/// is no room for is not made: a store that is filled by whoever sends to it
/// would otherwise end the program.
pub struct MemoryKv {
    held: Mutex<Rows>,
    most: usize,
}

/// What it holds, and how many writes it has taken: a versionstamp is the
/// number of the write, so none is given out twice.
#[derive(Default)]
struct Rows {
    writes: u64,
    bytes: usize,
    pairs: BTreeMap<Vec<String>, Stamped>,
}

/// How many bytes `value` counts for at `key`.
fn size(key: &[String], value: &[u8]) -> usize {
    let parts = key.iter().map(String::len);
    parts.fold(value.len(), usize::saturating_add)
}

impl Rows {
    fn versionstamp(&self, key: &[String]) -> Option<&Versionstamp> {
        self.pairs.get(key).map(|stamped| &stamped.versionstamp)
    }

    /// How many bytes are held at `key`.
    fn at(&self, key: &[String]) -> usize {
        let held = self.pairs.get(key);
        held.map_or(0, |stamped| size(key, &stamped.value))
    }

    fn set_if(
        &mut self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<&Versionstamp>,
        most: usize,
    ) -> Result<Option<Versionstamp>, StoreError> {
        if self.versionstamp(key) != expected {
            return Ok(None);
        }
        let kept = self.bytes.saturating_sub(self.at(key));
        let bytes = kept.saturating_add(size(key, &value));
        if bytes > most {
            return Err(StoreError::unavailable(format!(
                "a store in memory holds at most {most} bytes, and has no room for the value"
            )));
        }
        self.bytes = bytes;
        self.writes = self.writes.saturating_add(1);
        let versionstamp = Versionstamp(self.writes.to_string());
        let stamped = Stamped {
            value,
            versionstamp: versionstamp.clone(),
        };
        self.pairs.insert(key.to_vec(), stamped);
        Ok(Some(versionstamp))
    }

    fn delete_if(&mut self, key: &[String], expected: &Versionstamp) -> bool {
        if self.versionstamp(key) != Some(expected) {
            return false;
        }
        self.bytes = self.bytes.saturating_sub(self.at(key));
        self.pairs.remove(key).is_some()
    }

    /// The pairs under `prefix`, which lie together in the order of the map,
    /// each after the prefix itself.
    fn under<'a>(
        &'a self,
        prefix: &'a [String],
        from: &[String],
    ) -> impl Iterator<Item = (&'a Vec<String>, &'a Stamped)> {
        self.pairs
            .range::<[String], _>((Bound::Excluded(from), Bound::Unbounded))
            .take_while(move |(key, _)| key.starts_with(prefix))
    }
}

impl Default for MemoryKv {
    fn default() -> Self {
        Self::new()
    }
}

/// Neither a key nor a value is shown.
impl fmt::Debug for MemoryKv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryKv")
            .field("most", &self.most)
            .finish_non_exhaustive()
    }
}

impl MemoryKv {
    /// The most bytes one holds unless it is told otherwise: 64 MiB.
    pub const MOST: usize = 64 * 1024 * 1024;

    /// An empty store, which holds [`MOST`](Self::MOST) bytes.
    #[must_use]
    pub const fn new() -> Self {
        Self::holding(Self::MOST)
    }

    /// An empty store, which holds at most `bytes` bytes.
    #[must_use]
    pub const fn holding(bytes: usize) -> Self {
        Self {
            held: Mutex::new(Rows {
                writes: 0,
                bytes: 0,
                pairs: BTreeMap::new(),
            }),
            most: bytes,
        }
    }

    /// What it holds. Nothing here panics while it holds the lock, and what is
    /// held is whole between two calls.
    fn rows(&self) -> MutexGuard<'_, Rows> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Nothing else keeps what it holds, so a read sees every write before it.
impl Current for MemoryKv {}

/// Every call answers at once, and does nothing until it is waited for.
impl Kv for MemoryKv {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let held = self.rows().pairs.get(key).cloned();
        std::future::ready(Ok(held)).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let set = self.rows().set_if(key, value, expected.as_ref(), self.most);
        std::future::ready(set).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let deleted = self.rows().delete_if(key, &expected);
        std::future::ready(Ok(deleted)).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let listed = self
            .rows()
            .under(prefix, prefix)
            .map(|(key, stamped)| Pair {
                key: key.clone(),
                value: stamped.value.clone(),
            })
            .collect();
        std::future::ready(Ok(listed)).await
    }

    /// The values are not copied for their keys.
    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let keys = {
            let rows = self.rows();
            let keys = rows.under(prefix, prefix).map(|(key, _)| key.clone());
            keys.collect()
        };
        std::future::ready(Ok(keys)).await
    }

    /// A page is read from the map where the cursor stands, and no key before
    /// it or past the page is. The order is that of the keys' parts, each
    /// compared byte by byte.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let from = match &after {
            Some(cursor) => cursor.under(prefix)?,
            None => prefix,
        };
        let page = {
            let rows = self.rows();
            let left = rows.under(prefix, from).map(|(key, _)| key.clone());
            Page::taken(prefix, left, size)
        };
        std::future::ready(page).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::now;

    fn at(name: &str) -> Vec<String> {
        vec!["n".to_owned(), name.to_owned()]
    }

    fn set(
        kv: &MemoryKv,
        name: &str,
        value: &str,
        expected: Option<Versionstamp>,
    ) -> Option<Versionstamp> {
        now(kv.set_if(&at(name), value.into(), expected)).unwrap()
    }

    #[test]
    fn a_write_there_is_no_room_for_is_not_made_until_there_is() {
        // Two bytes of a key and five of a value, and one more pair of two
        // and three.
        let kv = MemoryKv::holding(12);
        let first = set(&kv, "a", "12345", None).unwrap();
        assert!(set(&kv, "b", "123", None).is_some());
        let full = now(kv.set_if(&at("c"), Vec::new(), None)).unwrap_err();
        assert_eq!(full.failed(), crate::FailedKind::Unavailable);
        assert!(full.reason().contains("at most 12 bytes"), "{full}");
        assert_eq!(now(kv.get(&at("c"))).unwrap(), None);
        // A value in place of another counts for what it adds alone.
        let grown = now(kv.set_if(&at("a"), b"123456".to_vec(), Some(first.clone())));
        assert!(grown.is_err());
        let kept = now(kv.get(&at("a"))).unwrap().unwrap();
        assert_eq!(
            (kept.value.as_slice(), &kept.versionstamp),
            (&b"12345"[..], &first)
        );
        let less = set(&kv, "a", "123", Some(first)).unwrap();
        assert!(set(&kv, "c", "", None).is_some());
        // What is deleted leaves its room.
        assert!(now(kv.delete_if(&at("a"), less)).unwrap());
        assert!(set(&kv, "d", "123", None).is_some());
        assert!(now(kv.set_if(&at("e"), Vec::new(), None)).is_err());
    }

    #[test]
    fn a_write_that_expects_another_version_is_told_so_though_there_is_no_room() {
        let kv = MemoryKv::holding(3);
        set(&kv, "a", "1", None).unwrap();
        assert_eq!(set(&kv, "a", "12345", None), None);
    }

    #[test]
    fn it_lists_the_keys_under_a_prefix_and_no_other() {
        let kv = MemoryKv::new();
        for name in ["b", "a"] {
            set(&kv, name, "1", None).unwrap();
        }
        let other = ["m".to_owned(), "c".to_owned()];
        now(kv.set_if(&other, b"1".to_vec(), None)).unwrap();
        let listed = now(kv.keys(&["n".to_owned()])).unwrap();
        assert_eq!(listed, [at("a"), at("b")]);
    }

    #[test]
    fn it_shows_how_much_it_holds_at_most_and_nothing_of_what_it_does() {
        let kv = MemoryKv::default();
        set(&kv, "tok-4f9a", "one", None).unwrap();
        assert_eq!(format!("{kv:?}"), "MemoryKv { most: 67108864, .. }");
        assert!(kv.one_wins());
    }
}
