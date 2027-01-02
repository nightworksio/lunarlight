use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::thread;

use lunarlight_rand::SystemRandom;
use lunarlight_store::FailedKind;
use lunarlight_testkit::FakeRandom;
use lunarlight_testkit::conformance::{
    kv_conformance, lease_conformance, limit_conformance, reads_a_longer_key, reads_a_page_alone,
};

use super::*;

/// What another writer does to a store.
type Other = Box<dyn Fn(&Memory) + Send>;

/// A store in memory that does what Spin's built-in store does: a row that was
/// absent when it was held is written whatever is there by then, and a count fails
/// where the row holds anything but eight bytes, which the crate never asks for.
struct Memory {
    rows: Mutex<BTreeMap<String, Vec<u8>>>,
    /// What a count of nothing leaves in a row that was not there, where it leaves
    /// one.
    begins: Option<Vec<u8>>,
    /// The calls that were made, each as what it was and the name it was made of.
    calls: Mutex<Vec<(&'static str, String)>>,
    /// Another writer, and how many calls it lets pass before it writes.
    other: Mutex<Option<(usize, Other)>>,
    /// Whether the other writer comes again, each time after as many calls.
    again: Option<usize>,
    /// Whether it cannot be reached.
    away: Mutex<bool>,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            rows: Mutex::default(),
            begins: Some(vec![0; 8]),
            calls: Mutex::default(),
            other: Mutex::default(),
            again: None,
            away: Mutex::default(),
        }
    }
}

impl Memory {
    fn put(&self, name: &str, row: &[u8]) {
        let mut rows = self.rows.lock().unwrap();
        rows.insert(name.to_owned(), row.to_vec());
    }

    fn row(&self, name: &str) -> Option<Vec<u8>> {
        self.rows.lock().unwrap().get(name).cloned()
    }

    fn rows(&self) -> BTreeMap<String, Vec<u8>> {
        self.rows.lock().unwrap().clone()
    }

    /// Lets `other` write after `calls` more calls.
    fn after(&self, calls: usize, other: impl Fn(&Memory) + Send + 'static) {
        *self.other.lock().unwrap() = Some((calls, Box::new(other)));
    }

    fn called(&self, what: &'static str) -> usize {
        let calls = self.calls.lock().unwrap();
        calls.iter().filter(|(called, _)| *called == what).count()
    }

    /// Counts the call, and fails it where the store is away.
    fn call(&self, what: &'static str, name: &str) -> Result<(), StoreError> {
        self.calls.lock().unwrap().push((what, name.to_owned()));
        if *self.away.lock().unwrap() {
            return Err(StoreError::unavailable("the test took it away"));
        }
        Ok(())
    }

    /// Lets the other writer write, where this is the call it waited for. What it
    /// calls itself is not counted towards its next turn.
    fn passed(&self) {
        let mut waiting = self.other.lock().unwrap();
        let other = match waiting.take() {
            Some((0, other)) => other,
            Some((calls, other)) => {
                *waiting = Some((calls.saturating_sub(1), other));
                return;
            }
            None => return,
        };
        drop(waiting);
        other(self);
        if let Some(calls) = self.again {
            *self.other.lock().unwrap() = Some((calls, other));
        }
    }
}

impl Bucket for &Memory {
    /// The name of the row and what it held.
    type Held = (String, Option<Vec<u8>>);

    fn get(&self, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.call("get", name)?;
        let there = self.row(name);
        self.passed();
        Ok(there)
    }

    fn set(&self, name: &str, value: &[u8]) -> Result<(), StoreError> {
        self.call("set", name)?;
        self.put(name, value);
        self.passed();
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), StoreError> {
        self.call("delete", name)?;
        self.rows.lock().unwrap().remove(name);
        self.passed();
        Ok(())
    }

    fn hold(&self, name: &str) -> Result<(Option<Vec<u8>>, Self::Held), StoreError> {
        self.call("hold", name)?;
        let there = self.row(name);
        self.passed();
        Ok((there.clone(), (name.to_owned(), there)))
    }

