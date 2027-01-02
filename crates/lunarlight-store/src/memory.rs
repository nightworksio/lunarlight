//! A key-value store in this process's memory, which a stop empties.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Bound;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::current::Current;
use crate::error::StoreError;
use crate::fleeting::Fleeting;
use crate::kv::{Kv, MOST_KEY_BYTES, Pair, Stamped, Versionstamp, key_held, value_held};
use crate::page::{Cursor, Page, PageSize};
use crate::together::{Together, Write};

/// A [`Kv`] in this process's memory, for a program that has no store of its
/// own.
///
/// **What it holds is gone once the program stops**, and no other process
/// sees it. It keeps the rest of the port's promises: of several writers that
/// expect the same, one wins, and a versionstamp is never given out twice.
///
/// It holds at most so many bytes, keys and values together, each entry and
/// each part of a key counted with what it costs besides its bytes, and a
/// write there is no room for is not made: a store that is filled by whoever
/// sends to it would otherwise end the program.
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

/// The refusal of a write a store that holds at most `most` bytes has no
/// room for: for `what` it would keep.
fn full(most: usize, what: &str) -> StoreError {
    StoreError::unavailable(format!(
        "a store in memory holds at most {most} bytes, and has no room for {what}"
    ))
}

/// What an entry costs besides its bytes: its node in the map, its
/// versionstamp and the vector of its key's parts, near enough.
const ENTRY_BYTES: usize = 64;

/// What a part of a key costs besides its bytes.
const PART_BYTES: usize = size_of::<String>();

