use std::sync::Mutex;

use lunarlight_testkit::key;

use super::*;
use crate::kv::{Pair, Stamped, Versionstamp};
use crate::memory::MemoryKv;
use crate::page::Page;
use crate::testing::now;

/// A store in memory that counts the pages it is asked for, and fails what
/// it is told to.
#[derive(Default)]
struct Told {
    kv: MemoryKv,
    /// How many keys each page was asked for.
    pages: Mutex<Vec<usize>>,
    /// Whether each page is answered with no key and a cursor, as by a
    /// store that reads past what is no key of a listing.
    empty: bool,
    /// Whether the next page is not answered.
    unread: Mutex<bool>,
    /// Whether no write is answered.
    unwritten: bool,
}

fn away() -> StoreError {
    StoreError::unavailable("no answer in 5s")
}

impl Kv for Told {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        if self.unwritten {
            return Err(away());
        }
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(prefix).await
    }

    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        self.pages.lock().unwrap().push(size.get());
        if std::mem::take(&mut *self.unread.lock().unwrap()) {
            return Err(away());
        }
        if self.empty {
            let past = [prefix, &["x".to_owned()]].concat();
            let next = Some(Cursor::after(prefix, &past)?);
            return Ok(Page {
                keys: Vec::new(),
                next,
            });
        }
        self.kv.page(prefix, after, size).await
    }
}

/// The entry of `one`, due at `at`.
fn entry(at: i64, one: &str) -> Vec<String> {
    key(&["due", &digits(at), one])
}

/// Keeps something at `key`.
fn put(kv: &impl Kv, key: &[String]) {
    assert!(now(kv.set_if(key, b"1".to_vec(), None)).unwrap().is_some());
}

/// What is left to read of `reading`, by the last part of each key.
fn left(reading: &mut Reading<'_, Told>) -> Vec<String> {
    let mut read = Vec::new();
    while let Some(key) = now(reading.read()).unwrap() {
        read.push(key.last().unwrap().clone());
    }
    read
}

#[test]
fn an_instant_is_written_in_digits_whose_order_is_that_of_time() {
    let instants = [i64::MIN, -1, 0, 1, 60_000, i64::MAX];
    let written = instants.map(digits);
    assert_eq!(
        written[..4],
        [
            "0000000000000000",
            "7fffffffffffffff",
            "8000000000000000",
            "8000000000000001"
        ]
    );
    assert_eq!(written[5], "ffffffffffffffff");
    assert!(written.is_sorted());
    let read: Vec<Option<i64>> = written.iter().map(|digits| instant(digits)).collect();
    assert_eq!(read, instants.map(Some));
    for digits in [
        "",
        "800000000000000",
        "80000000000000000",
        "800000000000000A",
        "+00000000000000a",
        "-000000000000001",
        "g000000000000000",
    ] {
        assert_eq!(instant(digits), None, "{digits}");
    }
}

#[test]
fn a_reading_ends_at_the_first_entry_that_is_not_due() {
    let kv = Told::default();
    for (at, one) in [(7, "c"), (-5, "a"), (5, "b"), (6, "later")] {
        put(&kv, &entry(at, one));
    }
    // A key of no instant stands where the store's order has it.
    put(&kv, &key(&["due", "0", "none"]));
    let mut reading = Reading::new(&kv, key(&["due"]), 5, 9);
    assert_eq!(left(&mut reading), ["none", "a", "b"]);
    // It has ended, and asks for nothing more.
    assert_eq!(now(reading.read()), Ok(None));
    assert_eq!(*kv.pages.lock().unwrap(), [9]);
    let shown = format!("{:?}", Reading::new(&kv, entry(0, "a"), 5, 9));
    assert_eq!(shown, "Reading { now: 5, looks: 9, .. }");
}

#[test]
fn a_reading_looks_at_no_more_entries_than_it_may() {
    let kv = Told::default();
    let all: Vec<String> = (0..1005).map(|n| format!("n{n:04}")).collect();
    for one in &all {
        put(&kv, &entry(0, one));
    }
    for (most, asked) in [
        (0, vec![]),
        (2, vec![2]),
        (1003, vec![1000, 3]),
        (usize::MAX, vec![1000, 1000]),
    ] {
        kv.pages.lock().unwrap().clear();
        let read = left(&mut Reading::new(&kv, key(&["due"]), 0, most));
        assert_eq!(read, all[..most.min(all.len())], "{most}");
        assert_eq!(*kv.pages.lock().unwrap(), asked, "{most}");
    }
    // A page with no key is a look too.
    let empty = Told {
        empty: true,
        ..Told::default()
    };
    let mut reading = Reading::new(&empty, key(&["due"]), 0, 3);
    assert_eq!(left(&mut reading), Vec::<String>::new());
    assert_eq!(*empty.pages.lock().unwrap(), [3, 2, 1]);
}

#[test]
fn a_page_that_was_not_answered_is_asked_for_again() {
    let kv = Told::default();
    put(&kv, &entry(0, "a"));
    *kv.unread.lock().unwrap() = true;
    let mut reading = Reading::new(&kv, key(&["due"]), 0, 9);
    assert_eq!(now(reading.read()), Err(away()));
    assert_eq!(left(&mut reading), ["a"]);
}