    fn swap(&self, (name, held): Self::Held, value: Vec<u8>) -> Result<bool, StoreError> {
        self.call("swap", &name)?;
        let swapped = {
            let mut rows = self.rows.lock().unwrap();
            let swapped = held.is_none() || rows.get(&name) == held.as_ref();
            if swapped {
                rows.insert(name, value);
            }
            swapped
        };
        self.passed();
        Ok(swapped)
    }

    fn begin(&self, name: &str) -> Result<(), StoreError> {
        self.call("begin", name)?;
        {
            let mut rows = self.rows.lock().unwrap();
            match (rows.get(name), &self.begins) {
                (Some(there), _) => assert_eq!(there.len(), 8, "the host counts at {name}"),
                (None, Some(begins)) => drop(rows.insert(name.to_owned(), begins.clone())),
                (None, None) => {}
            }
        }
        self.passed();
        Ok(())
    }

    fn names(&self) -> Result<Vec<String>, StoreError> {
        self.call("names", "")?;
        Ok(self.rows.lock().unwrap().keys().cloned().collect())
    }
}

fn over(memory: &Memory) -> SpinKv<&Memory, SystemRandom> {
    SpinKv::new(memory, SystemRandom)
}

/// What `future` answers. Every future of this store is done at once.
fn done<T>(future: impl Future<Output = T>) -> T {
    lunarlight_testkit::answered(future).unwrap()
}

fn key() -> Vec<String> {
    vec!["a".to_owned()]
}

/// The versionstamp `key()` is at.
fn at(memory: &Memory) -> Option<Versionstamp> {
    let there = done(over(memory).get(&key())).unwrap();
    there.map(|there| there.versionstamp)
}

/// Whether the store holds the value `key()` is at, its cell, and no other row.
fn tidy(memory: &Memory) -> bool {
    let rows = memory.rows();
    let cell = rows.get("a~").unwrap();
    let value = cell::read(cell).unwrap();
    let value = value.map(|stamp| cell::value("a~", stamp));
    rows.len() == usize::from(value.is_some()).saturating_add(1)
        && value.is_none_or(|value| rows.contains_key(&value))
}

#[test]
fn the_logic_passes_the_suite() {
    done(kv_conformance().run(&over(&Memory::default()))).unwrap();
}

#[test]
fn a_key_longer_than_every_store_keeps_is_not_written_and_is_read_and_deleted_as_any() {
    let memory = Memory::default();
    let kv = over(&memory);
    let longer = vec!["k".repeat(lunarlight_store::MOST_KEY_BYTES)];
    let expected = lunarlight_store::key_held(&longer, lunarlight_store::MOST_KEY_BYTES).err();
    let stamp = Versionstamp("0".repeat(16));
    assert_eq!(done(kv.get(&longer)), Ok(None));
    assert_eq!(
        done(kv.set_if(&longer, b"v".to_vec(), None)).err(),
        expected
    );
    assert_eq!(done(kv.delete_if(&longer, stamp)), Ok(false));
    assert!(memory.rows().is_empty());
}

/// Its rows are laid as a store with no bound laid them.
#[test]
fn a_record_under_a_longer_key_is_read_and_deleted() {
    let memory = Memory::default();
    let longer = vec!["n".to_owned(), ".".repeat(lunarlight_store::MOST_KEY_BYTES)];
    let name = names::name(&longer).unwrap();
    {
        let mut rows = memory.rows.lock().unwrap();
        rows.insert(cell::value(&name, [1; 8]), b"left".to_vec());
        rows.insert(name, vec![1; 8]);
    }
    done(reads_a_longer_key(&over(&memory), &longer, b"left")).unwrap();
}

#[test]
fn a_lease_over_the_logic_passes_its_suite() {
    done(lease_conformance().run(&over(&Memory::default()))).unwrap();
}

#[test]
fn limits_over_the_logic_pass_their_suite() {
    done(limit_conformance().run(&over(&Memory::default()))).unwrap();
}

