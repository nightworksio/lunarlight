use std::collections::BTreeMap;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use lunarlight_rand::SystemRandom;
use lunarlight_store::Failed;
use lunarlight_testkit::FakeRandom;
use lunarlight_testkit::conformance::kv_conformance;

use super::*;

/// A store in memory.
#[derive(Default)]
struct Memory {
    rows: Mutex<BTreeMap<String, Vec<u8>>>,
    /// Whether a row that was absent when it was held is written whatever is there
    /// by then, as Spin's built-in store does.
    lenient: bool,
    /// The row of another writer, who comes between the next hold and the write
    /// after it.
    between: Mutex<Option<Vec<u8>>>,
    /// Whether it cannot be reached.
    away: Mutex<bool>,
    /// How many rows were read one by one.
    read: Mutex<usize>,
}

impl Memory {
    fn lenient() -> Self {
        Self {
            lenient: true,
            ..Self::default()
        }
    }

    fn put(&self, name: &str, row: &[u8]) {
        let mut rows = self.rows.lock().unwrap();
        rows.insert(name.to_owned(), row.to_vec());
    }

    fn row(&self, name: &str) -> Option<Vec<u8>> {
        self.rows.lock().unwrap().get(name).cloned()
    }

    fn reached(&self) -> Result<(), StoreError> {
        if *self.away.lock().unwrap() {
            return Err(StoreError::unavailable("the test took it away"));
        }
        Ok(())
    }
}

impl Bucket for &Memory {
    /// The name of the row and what it held.
    type Held = (String, Option<Vec<u8>>);

    fn get(&self, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.reached()?;
        *self.read.lock().unwrap() += 1;
        Ok(self.row(name))
    }

    fn hold(&self, name: &str) -> Result<(Option<Vec<u8>>, Self::Held), StoreError> {
        self.reached()?;
        let there = self.row(name);
        if let Some(theirs) = self.between.lock().unwrap().take() {
            self.put(name, &theirs);
        }
        Ok((there.clone(), (name.to_owned(), there)))
    }

    fn swap(&self, (name, held): Self::Held, value: Vec<u8>) -> Result<bool, StoreError> {
        self.reached()?;
        let unchanged = self.row(&name) == held;
        if unchanged || (self.lenient && held.is_none()) {
            self.put(&name, &value);
            return Ok(true);
        }
        Ok(false)
    }

    fn names(&self) -> Result<Vec<String>, StoreError> {
        self.reached()?;
        Ok(self.rows.lock().unwrap().keys().cloned().collect())
    }
}

fn over(memory: &Memory) -> SpinKv<&Memory, SystemRandom> {
    SpinKv::making_unprotected(memory, SystemRandom)
}

/// What `future` answers. Every future of this store is done at once.
fn done<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("it waits for something"),
    }
}

fn key() -> Vec<String> {
    vec!["a".to_owned()]
}

/// The row of another writer's value.
fn theirs() -> Vec<u8> {
    row::value(&[7; row::STAMP], b"theirs")
}

fn their_stamp() -> Versionstamp {
    row::versionstamp(&[7; row::STAMP])
}

#[test]
fn the_logic_passes_the_suite_over_either_host() {
    done(kv_conformance().run(&over(&Memory::default()))).unwrap();
    done(kv_conformance().run(&over(&Memory::lenient()))).unwrap();
}

#[test]
fn a_value_is_one_row_under_the_name_of_its_key_at_the_stamp_that_was_drawn() {
    let memory = Memory::default();
    let drawn: Vec<u8> = (1..=32).collect();
    let kv = SpinKv::making_unprotected(&memory, FakeRandom::of(drawn.clone()));
    let key = ["a/b".to_owned(), "c".to_owned()];

    let first = done(kv.set_if(&key, b"one".to_vec(), None)).unwrap();
    assert_eq!(first, Some(row::versionstamp(&drawn[..16])));
    assert_eq!(first.as_ref().unwrap().0.len(), 32);
    let row = memory.row("a_2fb~c~").unwrap();
    assert_eq!(row, row::value(&drawn[..16], b"one"));

    let second = done(kv.set_if(&key, b"two".to_vec(), first)).unwrap();
    assert_eq!(second, Some(row::versionstamp(&drawn[16..])));
    let row = memory.row("a_2fb~c~").unwrap();
    assert_eq!(row, row::value(&drawn[16..], b"two"));
    assert_eq!(memory.rows.lock().unwrap().len(), 1);
}