/// How many bytes `value` counts for at `key`: its bytes, and what each
/// entry and each part costs besides, so that a key of empty parts and an
/// empty value is no entry for nothing.
fn size(key: &[String], value: &[u8]) -> usize {
    let parts = key.iter().map(|part| part.len().saturating_add(PART_BYTES));
    parts.fold(
        value.len().saturating_add(ENTRY_BYTES),
        usize::saturating_add,
    )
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
        let bytes = self.after(self.bytes, key, Some(&value));
        if bytes > most {
            return Err(full(most, "the value"));
        }
        self.bytes = bytes;
        Ok(Some(self.put(key, value)))
    }

    /// How many bytes are held once `key` holds `value`, or nothing where
    /// it is `None`, of `bytes` held before.
    fn after(&self, bytes: usize, key: &[String], value: Option<&[u8]>) -> usize {
        let kept = bytes.saturating_sub(self.at(key));
        kept.saturating_add(value.map_or(0, |value| size(key, value)))
    }

    /// Puts `value` at `key`, with the versionstamp of the next write, which
    /// it answers. Its bytes are counted by the caller.
    fn put(&mut self, key: &[String], value: Vec<u8>) -> Versionstamp {
        self.writes = self.writes.saturating_add(1);
        let versionstamp = Versionstamp(self.writes.to_string());
        let stamped = Stamped {
            value,
            versionstamp: versionstamp.clone(),
        };
        self.pairs.insert(key.to_vec(), stamped);
        versionstamp
    }

    /// Makes every one of `writes` or none, under the one lock the caller
    /// holds: each is checked, and the room for all of them counted, before
    /// any is made.
    fn together(&mut self, writes: Vec<Write>, most: usize) -> Result<Together, StoreError> {
        Write::checked(&writes, usize::MAX)?;
        Write::held(&writes, MOST_KEY_BYTES, most)?;
        let moved = writes
            .iter()
            .position(|write| self.versionstamp(write.key()) != write.expected());
        if let Some(moved) = moved.and_then(|place| Together::moved(&writes, place)) {
            return Ok(moved);
        }
        // Each key is written once, so what each holds before is what the
        // others leave it.
        let bytes = writes.iter().fold(self.bytes, |bytes, write| match write {
            Write::Set { key, value, .. } => self.after(bytes, key, Some(value)),
            Write::Delete { key, .. } => self.after(bytes, key, None),
            Write::Check { .. } => bytes,
        });
        if bytes > most {
            return Err(full(most, "the values"));
        }
        self.bytes = bytes;
        let written = writes.into_iter().map(|write| match write {
            Write::Set { key, value, .. } => Some(self.put(&key, value)),
            Write::Delete { key, .. } => {
                self.pairs.remove(&key);
                None
            }
            Write::Check { .. } => None,
        });
        Ok(Together::Written(written.collect()))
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

/// `key`, where it has a part: one of none is refused, as every other store
/// refuses it.
fn parted(key: &[String]) -> Result<&[String], StoreError> {
    if key.is_empty() {
        Err(StoreError::partless())
    } else {
        Ok(key)
    }
}

/// Nothing else keeps what it holds, so a read sees every write before it.
impl Current for MemoryKv {}

/// It is a map of this process's own.
impl Fleeting for MemoryKv {}

/// Every call answers at once, and does nothing until it is waited for.
impl Kv for MemoryKv {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let held = parted(key).map(|key| self.rows().pairs.get(key).cloned());
        std::future::ready(held).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        key_held(key, MOST_KEY_BYTES)?;
        value_held(&value, self.most)?;
        let set = parted(key)
            .and_then(|key| self.rows().set_if(key, value, expected.as_ref(), self.most));
        std::future::ready(set).await
    }

    /// No value is larger than all it holds.
    fn most_value(&self) -> usize {
        self.most
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let deleted = parted(key).map(|key| self.rows().delete_if(key, &expected));
        std::future::ready(deleted).await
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

    /// Every batch it is given, as many writes as it holds, under one lock,
    /// so no reader sees one write of it made and another not.
    fn together(&self) -> usize {
        usize::MAX
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        let written = self.rows().together(writes, self.most);
        std::future::ready(written).await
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

    /// A record laid under a longer key than it writes is no other's to leave.
    #[test]
    fn a_longer_key_is_read_listed_moved_and_deleted_and_not_written() {
        let kv = MemoryKv::new();
        let long = vec!["n".to_owned(), "k".repeat(MOST_KEY_BYTES)];
        let stamp = kv.rows().put(&long, b"left".to_vec());
        assert_eq!(now(kv.get(&long)).unwrap().unwrap().value, b"left");
        assert_eq!(now(kv.keys(&long[..1])), Ok(vec![long.clone()]));
        let refused = key_held(&long, MOST_KEY_BYTES).err();
        let again = now(kv.set_if(&long, b"again".to_vec(), Some(stamp.clone())));
        assert_eq!(again.err(), refused);
        let set = Write::Set {
            key: at("a"),
            value: b"left".to_vec(),
            expected: None,
        };
        let gone = |expected| Write::Delete {
            key: long.clone(),
            expected,
        };
        let moved = now(kv.write_together(vec![gone(stamp), set]));
        assert!(matches!(moved, Ok(Together::Written(_))));
        assert_eq!(now(kv.get(&long)), Ok(None));
        let stamp = kv.rows().put(&long, b"left".to_vec());
        assert_eq!(now(kv.delete_if(&long, stamp)), Ok(true));
    }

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

    /// What a key of two one-byte parts costs besides its value.
    const ONE: usize = ENTRY_BYTES + 2 * (PART_BYTES + 1);

    #[test]
    fn a_write_there_is_no_room_for_is_not_made_until_there_is() {
        // A pair with five bytes of a value, and one more with three.
        let most = 2 * ONE + 8;
        let kv = MemoryKv::holding(most);
        let first = set(&kv, "a", "12345", None).unwrap();
        assert!(set(&kv, "b", "123", None).is_some());
        let full = now(kv.set_if(&at("c"), Vec::new(), None)).unwrap_err();
        assert_eq!(full.failed(), crate::FailedKind::Unavailable);
        assert!(
            full.reason().contains(&format!("at most {most} bytes")),
            "{full}"
        );
        assert_eq!(now(kv.get(&at("c"))).unwrap(), None);
        // A value in place of another counts for what it adds alone.
        let grown = now(kv.set_if(&at("a"), b"123456".to_vec(), Some(first.clone())));
        assert!(grown.is_err());
        let kept = now(kv.get(&at("a"))).unwrap().unwrap();
        assert_eq!(
            (kept.value.as_slice(), &kept.versionstamp),
            (&b"12345"[..], &first)
        );
        let less = set(&kv, "a", "1234", Some(first)).unwrap();
        // What is deleted leaves its room.
        assert!(now(kv.delete_if(&at("a"), less)).unwrap());
        assert!(set(&kv, "c", "12345", None).is_some());
        assert!(now(kv.set_if(&at("d"), Vec::new(), None)).is_err());
    }

    #[test]
    fn a_key_of_no_parts_is_refused_as_every_store_refuses_it() {
        let kv = MemoryKv::new();
        let refused = now(kv.set_if(&[], b"1".to_vec(), None)).unwrap_err();
        assert_eq!(refused.reason(), StoreError::partless().reason());
        assert_eq!(refused.failed(), crate::FailedKind::Refused);
        assert!(now(kv.get(&[])).is_err());
        let made = set(&kv, "a", "1", None).unwrap();
        assert!(now(kv.delete_if(&[], made)).is_err());
        assert_eq!(now(kv.list(&[])).unwrap().len(), 1);
    }

    #[test]
    fn a_key_of_empty_parts_and_an_empty_value_counts_for_what_it_costs() {
        let kv = MemoryKv::holding(ENTRY_BYTES + 2 * PART_BYTES);
        let empty = |parts: usize| vec![String::new(); parts];
        assert!(
            now(kv.set_if(&empty(2), Vec::new(), None))
                .unwrap()
                .is_some()
        );
        assert!(now(kv.set_if(&empty(3), Vec::new(), None)).is_err());
        assert!(now(kv.set_if(&empty(1), Vec::new(), None)).is_err());
    }

    #[test]
    fn a_write_that_expects_another_version_is_told_so_though_there_is_no_room() {
        let kv = MemoryKv::holding(ONE + 1);
        set(&kv, "a", "1", None).unwrap();
        assert_eq!(set(&kv, "a", "123", None), None);
    }

    #[test]
    fn a_value_larger_than_all_it_holds_is_refused_before_anything_is_read() {
        let kv = MemoryKv::holding(200);
        assert_eq!(kv.most_value(), 200);
        set(&kv, "a", "1", None).unwrap();
        // The bound is told before the versionstamp is compared.
        let refused = now(kv.set_if(&at("a"), vec![b'1'; 201], None)).unwrap_err();
        assert_eq!(refused.failed(), crate::FailedKind::Refused);
        assert_eq!(
            refused.reason(),
            "the value is larger than the 200 bytes the store keeps"
        );
        assert_eq!(MemoryKv::new().most_value(), MemoryKv::MOST);
    }

    #[test]
    fn a_key_longer_than_every_store_keeps_is_not_written_and_nothing_is_at_it() {
        let kv = MemoryKv::new();
        // Each part is counted with a byte that closes it.
        let most = vec!["k".repeat(510), String::new()];
        let longer = vec!["k".repeat(511), String::new()];
        let stamp = now(kv.set_if(&most, b"1".to_vec(), None)).unwrap().unwrap();
        assert!(now(kv.get(&most)).unwrap().is_some());
        let refused = now(kv.set_if(&longer, b"1".to_vec(), None)).unwrap_err();
        assert_eq!(refused.failed(), crate::FailedKind::Refused);
        assert_eq!(
            refused.reason(),
            "the key is longer than the 512 bytes the store keeps, its parts' and one for each part"
        );
        assert_eq!(now(kv.get(&longer)), Ok(None));
        assert_eq!(now(kv.delete_if(&longer, stamp.clone())), Ok(false));
        assert!(now(kv.delete_if(&most, stamp)).unwrap());
    }

    #[test]
    fn a_batch_there_is_no_room_for_writes_none_of_it() {
        // Two pairs of three bytes of a value each.
        let most = 2 * ONE + 6;
        let kv = MemoryKv::holding(most);
        let a = set(&kv, "a", "123", None).unwrap();
        let grown = vec![
            Write::Set {
                key: at("a"),
                value: b"1234".to_vec(),
                expected: Some(a.clone()),
            },
            Write::Set {
                key: at("b"),
                value: b"123".to_vec(),
                expected: None,
            },
        ];
        let full = now(kv.write_together(grown)).unwrap_err();
        assert_eq!(full.failed(), crate::FailedKind::Unavailable);
        assert!(full.reason().contains("no room for the values"), "{full}");
        assert_eq!(now(kv.get(&at("b"))).unwrap(), None);
        // What a delete of the batch frees is room for its other writes,
        // which may fill the store to the byte.
        // A key that is only checked keeps the room it has.
        let checked = vec![
            Write::Check {
                key: at("a"),
                expected: Some(a.clone()),
            },
            Write::Set {
                key: at("b"),
                value: b"1234".to_vec(),
                expected: None,
            },
        ];
        let full = now(kv.write_together(checked)).unwrap_err();
        assert!(full.reason().contains("no room for the values"), "{full}");
        let swapped = vec![
            Write::Delete {
                key: at("a"),
                expected: a,
            },
            Write::Set {
                key: at("b"),
                value: vec![b'1'; most - ONE],
                expected: None,
            },
        ];
        let written = now(kv.write_together(swapped)).unwrap();
        assert!(
            matches!(&written, Together::Written(stamps) if stamps.len() == 2 && stamps[0].is_none()),
            "{written:?}"
        );
        assert_eq!(now(kv.get(&at("a"))).unwrap(), None);
        assert_eq!(kv.together(), usize::MAX);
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