#[test]
fn a_key_is_a_cell_of_eight_bytes_that_names_the_row_of_its_value() {
    let memory = Memory::default();
    let drawn: Vec<u8> = (1..=16).collect();
    let kv = SpinKv::new(&memory, FakeRandom::of(drawn));
    let key = ["a/b".to_owned(), "c".to_owned()];
    let rows = |rows: &[(&str, &[u8])]| -> BTreeMap<String, Vec<u8>> {
        let rows = rows.iter();
        rows.map(|(name, row)| ((*name).to_owned(), row.to_vec()))
            .collect()
    };

    let first = done(kv.set_if(&key, b"one".to_vec(), None)).unwrap();
    assert_eq!(first, Some(Versionstamp("0102030405060708".to_owned())));
    let made = [
        ("a_2fb~c~", &[1, 2, 3, 4, 5, 6, 7, 8][..]),
        ("a_2fb~c~=0102030405060708", b"one"),
    ];
    assert_eq!(memory.rows(), rows(&made));

    let second = done(kv.set_if(&key, b"".to_vec(), first)).unwrap();
    assert_eq!(second, Some(Versionstamp("090a0b0c0d0e0f10".to_owned())));
    let replaced = [
        ("a_2fb~c~", &[9, 10, 11, 12, 13, 14, 15, 16][..]),
        ("a_2fb~c~=090a0b0c0d0e0f10", b""),
    ];
    assert_eq!(memory.rows(), rows(&replaced));

    assert_eq!(done(kv.delete_if(&key, second.unwrap())), Ok(true));
    assert_eq!(memory.rows(), rows(&[("a_2fb~c~", &[0; 8])]));
    assert_eq!(done(kv.get(&key)), Ok(None));
    assert_eq!(done(kv.list(&[])), Ok(Vec::new()));
}

#[test]
fn a_versionstamp_is_never_the_cell_of_a_key_without_a_value() {
    let memory = Memory::default();
    let kv = SpinKv::new(&memory, FakeRandom::of([0; 8]));
    let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
    assert_eq!(made, Some(Versionstamp("0100000000000000".to_owned())));
    assert_eq!(at(&memory), made);
}

#[test]
fn the_cell_of_a_key_is_made_by_the_host_s_count_and_only_where_there_is_none() {
    let memory = Memory::default();
    let kv = over(&memory);
    let made = done(kv.set_if(&key(), b"1".to_vec(), None))
        .unwrap()
        .unwrap();
    assert_eq!(memory.called("begin"), 1);
    assert_eq!(memory.calls.lock().unwrap()[1], ("begin", "a~".to_owned()));

    assert_eq!(done(kv.set_if(&key(), b"2".to_vec(), None)), Ok(None));
    assert_eq!(done(kv.delete_if(&key(), made)), Ok(true));
    assert!(
        done(kv.set_if(&key(), b"3".to_vec(), None))
            .unwrap()
            .is_some()
    );
    assert_eq!(memory.called("begin"), 1);
}

/// What the other writer of a test with two was answered.
type Theirs = Arc<Mutex<Option<bool>>>;

/// Another writer makes the key after each of the calls this one makes in turn:
/// the hold on no row, the count, the hold on the cell, the row of the value and
/// the swap. Spin's built-in store would write this one's cell over the other's if
/// it were written through the hold on no row.
#[test]
fn of_two_writers_that_make_a_key_that_never_was_one_wins_wherever_the_other_comes() {
    for calls in 0..5 {
        let memory = Memory::default();
        let theirs = Theirs::default();
        let answered = Arc::clone(&theirs);
        memory.after(calls, move |memory| {
            let made = done(over(memory).set_if(&key(), b"theirs".to_vec(), None));
            *answered.lock().unwrap() = Some(made.unwrap().is_some());
        });
        let mine = done(over(&memory).set_if(&key(), b"mine".to_vec(), None)).unwrap();
        let theirs = theirs.lock().unwrap().unwrap();
        assert_eq!(mine.is_some(), calls == 4, "after {calls} calls");
        assert_eq!(theirs, calls < 4, "after {calls} calls");
        let there = done(over(&memory).get(&key())).unwrap().unwrap();
        let won = if theirs { &b"theirs"[..] } else { b"mine" };
        assert_eq!(there.value, won);
        assert!(tidy(&memory), "after {calls} calls: {:?}", memory.rows());
    }
}