#[test]
fn a_writer_who_comes_between_the_read_and_the_write_wins() {
    for memory in [Memory::default(), Memory::lenient()] {
        let kv = over(&memory);
        let made = done(kv.set_if(&key(), b"mine".to_vec(), None)).unwrap();
        let other = || *memory.between.lock().unwrap() = Some(theirs());

        other();
        assert_eq!(
            done(kv.set_if(&key(), b"2".to_vec(), made.clone())),
            Ok(None)
        );
        let there = done(kv.get(&key())).unwrap().unwrap();
        assert_eq!(
            (there.value, there.versionstamp),
            (b"theirs".to_vec(), their_stamp())
        );

        memory.put("a~", &row::value(&[1; row::STAMP], b"mine"));
        let mine = row::versionstamp(&[1; row::STAMP]);
        other();
        assert_eq!(done(kv.delete_if(&key(), mine)), Ok(false));
        assert_eq!(memory.row("a~"), Some(theirs()));
    }
}

#[test]
fn a_key_that_was_deleted_is_made_by_one_writer_on_either_host() {
    for memory in [Memory::default(), Memory::lenient()] {
        let kv = over(&memory);
        let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
        assert_eq!(done(kv.delete_if(&key(), made.unwrap())), Ok(true));

        *memory.between.lock().unwrap() = Some(theirs());
        assert_eq!(done(kv.set_if(&key(), b"mine".to_vec(), None)), Ok(None));
        assert_eq!(memory.row("a~"), Some(theirs()));
    }
}

#[test]
fn a_key_that_never_was_is_made_by_one_writer_where_the_host_looks_again() {
    let memory = Memory::default();
    *memory.between.lock().unwrap() = Some(theirs());
    assert_eq!(
        done(over(&memory).set_if(&key(), b"mine".to_vec(), None)),
        Ok(None)
    );
    assert_eq!(memory.row("a~"), Some(theirs()));
}

/// What the name of [`SpinKv::making_unprotected`] warns of: the other writer was
/// told it made the key, this one is told so too, and the other's value is gone.
#[test]
fn a_key_that_never_was_is_made_by_both_writers_where_the_host_does_not() {
    let memory = Memory::lenient();
    *memory.between.lock().unwrap() = Some(theirs());
    let made = done(over(&memory).set_if(&key(), b"mine".to_vec(), None)).unwrap();
    assert!(made.is_some());
    let there = done(over(&memory).get(&key())).unwrap().unwrap();
    assert_eq!(there.value, b"mine");
}

#[test]
fn a_deleted_key_keeps_a_row_that_no_other_row_of_it_equals() {
    let memory = Memory::default();
    let kv = over(&memory);
    let mut marks = Vec::new();
    for _ in 0..2 {
        let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
        assert_eq!(done(kv.delete_if(&key(), made.unwrap())), Ok(true));
        let mark = memory.row("a~").unwrap();
        assert_eq!(mark.len(), 1 + row::STAMP);
        assert_eq!(mark[0], b'd');
        marks.push(mark);
    }
    assert_ne!(marks[0], marks[1]);
    assert_eq!(done(kv.get(&key())), Ok(None));
    assert_eq!(done(kv.list(&[])), Ok(Vec::new()));
}

