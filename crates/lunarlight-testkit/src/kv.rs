//! A key-value store in memory.

use std::collections::BTreeMap;
use std::ops::Bound;

use lunarlight_store::{Cursor, Kv, Page, PageSize, Pair, Stamped, StoreError, Versionstamp};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Kv`] in memory, for the tests of what keeps its state in one. It passes
/// [`kv_conformance`](crate::conformance::kv_conformance) as a real one does.
#[derive(Debug, Default)]
pub struct FakeKv(Held<Store>);

/// What it holds, and how many writes it has taken: a versionstamp is the number
/// of the write, so none is given out twice.
#[derive(Default)]
struct Store {
    fails: Option<StoreError>,
    writes: u64,
    pairs: BTreeMap<Vec<String>, Stamped>,
}

impl Store {
    fn versionstamp(&self, key: &[String]) -> Option<&Versionstamp> {
        self.pairs.get(key).map(|stamped| &stamped.versionstamp)
    }

    fn set_if(
        &mut self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<&Versionstamp>,
    ) -> Option<Versionstamp> {
        if self.versionstamp(key) != expected {
            return None;
        }
        self.writes = self.writes.saturating_add(1);
        let versionstamp = Versionstamp(self.writes.to_string());
        let stamped = Stamped {
            value,
            versionstamp: versionstamp.clone(),
        };
        self.pairs.insert(key.to_vec(), stamped);
        Some(versionstamp)
    }

    fn delete_if(&mut self, key: &[String], expected: &Versionstamp) -> bool {
        self.versionstamp(key) == Some(expected) && self.pairs.remove(key).is_some()
    }

    fn list(&self, prefix: &[String]) -> Vec<Pair> {
        self.pairs
            .iter()
            .filter(|(key, _)| key.starts_with(prefix) && key.len() > prefix.len())
            .map(|(key, stamped)| Pair {
                key: key.clone(),
                value: stamped.value.clone(),
            })
            .collect()
    }

    /// The keys under `prefix` lie together in the order of the map, each
    /// after the prefix itself, so a page is read from the cursor's key on,
    /// or from the prefix, until a key is under another.
    fn page(
        &self,
        prefix: &[String],
        after: Option<&Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let from = match after {
            Some(cursor) => cursor.under(prefix)?,
            None => prefix,
        };
        let left = self
            .pairs
            .range::<[String], _>((Bound::Excluded(from), Bound::Unbounded))
            .map(|(key, _)| key)
            .take_while(|key| key.starts_with(prefix));
        Page::taken(prefix, left.cloned(), size)
    }
}

impl FakeKv {
    /// Fails the next call with `error`, with nothing read or written.
    pub fn fail_next(&self, error: StoreError) {
        self.0.lock().fails = Some(error);
    }

    /// The store, unless this call is to fail.
    fn answer<T>(&self, answer: impl FnOnce(&mut Store) -> T) -> Result<T, StoreError> {
        let mut store = self.0.lock();
        match store.fails.take() {
            Some(error) => Err(error),
            None => Ok(answer(&mut store)),
        }
    }
}

impl Kv for FakeKv {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        awaited(|| self.answer(|store| store.pairs.get(key).cloned())).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        awaited(|| self.answer(|store| store.set_if(key, value, expected.as_ref()))).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        awaited(|| self.answer(|store| store.delete_if(key, &expected))).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        awaited(|| self.answer(|store| store.list(prefix))).await
    }

    /// A page is read from the map where the cursor stands, and no key
    /// before it or past the page is.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        awaited(|| self.answer(|store| store.page(prefix, after.as_ref(), size)))
            .await
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::finished;

    #[test]
    fn a_call_that_is_told_to_fail_does_nothing_and_the_next_is_answered() {
        let (kv, key) = (FakeKv::default(), ["session".to_owned()]);
        let away = StoreError::unavailable("the test took it away");
        kv.fail_next(away.clone());
        let set = || finished(kv.set_if(&key, b"one".to_vec(), None));
        assert_eq!(set(), Err(away));
        assert!(finished(kv.get(&key)).unwrap().is_none());
        assert!(set().unwrap().is_some());
    }

    #[test]
    fn a_write_nobody_waits_for_is_not_made() {
        let (kv, key) = (FakeKv::default(), ["session".to_owned()]);
        drop(kv.set_if(&key, b"one".to_vec(), None));
        assert!(finished(kv.get(&key)).unwrap().is_none());
    }

    fn note(name: &str) -> Vec<String> {
        vec!["notes".to_owned(), name.to_owned()]
    }

    /// A store of the notes `a` to `d`, with a key before them, the prefix
    /// itself, a key under one of them and a key after them.
    fn of_notes() -> FakeKv {
        let kv = FakeKv::default();
        let beside = [
            vec!["drafts".to_owned(), "a".to_owned()],
            vec!["notes".to_owned()],
            vec!["notes".to_owned(), "b".to_owned(), "1".to_owned()],
            vec!["notesa".to_owned(), "a".to_owned()],
        ];
        let notes = ["c", "a", "d", "b"].map(note);
        for key in beside.iter().chain(&notes) {
            finished(kv.set_if(key, b"kept".to_vec(), None)).unwrap();
        }
        kv
    }

    #[test]
    fn a_page_is_read_from_its_cursor_on_in_the_order_of_the_keys() {
        let (kv, notes) = (of_notes(), ["notes".to_owned()]);
        let two = PageSize::new(2).unwrap();
        let first = finished(kv.page(&notes, None, two)).unwrap();
        assert_eq!(first.keys, [note("a"), note("b")]);
        assert_eq!(first.next, Cursor::after(&notes, &note("b")).ok());
        assert!(first.next.is_some());
        let second = finished(kv.page(&notes, first.next, two)).unwrap();
        let under = vec!["notes".to_owned(), "b".to_owned(), "1".to_owned()];
        assert_eq!(second.keys, [under.clone(), note("c")]);
        let last = finished(kv.page(&notes, second.next, two)).unwrap();
        assert_eq!(last.keys, [note("d")]);
        assert_eq!(last.next, None);
        let five = PageSize::new(5).unwrap();
        let whole = finished(kv.page(&notes, None, five)).unwrap();
        assert_eq!(whole.keys.len(), 5);
        assert_eq!(whole.next, None);
        let past = Cursor::after(&notes, &note("d")).ok();
        let none = finished(kv.page(&notes, past, five)).unwrap();
        assert_eq!(none.keys, Vec::<Vec<String>>::new());
        assert_eq!(none.next, None);
    }

    #[test]
    fn the_pages_of_the_whole_store_are_those_of_every_key() {
        let kv = of_notes();
        let most = PageSize::new(PageSize::MOST).unwrap();
        let whole = finished(kv.page(&[], None, most)).unwrap();
        let listed = finished(kv.keys(&[])).unwrap();
        assert_eq!(whole.keys, listed);
        assert_eq!(whole.keys.len(), 8);
        assert_eq!(whole.next, None);
    }

    #[test]
    fn a_page_is_refused_a_cursor_of_another_prefix_and_fails_as_it_is_told() {
        let (kv, notes) = (of_notes(), ["notes".to_owned()]);
        let one = PageSize::new(1).unwrap();
        let cursor = Cursor::after(&notes, &note("a")).ok();
        let refused = finished(kv.page(&["notesa".to_owned()], cursor, one)).unwrap_err();
        assert_eq!(
            refused.reason(),
            "a cursor is asked of the prefix it was answered for"
        );
        let away = StoreError::unavailable("the test took it away");
        kv.fail_next(away.clone());
        assert_eq!(finished(kv.page(&notes, None, one)), Err(away));
        assert_eq!(
            finished(kv.page(&notes, None, one)).unwrap().keys,
            [note("a")]
        );
    }

    #[test]
    fn neither_a_key_nor_a_value_is_shown() {
        let kv = FakeKv::default();
        finished(kv.set_if(&["tok-4f9a".to_owned()], b"one".to_vec(), None)).unwrap();
        assert_eq!(format!("{kv:?}"), "FakeKv(..)");
    }
}