/// The swap is the second call of a delete and the third of a write, after the hold
/// and the row of the value. Who comes before it wins, and who comes after it
/// loses.
#[test]
fn of_two_writers_at_one_versionstamp_the_one_whose_swap_is_first_wins() {
    for (mine, swap) in [("replace", 2), ("delete", 1)] {
        for (calls, theirs) in
            (0..=swap + 1).flat_map(|calls| [(calls, "replace"), (calls, "delete")])
        {
            let memory = Memory::default();
            let kv = over(&memory);
            let made = done(kv.set_if(&key(), b"first".to_vec(), None));
            let made = made.unwrap().unwrap();
            let answered = Theirs::default();
            let (expected, answer) = (made.clone(), Arc::clone(&answered));
            memory.after(calls, move |memory| {
                let kv = over(memory);
                let won = if theirs == "replace" {
                    let expected = Some(expected.clone());
                    let replaced = done(kv.set_if(&key(), b"theirs".to_vec(), expected));
                    replaced.unwrap().is_some()
                } else {
                    done(kv.delete_if(&key(), expected.clone())).unwrap()
                };
                *answer.lock().unwrap() = Some(won);
            });
            let won = if mine == "replace" {
                let replaced = done(kv.set_if(&key(), b"mine".to_vec(), Some(made)));
                replaced.unwrap().is_some()
            } else {
                done(kv.delete_if(&key(), made)).unwrap()
            };
            let said = format!("{mine} against {theirs} after {calls} calls");
            assert_eq!(won, calls >= swap, "{said}");
            assert_eq!(answered.lock().unwrap().unwrap(), calls < swap, "{said}");
            let there = done(kv.get(&key())).unwrap().map(|there| there.value);
            let winner = if won { mine } else { theirs };
            let value = if won { &b"mine"[..] } else { b"theirs" };
            let left = (winner == "replace").then(|| value.to_vec());
            assert_eq!(there, left, "{said}");
            assert!(tidy(&memory), "{said}: {:?}", memory.rows());
        }
    }
}

#[test]
fn of_writers_on_threads_that_make_one_key_one_wins() {
    for _ in 0..50 {
        let memory = Memory::default();
        let made: Vec<Option<Versionstamp>> = thread::scope(|scope| {
            let writers: Vec<_> = (0..8_u8)
                .map(|writer| {
                    let memory = &memory;
                    scope.spawn(move || {
                        done(over(memory).set_if(&key(), vec![writer], None)).unwrap()
                    })
                })
                .collect();
            let made = writers.into_iter().map(|writer| writer.join().unwrap());
            made.collect()
        });
        let won: Vec<_> = (0..8_u8)
            .zip(made)
            .filter(|(_, made)| made.is_some())
            .collect();
        assert_eq!(won.len(), 1);
        let there = done(over(&memory).get(&key())).unwrap().unwrap();
        assert_eq!(
            (there.value, Some(there.versionstamp)),
            (vec![won[0].0], won[0].1.clone())
        );
        assert!(tidy(&memory));
    }
}

#[test]
fn a_versionstamp_makes_no_cell_and_writes_nothing_where_the_key_has_no_value() {
    let memory = Memory::default();
    let kv = over(&memory);
    let stamp = stale();
    for rows in [0, 1] {
        let expected = Some(stamp.clone());
        assert_eq!(done(kv.set_if(&key(), b"1".to_vec(), expected)), Ok(None));
        assert_eq!(done(kv.delete_if(&key(), stamp.clone())), Ok(false));
        assert_eq!(memory.rows().len(), rows);
        memory.put("a~", &cell::EMPTY);
    }
    assert_eq!(
        memory.called("begin") + memory.called("set") + memory.called("swap"),
        0
    );
}

