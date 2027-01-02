//! A key-value store in memory.

use std::fmt;

use lunarlight_store::{
    Current, Cursor, Fleeting, Kv, MOST_KEY_BYTES, MemoryKv, Page, PageSize, Pair, Stamped,
    StoreError, Together, Versionstamp, Write, value_held,
};

use crate::awaited::awaited;
use crate::held::Held;

mod lagging;
mod meddled;

pub use lagging::{FalselyCurrent, LaggingKv};
pub use meddled::{KvCall, MeddledKv};

/// A [`Kv`] in memory, for the tests of what keeps its state in one: the store's
/// own [`MemoryKv`], which can be told to fail. It passes
/// [`kv_conformance`](crate::conformance::kv_conformance) as a real one does.
#[derive(Default)]
pub struct FakeKv {
    fails: Held<Option<StoreError>>,
    /// Whether it says that its host promises no single winner.
    unproven: bool,
    /// The largest value it keeps, where that is less than all it holds.
    most: Option<usize>,
    kv: MemoryKv,
}

/// Neither a key nor a value is shown.
impl fmt::Debug for FakeKv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FakeKv(..)")
    }
}

impl FakeKv {
    /// One that says, as a store whose host promises nothing does, that it is
    /// not known whether one of several writers wins.
    #[must_use]
    pub fn unproven() -> Self {
        Self {
            unproven: true,
            ..Self::default()
        }
    }

    /// One that keeps no value of more than `bytes`, as a store whose host
    /// bounds a value does, for a test of what is written near that bound.
    #[must_use]
    pub fn keeping(bytes: usize) -> Self {
        Self {
            most: Some(bytes),
            ..Self::default()
        }
    }

    /// Fails the next call with `error`, with nothing read or written.
    pub fn fail_next(&self, error: StoreError) {
        *self.fails.lock() = Some(error);
    }

    /// The store, once a call is waited for, unless the call is to fail.
    async fn answering(&self) -> Result<&MemoryKv, StoreError> {
        let failed = awaited(|| self.fails.lock().take()).await;
        failed.map_or(Ok(&self.kv), Err)
    }
}

impl Current for FakeKv {}

impl Fleeting for FakeKv {}

impl Kv for FakeKv {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.answering().await?.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        value_held(&value, self.most_value())?;
        self.answering().await?.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.answering().await?.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.answering().await?.list(prefix).await
    }

    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        self.answering().await?.keys(prefix).await
    }

    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        self.answering().await?.page(prefix, after, size).await
    }

    fn one_wins(&self) -> bool {
        !self.unproven
    }

    fn together(&self) -> usize {
        self.kv.together()
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        Write::held(&writes, MOST_KEY_BYTES, self.most_value())?;
        self.answering().await?.write_together(writes).await
    }

    /// The store in memory's, which is all it holds, unless it was made to
    /// [keep](Self::keeping) less.
    fn most_value(&self) -> usize {
        self.most.unwrap_or_else(|| self.kv.most_value())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::FailedKind;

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
    fn one_that_keeps_small_values_refuses_a_larger_one_alone_or_in_a_batch() {
        let kv = FakeKv::keeping(3);
        assert_eq!(kv.most_value(), 3);
        let key = |name: &str| vec![name.to_owned()];
        let batch = |name: &str, value: &[u8]| {
            finished(kv.write_together(vec![Write::Set {
                key: key(name),
                value: value.to_vec(),
                expected: None,
            }]))
        };
        let whole = finished(kv.set_if(&key("a"), vec![0; 3], None));
        assert!(whole.unwrap().is_some());
        assert!(matches!(batch("b", &[0; 3]), Ok(Together::Written(_))));
        let refused = finished(kv.set_if(&key("c"), vec![0; 4], None)).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(batch("c", &[0; 4]).unwrap_err(), refused);
        assert!(finished(kv.get(&key("c"))).unwrap().is_none());
    }

    #[test]
    fn it_keeps_the_portable_key_and_a_value_as_large_as_all_it_holds() {
        let kv = FakeKv::default();
        assert_eq!(kv.most_key(), lunarlight_store::MOST_KEY_BYTES);
        assert_eq!(kv.most_value(), MemoryKv::MOST);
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
    fn a_batch_that_is_told_to_fail_writes_nothing_and_the_next_is_written() {
        let (kv, key) = (FakeKv::default(), ["session".to_owned()]);
        let batch = || {
            vec![Write::Set {
                key: key.to_vec(),
                value: b"one".to_vec(),
                expected: None,
            }]
        };
        let away = StoreError::unavailable("the test took it away");
        kv.fail_next(away.clone());
        assert_eq!(finished(kv.write_together(batch())), Err(away));
        assert!(finished(kv.get(&key)).unwrap().is_none());
        let written = finished(kv.write_together(batch())).unwrap();
        let made = finished(kv.get(&key)).unwrap().unwrap().versionstamp;
        assert_eq!(written, Together::Written(vec![Some(made)]));
        assert_eq!(kv.together(), usize::MAX);
    }

    #[test]
    fn it_says_that_one_writer_wins_unless_it_is_an_unproven_one() {
        assert!(FakeKv::default().one_wins());
        assert!(!FakeKv::unproven().one_wins());
    }

    #[test]
    fn neither_a_key_nor_a_value_is_shown() {
        let kv = FakeKv::default();
        finished(kv.set_if(&["tok-4f9a".to_owned()], b"one".to_vec(), None)).unwrap();
        assert_eq!(format!("{kv:?}"), "FakeKv(..)");
    }
}