#[test]
fn an_entry_moves_with_its_record() {
    let kv = Told::default();
    let (one, two) = (entry(1, "a"), entry(2, "a"));
    let there = |key: &[String]| now(kv.get(key)).unwrap().map(|kept| kept.value);
    now(moved(&kv, None, Some(&one), b"mark"));
    assert_eq!(there(&one), Some(b"mark".to_vec()));
    now(moved(&kv, Some(&one), Some(&two), b"mark"));
    assert_eq!((there(&one), there(&two)), (None, Some(b"mark".to_vec())));
    // One that stays where it is, is left as it is.
    now(moved(&kv, Some(&two), Some(&two), b"other"));
    assert_eq!(there(&two), Some(b"mark".to_vec()));
    now(moved(&kv, Some(&two), None, b"mark"));
    assert_eq!(there(&two), None);
    now(let_go(&kv, &two));
}

/// The stretch of the next `most` keys under `n`, by their last parts, and
/// whether it is this look's alone.
fn looked(kv: &Told, most: usize) -> (Vec<String>, bool) {
    let stretch = now(Stretch::next(kv, &key(&["n"]), &key(&["place"]), most)).unwrap();
    let names = stretch.keys.iter().map(|key| key.last().unwrap().clone());
    (names.collect(), stretch.is_ours)
}

#[test]
fn each_look_goes_on_from_where_the_last_one_stopped() {
    let kv = Told::default();
    assert_eq!(looked(&kv, 2), (Vec::new(), true));
    for one in ["a", "b", "c"] {
        put(&kv, &key(&["n", one]));
    }
    let names = |names: &[&str]| (key(names), true);
    assert_eq!(looked(&kv, 2), names(&["a", "b"]));
    assert_eq!(looked(&kv, 2), names(&["c"]));
    // The last was looked at, so the next look starts at the first again.
    assert!(now(kv.get(&key(&["place"]))).unwrap().is_none());
    assert_eq!(looked(&kv, 2), names(&["a", "b"]));
    assert_eq!(looked(&kv, 0), names(&[]));
}

#[test]
fn a_stretch_longer_than_a_page_is_read_in_pages() {
    let kv = Told::default();
    for n in 0..150 {
        put(&kv, &key(&["n", &format!("{n:03}")]));
    }
    assert_eq!(looked(&kv, 120).0.len(), 120);
    assert_eq!(*kv.pages.lock().unwrap(), [100, 20]);
}

#[test]
fn a_place_that_cannot_be_read_from_is_let_go_of() {
    let other = Cursor::after(&key(&["other"]), &key(&["other", "a"])).unwrap();
    for (place, read) in [("no cursor".to_owned(), true), (other.expose(), false)] {
        let kv = Told::default();
        put(&kv, &key(&["n", "a"]));
        let set = now(kv.set_if(&key(&["place"]), place.into_bytes(), None));
        assert!(set.unwrap().is_some());
        let first = now(Stretch::next(&kv, &key(&["n"]), &key(&["place"]), 2));
        assert_eq!(first.is_ok(), read);
        assert!(now(kv.get(&key(&["place"]))).unwrap().is_none());
        assert_eq!(looked(&kv, 2).0, ["a"]);
    }
    // With no place to let go of, the failure is the store's.
    let kv = Told::default();
    *kv.unread.lock().unwrap() = true;
    let failed = now(Stretch::next(&kv, &key(&["n"]), &key(&["place"]), 2));
    assert_eq!(failed.map(|stretch| stretch.is_ours), Err(away()));
}

#[test]
fn a_stretch_whose_place_cannot_be_written_is_looked_at_all_the_same() {
    let mut kv = Told::default();
    for one in ["a", "b"] {
        put(&kv, &key(&["n", one]));
    }
    kv.unwritten = true;
    assert_eq!(looked(&kv, 1), (key(&["a"]), true));
    assert_eq!(looked(&kv, 1), (key(&["a"]), true));
}

/// A store whose place another moves on between its reading and its
/// writing.
struct Overtaken(MemoryKv);

impl Kv for Overtaken {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        std::future::ready(Ok(None))
    }

    fn delete_if(
        &self,
        _: &[String],
        _: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        std::future::ready(Ok(false))
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

#[test]
fn a_stretch_another_was_handed_first_says_so() {
    let kv = MemoryKv::new();
    for one in ["a", "b"] {
        put(&kv, &key(&["n", one]));
    }
    let store = Overtaken(kv);
    let stretch = now(Stretch::next(&store, &key(&["n"]), &key(&["place"]), 1)).unwrap();
    assert!(!stretch.is_ours);
    let shown = format!("{stretch:?}");
    assert_eq!(shown, "Stretch { keys: [REDACTED], is_ours: false }");
    // The last stretch lets go of the place, which another did first.
    let after = Cursor::after(&key(&["n"]), &key(&["n", "a"])).unwrap();
    let set = now(store
        .0
        .set_if(&key(&["place"]), after.expose().into_bytes(), None));
    assert!(set.unwrap().is_some());
    let last = now(Stretch::next(&store, &key(&["n"]), &key(&["place"]), 1)).unwrap();
    assert!(!last.is_ours);
    assert_eq!(last.keys, [key(&["n", "b"])]);
}