#[test]
fn a_value_that_is_replaced_while_it_is_read_is_read_again() {
    let memory = Memory::default();
    let kv = over(&memory);
    let made = done(kv.set_if(&key(), b"first".to_vec(), None)).unwrap();
    memory.after(0, move |memory| {
        let replaced = done(over(memory).set_if(&key(), b"second".to_vec(), made.clone()));
        assert!(replaced.unwrap().is_some());
    });
    let there = done(kv.get(&key())).unwrap().unwrap();
    assert_eq!(there.value, b"second");
    assert_eq!(Some(there.versionstamp), at(&memory));
}

#[test]
fn a_value_that_is_replaced_every_time_it_is_read_is_not_waited_for() {
    let memory = Memory {
        again: Some(1),
        ..Memory::default()
    };
    let kv = over(&memory);
    done(kv.set_if(&key(), b"first".to_vec(), None)).unwrap();
    memory.after(0, |memory| {
        let replaced = done(over(memory).set_if(&key(), b"next".to_vec(), at(memory)));
        assert!(replaced.unwrap().is_some());
    });
    let gave_up = done(kv.get(&key())).unwrap_err();
    assert_eq!(gave_up.failed(), FailedKind::Unavailable);
    assert!(gave_up.reason().contains("each time"), "{gave_up}");
    // Each read of the cell is one of this reader's, or the one the other writer
    // makes before each of its writes.
    let calls = memory.calls.lock().unwrap();
    let reads = calls
        .iter()
        .filter(|call| **call == ("get", "a~".to_owned()));
    assert_eq!(reads.count(), 2 * MOST_READS);
}

#[test]
fn a_key_whose_cell_is_gone_once_it_is_named_is_no_key() {
    let memory = Memory::default();
    let kv = over(&memory);
    for name in ["a", "b"] {
        done(kv.set_if(&[name.to_owned()], b"1".to_vec(), None)).unwrap();
    }
    // Once the first cell is read, another removes the second.
    memory.after(0, |memory| {
        memory.rows.lock().unwrap().remove("b~");
    });
    assert_eq!(done(kv.keys(&[])), Ok(vec![key()]));
    assert_eq!(memory.row("b~"), None);
}

#[test]
fn a_value_whose_row_is_gone_is_refused() {
    let memory = Memory::default();
    let kv = over(&memory);
    done(kv.set_if(&key(), b"first".to_vec(), None)).unwrap();
    let value = memory.rows().into_keys().find(|name| name.contains('='));
    memory.rows.lock().unwrap().remove(&value.unwrap());
    let before = memory.called("get");
    for gone in [
        done(kv.get(&key())).unwrap_err(),
        done(kv.list(&[])).unwrap_err(),
    ] {
        assert_eq!(gone.failed(), FailedKind::Refused);
        assert!(gone.reason().contains("is gone"), "{gone}");
    }
    assert_eq!(memory.called("get") - before, 8);
}

/// The host would fail a count at such a row, in words of its own.
#[test]
fn a_row_of_another_under_the_name_of_a_key_is_refused_before_the_host_counts() {
    let memory = Memory::default();
    let kv = over(&memory);
    memory.put("not ours", b"");
    memory.put("a~=not a key", b"");
    assert_eq!(done(kv.list(&[])), Ok(Vec::new()));
    assert_eq!(memory.called("get"), 0);

    memory.put("a~", b"theirs");
    let refused = [
        done(kv.get(&key())).unwrap_err(),
        done(kv.set_if(&key(), Vec::new(), None)).unwrap_err(),
        done(kv.set_if(&key(), Vec::new(), Some(stale()))).unwrap_err(),
        done(kv.delete_if(&key(), stale())).unwrap_err(),
        done(kv.list(&[])).unwrap_err(),
    ];
    for refused in refused {
        assert_eq!(refused.failed(), FailedKind::Refused);
    }
    assert_eq!(memory.row("a~").unwrap(), b"theirs");
    assert_eq!(
        memory.called("begin") + memory.called("set") + memory.called("swap"),
        0
    );
}

/// A versionstamp no key is at.
fn stale() -> Versionstamp {
    Versionstamp("0102030405060708".to_owned())
}