#[test]
fn a_versionstamp_writes_nothing_where_the_key_has_no_value() {
    let memory = Memory::default();
    let kv = over(&memory);
    let deleted = row::deleted(&[7; row::STAMP]);
    for row in [None, Some(&deleted)] {
        if let Some(row) = row {
            memory.put("a~", row);
        }
        let expected = Some(their_stamp());
        assert_eq!(done(kv.set_if(&key(), b"1".to_vec(), expected)), Ok(None));
        assert_eq!(done(kv.delete_if(&key(), their_stamp())), Ok(false));
        assert_eq!(memory.row("a~").as_ref(), row);
    }
}

#[test]
fn a_row_of_another_is_refused_or_left_out() {
    let memory = Memory::default();
    let kv = over(&memory);
    memory.put("not ours", b"");
    assert_eq!(done(kv.list(&[])), Ok(Vec::new()));
    assert_eq!(*memory.read.lock().unwrap(), 0);

    memory.put("a~", b"theirs");
    let refused = [
        done(kv.get(&key())).unwrap_err(),
        done(kv.set_if(&key(), Vec::new(), None)).unwrap_err(),
        done(kv.delete_if(&key(), their_stamp())).unwrap_err(),
        done(kv.list(&[])).unwrap_err(),
    ];
    for refused in refused {
        assert_eq!(refused.failed(), Failed::Refused);
    }
    assert_eq!(memory.row("a~").unwrap(), b"theirs");
}

#[test]
fn a_key_has_at_least_one_part() {
    let memory = Memory::default();
    let kv = over(&memory);
    let refused = [
        done(kv.get(&[])).unwrap_err(),
        done(kv.set_if(&[], Vec::new(), None)).unwrap_err(),
        done(kv.delete_if(&[], their_stamp())).unwrap_err(),
    ];
    for refused in refused {
        assert_eq!(refused.failed(), Failed::Refused);
    }
    assert!(memory.rows.lock().unwrap().is_empty());
}

#[test]
fn only_the_rows_under_a_prefix_are_read() {
    let memory = Memory::default();
    let kv = over(&memory);
    for name in ["a~", "a~b~", "a~c~d~", "ab~c~", "b~"] {
        memory.put(name, &theirs());
    }
    let mut under = done(kv.list(&key())).unwrap();
    under.sort_by(|one, other| one.key.cmp(&other.key));
    let keys: Vec<Vec<String>> = under.into_iter().map(|pair| pair.key).collect();
    assert_eq!(keys, [vec!["a", "b"], vec!["a", "c", "d"]]);
    assert_eq!(*memory.read.lock().unwrap(), 2);
    assert_eq!(done(kv.list(&[])).unwrap().len(), 5);
}

#[test]
fn nothing_is_written_without_a_versionstamp() {
    let memory = Memory::default();
    let kv = SpinKv::making_unprotected(&memory, FakeRandom::of([0; row::STAMP]));
    let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
    let row = memory.row("a~");

    let none = done(kv.set_if(&key(), b"2".to_vec(), made.clone())).unwrap_err();
    assert_eq!(none.failed(), Failed::Unavailable);
    let none = done(kv.delete_if(&key(), made.unwrap())).unwrap_err();
    assert_eq!(none.failed(), Failed::Unavailable);
    assert_eq!(memory.row("a~"), row);
}

#[test]
fn a_store_that_is_away_is_said_to_be() {
    let memory = Memory::default();
    let kv = over(&memory);
    let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
    *memory.away.lock().unwrap() = true;
    let away = [
        done(kv.get(&key())).unwrap_err(),
        done(kv.set_if(&key(), Vec::new(), made.clone())).unwrap_err(),
        done(kv.delete_if(&key(), made.unwrap())).unwrap_err(),
        done(kv.list(&[])).unwrap_err(),
    ];
    for away in away {
        assert_eq!(away.failed(), Failed::Unavailable);
        assert!(away.reason().contains("the test took it away"), "{away}");
    }
}

#[test]
fn neither_the_store_nor_the_source_is_shown() {
    let memory = Memory::default();
    assert_eq!(format!("{:?}", over(&memory)), "SpinKv { .. }");
}