/// Spin's stores over other databases keep a count as something else than eight
/// bytes, or not as a row that is read back.
#[test]
fn a_host_that_counts_another_way_makes_no_key() {
    for begins in [None, Some(b"0".to_vec())] {
        let memory = Memory {
            begins,
            ..Memory::default()
        };
        let refused = done(over(&memory).set_if(&key(), b"1".to_vec(), None)).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(memory.called("set") + memory.called("swap"), 0);
        assert_eq!(
            done(over(&memory).list(&[]))
                .ok()
                .map(|listed| listed.len()),
            memory.begins.is_none().then_some(0)
        );
    }
}

#[test]
fn a_key_has_at_least_one_part() {
    let memory = Memory::default();
    let kv = over(&memory);
    let refused = [
        done(kv.get(&[])).unwrap_err(),
        done(kv.set_if(&[], Vec::new(), None)).unwrap_err(),
        done(kv.delete_if(&[], stale())).unwrap_err(),
    ];
    for refused in refused {
        assert_eq!(refused.failed(), FailedKind::Refused);
    }
    assert!(memory.calls.lock().unwrap().is_empty());
}

#[test]
fn only_the_keys_under_a_prefix_are_read() {
    let memory = Memory::default();
    let kv = over(&memory);
    for parts in [
        &["a"][..],
        &["a", "b"],
        &["a", "c", "d"],
        &["ab", "c"],
        &["b"],
    ] {
        let key: Vec<String> = parts.iter().map(|part| (*part).to_owned()).collect();
        done(kv.set_if(&key, parts.concat().into_bytes(), None)).unwrap();
    }
    let before = memory.called("get");
    let mut under = done(kv.list(&key())).unwrap();
    under.sort_by(|one, other| one.key.cmp(&other.key));
    let under: Vec<(Vec<String>, Vec<u8>)> = under
        .into_iter()
        .map(|pair| (pair.key, pair.value))
        .collect();
    let b = (vec!["a".to_owned(), "b".to_owned()], b"ab".to_vec());
    let d = (
        vec!["a".to_owned(), "c".to_owned(), "d".to_owned()],
        b"acd".to_vec(),
    );
    assert_eq!(under, [b, d]);
    assert_eq!(memory.called("get") - before, 4);
    assert_eq!(done(kv.list(&[])).unwrap().len(), 5);
}

#[test]
fn the_keys_are_read_from_their_cells_alone() {
    let memory = Memory::default();
    let kv = over(&memory);
    for parts in [&["a", "b"][..], &["a", "c"], &["b"]] {
        let key: Vec<String> = parts.iter().map(|part| (*part).to_owned()).collect();
        done(kv.set_if(&key, parts.concat().into_bytes(), None)).unwrap();
    }
    let gone = vec!["a".to_owned(), "c".to_owned()];
    let stamp = done(kv.get(&gone)).unwrap().unwrap().versionstamp;
    assert!(done(kv.delete_if(&gone, stamp)).unwrap());
    let before = memory.called("get");
    let keys = done(kv.keys(&key())).unwrap();
    assert_eq!(keys, [vec!["a".to_owned(), "b".to_owned()]]);
    let read: Vec<String> = memory
        .calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(called, _)| *called == "get")
        .skip(before)
        .map(|(_, name)| name.clone())
        .collect();
    assert_eq!(read, ["a~b~", "a~c~"], "a cell each, and no row of a value");
    *memory.away.lock().unwrap() = true;
    let away = done(kv.keys(&[])).unwrap_err();
    assert_eq!(away.failed(), FailedKind::Unavailable);
}

#[test]
fn nothing_is_written_without_a_versionstamp() {
    let memory = Memory::default();
    let kv = SpinKv::new(&memory, FakeRandom::of([7; 8]));
    let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
    let rows = memory.rows();

    let none = done(kv.set_if(&key(), b"2".to_vec(), made)).unwrap_err();
    assert_eq!(none.failed(), FailedKind::Unavailable);
    assert_eq!(memory.rows(), rows);
}

#[test]
fn a_store_that_is_away_is_said_to_be() {
    let memory = Memory::default();
    let kv = over(&memory);
    let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
    *memory.away.lock().unwrap() = true;
    let away = [
        done(kv.get(&key())).unwrap_err(),
        done(kv.set_if(&["b".to_owned()], Vec::new(), None)).unwrap_err(),
        done(kv.set_if(&key(), Vec::new(), made.clone())).unwrap_err(),
        done(kv.delete_if(&key(), made.unwrap())).unwrap_err(),
        done(kv.list(&[])).unwrap_err(),
    ];
    for away in away {
        assert_eq!(away.failed(), FailedKind::Unavailable);
        assert!(away.reason().contains("the test took it away"), "{away}");
    }
}

/// The write was made by the swap, so it is answered as made, and the row that
/// could not be deleted is one nothing reads.
#[test]
fn a_write_is_answered_though_the_row_it_leaves_over_is_not_deleted() {
    let memory = Memory::default();
    let kv = over(&memory);
    let made = done(kv.set_if(&key(), b"first".to_vec(), None)).unwrap();
    let leave = |memory: &Memory| *memory.away.lock().unwrap() = true;

    memory.after(2, leave);
    let replaced = done(kv.set_if(&key(), b"second".to_vec(), made)).unwrap();
    *memory.away.lock().unwrap() = false;
    assert_eq!(at(&memory), replaced);
    assert_eq!(memory.rows().len(), 3);

    memory.after(1, leave);
    assert_eq!(done(kv.delete_if(&key(), replaced.unwrap())), Ok(true));
    *memory.away.lock().unwrap() = false;
    assert_eq!(at(&memory), None);
    assert_eq!(memory.rows().len(), 3);
    assert_eq!(done(kv.list(&[])), Ok(Vec::new()));
}

#[test]
fn a_write_that_stops_before_the_swap_leaves_the_key_as_it_was() {
    let memory = Memory::default();
    let kv = over(&memory);
    let made = done(kv.set_if(&key(), b"first".to_vec(), None)).unwrap();
    memory.after(1, |memory| *memory.away.lock().unwrap() = true);
    let away = done(kv.set_if(&key(), b"second".to_vec(), made.clone())).unwrap_err();
    assert_eq!(away.failed(), FailedKind::Unavailable);
    *memory.away.lock().unwrap() = false;
    let there = done(kv.get(&key())).unwrap().unwrap();
    assert_eq!(
        (there.value, Some(there.versionstamp)),
        (b"first".to_vec(), made)
    );
    assert_eq!(memory.called("delete"), 0);
}

#[test]
fn neither_the_store_nor_the_source_is_shown() {
    let memory = Memory::default();
    assert_eq!(format!("{:?}", over(&memory)), "SpinKv { .. }");
}

/// The host answers its names at once, and of what they name a page reads the
/// cells of its own keys and one past them.
#[test]
fn a_page_reads_the_cells_of_its_own_keys_alone() {
    let memory = Memory::default();
    done(reads_a_page_alone(&over(&memory), || memory.called("get"))).unwrap();
}

/// A deleted key keeps its cell and takes no place on a page, so a page is full
/// while there are keys left, however many were deleted before them.
#[test]
fn a_page_passes_over_the_keys_that_were_deleted() {
    let memory = Memory::default();
    let kv = over(&memory);
    let prefix = ["n".to_owned()];
    let at = |name: &str| vec!["n".to_owned(), name.to_owned()];
    for name in ["a", "b", "c", "d", "e", "f"] {
        let made = done(kv.set_if(&at(name), b"1".to_vec(), None)).unwrap();
        if ["a", "b", "d", "f"].contains(&name) {
            assert_eq!(done(kv.delete_if(&at(name), made.unwrap())), Ok(true));
        }
    }
    let one = PageSize::new(1).unwrap();
    let first = done(kv.page(&prefix, None, one)).unwrap();
    assert_eq!(first.keys, [at("c")]);
    assert_eq!(first.next, Cursor::after(&prefix, &at("c")).ok());
    let last = done(kv.page(&prefix, first.next, one)).unwrap();
    assert_eq!((last.keys, last.next), (vec![at("e")], None));
}

/// The cell of a key at the versionstamp `last`, its other bytes nought.
fn cell_at(last: u8) -> Vec<u8> {
    vec![0, 0, 0, 0, 0, 0, 0, last]
}

/// The rows a sweep looks at: one row of a value each cell names, rows no
/// cell names, and rows that are no value's of this store.
fn swept_store() -> Memory {
    let memory = Memory::default();
    for (name, row) in [
        // Named by its cell, and kept.
        ("a~", cell_at(1)),
        ("a~=0000000000000001", b"value".to_vec()),
        // Named by no cell: another of a, one with no cell, one deleted.
        ("a~=00000000000000ab", b"replaced".to_vec()),
        ("b~=0000000000000002", b"no cell".to_vec()),
        ("e~", cell_at(0)),
        ("e~=0000000000000003", b"deleted".to_vec()),
        // No value's of this store, and left as they are.
        ("d~", b"abc".to_vec()),
        ("d~=0000000000000004", b"a cell another wrote".to_vec()),
        ("a~=000000000000001", b"fifteen digits".to_vec()),
        ("a~=000000000000000A", b"an upper-case digit".to_vec()),
        ("a~=00000000000000g1", b"no digit".to_vec()),
        ("x=0000000000000005", b"no key's name".to_vec()),
        ("readme", b"by hand".to_vec()),
    ] {
        memory.put(name, &row);
    }
    memory
}

const UNNAMED_ROWS: [&str; 3] = [
    "a~=00000000000000ab",
    "b~=0000000000000002",
    "e~=0000000000000003",
];

#[test]
fn a_row_no_cell_names_is_deleted_by_the_second_sweep_that_finds_it() {
    let memory = swept_store();
    let kv = over(&memory);
    let first = kv.sweep().unwrap();
    assert_eq!((first.deleted(), first.waiting()), (0, 3));
    let waiting = memory.row(swept::UNNAMED).unwrap();
    assert_eq!(waiting, UNNAMED_ROWS.join("\n").as_bytes());
    for name in UNNAMED_ROWS {
        assert!(memory.row(name).is_some(), "{name}");
    }
    let second = kv.sweep().unwrap();
    assert_eq!((second.deleted(), second.waiting()), (3, 0));
    for name in UNNAMED_ROWS.into_iter().chain([swept::UNNAMED]) {
        assert_eq!(memory.row(name), None, "{name}");
    }
    let left = memory.rows();
    assert_eq!(left.len(), 10, "{left:?}");
    let value = done(kv.get(&key())).unwrap().unwrap().value;
    assert_eq!(value, b"value");
}

#[test]
fn a_row_its_write_names_between_two_sweeps_is_kept() {
    let memory = Memory::default();
    let kv = over(&memory);
    memory.put("a~=0000000000000007", b"being written");
    assert_eq!(kv.sweep().unwrap().waiting(), 1);
    // The write swaps the cell to name it.
    memory.put("a~", &cell_at(7));
    let swept = kv.sweep().unwrap();
    assert_eq!((swept.deleted(), swept.waiting()), (0, 0));
    assert_eq!(
        done(kv.get(&key())).unwrap().unwrap().value,
        b"being written"
    );
}

#[test]
fn a_row_first_found_by_a_later_sweep_waits_for_the_one_after() {
    let memory = Memory::default();
    let kv = over(&memory);
    assert_eq!(kv.sweep().unwrap(), Swept::default());
    memory.put("b~=0000000000000002", b"left");
    // What the store kept between sweeps names nothing to delete where it
    // is no text.
    memory.put(swept::UNNAMED, &[0xff]);
    assert_eq!(kv.sweep().unwrap().deleted(), 0);
    assert_eq!(kv.sweep().unwrap().deleted(), 1);
    assert_eq!(memory.rows().len(), 0);
}

#[test]
fn a_sweep_of_a_store_out_of_reach_fails_and_the_next_finds_it_all_again() {
    let memory = swept_store();
    let kv = over(&memory);
    *memory.away.lock().unwrap() = true;
    let failed = kv.sweep().unwrap_err();
    assert_eq!(failed.failed(), FailedKind::Unavailable);
    *memory.away.lock().unwrap() = false;
    assert_eq!(kv.sweep().unwrap().waiting(), 3);
}
