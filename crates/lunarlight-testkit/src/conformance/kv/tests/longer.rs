//! What a store does of a key longer than it writes: nothing is at one, a record
//! that is there is read, moved and deleted, and none is written.

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Together, Versionstamp, Write, key_held};

use super::super::super::{kv_conformance, reads_a_longer_key};
use super::super::key;
use crate::kv::FakeKv;
use crate::testing::finished;

/// The most bytes of a key [`Short`] says it writes whatever its parts are.
const MOST: usize = 200;

/// How [`Short`] does not do as it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    None,
    /// It writes some longer keys, and says of each whether it does.
    Names,
    /// It says it writes some longer keys, and writes none.
    SaysItNames,
    /// It writes some longer keys, and reads none of them back.
    Loses,
    /// It says it does not write the longest it does.
    SaysItDoesNot,
    /// It refuses to read a longer key.
    Reads,
    /// It reads a longer key as another value.
    ReadsAnother,
    /// It refuses to delete a longer key.
    Deletes,
    /// It answers that it deleted a longer key with nothing at it.
    DeletesNothing,
    /// It answers that it deleted a record under a longer key, and did not.
    KeepsIt,
    /// It lists no longer key.
    Lists,
    /// It lists a longer key with another value.
    ListsAnother,
    /// It lists the value of a longer key under another key.
    ListsElsewhere,
    /// It answers no longer key where the keys alone are asked for.
    Keys,
    /// It writes a longer key again where there is one.
    Replaces,
    /// It refuses a batch that deletes a longer key.
    Batches,
    /// It names the wrong write of a batch that deletes a longer key.
    Misnames,
    /// It writes a longer key again in a batch, and deletes none.
    Moves,
    /// It says of a batch that deletes a longer key that the key moved.
    MovesNothing,
}

/// A store in memory that writes a key of at most [`MOST`] bytes.
struct Short {
    kv: FakeKv,
    flaw: Flaw,
    /// Whether it makes batches.
    together: bool,
}

impl Short {
    fn new(flaw: Flaw) -> Self {
        Self {
            kv: FakeKv::default(),
            flaw,
            together: true,
        }
    }

    fn is(&self, flaw: Flaw) -> bool {
        self.flaw == flaw
    }
}

/// Whether `key` is longer than a [`Short`] says it writes.
fn long(key: &[String]) -> bool {
    key_held(key, MOST).is_err()
}

impl Kv for Short {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        if self.is(Flaw::Reads) {
            key_held(key, MOST)?;
        }
        let mut held = self.kv.get(key).await?;
        if self.is(Flaw::Loses) && long(key) {
            return Ok(None);
        }
        if let Some(held) = held.as_mut()
            && self.is(Flaw::ReadsAnother)
            && long(key)
        {
            held.value.push(0);
        }
        Ok(held)
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let replaces = self.is(Flaw::Replaces) && expected.is_some();
        if self.is(Flaw::SaysItNames) {
            key_held(key, MOST)?;
        }
        if !replaces && !self.is(Flaw::SaysItDoesNot) {
            self.keeps(key)?;
        }
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        if self.is(Flaw::Deletes) {
            key_held(key, MOST)?;
        }
        if self.is(Flaw::KeepsIt) && long(key) {
            return Ok(self.kv.get(key).await?.is_some());
        }
        let deleted = self.kv.delete_if(key, expected).await?;
        Ok(deleted || (self.is(Flaw::DeletesNothing) && long(key)))
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let mut pairs = self.kv.list(prefix).await?;
        pairs.retain(|pair| !(self.is(Flaw::Lists) && long(&pair.key)));
        for pair in pairs.iter_mut().filter(|pair| long(&pair.key)) {
            if self.is(Flaw::ListsAnother) {
                pair.value.push(0);
            }
            if self.is(Flaw::ListsElsewhere) {
                pair.key = key(&["elsewhere"]);
            }
        }
        Ok(pairs)
    }

    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let mut keys = self.kv.keys(prefix).await?;
        keys.retain(|key| !(self.is(Flaw::Keys) && long(key)));
        Ok(keys)
    }

    fn together(&self) -> usize {
        if self.together { usize::MAX } else { 0 }
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        Write::checked(&writes, self.together())?;
        for write in &writes {
            if matches!(write, Write::Set { .. }) || self.is(Flaw::Batches) {
                self.keeps(write.key())?;
            }
        }
        let longer = writes.iter().position(|write| long(write.key()));
        if let Some(place) = longer.filter(|_| self.is(Flaw::MovesNothing)) {
            return Together::moved(&writes, place).ok_or_else(|| StoreError::refused("no key"));
        }
        if self.is(Flaw::Moves) {
            let kept = writes.into_iter().filter(|write| !long(write.key()));
            return self.kv.write_together(kept.collect()).await;
        }
        match self.kv.write_together(writes).await? {
            Together::Moved { key, .. } if self.is(Flaw::Misnames) => {
                Ok(Together::Moved { place: 0, key })
            }
            answered => Ok(answered),
        }
    }

    fn most_key(&self) -> usize {
        MOST
    }

    fn keeps(&self, key: &[String]) -> Result<(), StoreError> {
        let names = [Flaw::Names, Flaw::SaysItNames, Flaw::Loses].contains(&self.flaw);
        if self.is(Flaw::SaysItDoesNot) {
            return key_held(key, MOST - 1);
        }
        if names && !long_even_named(key) {
            return Ok(());
        }
        key_held(key, MOST)
    }
}

/// Whether `key` is longer than a store that counts otherwise keeps.
fn long_even_named(key: &[String]) -> bool {
    key_held(key, MOST + 50).is_err()
}

/// What the suite says of a store with `flaw`.
fn suite(flaw: Flaw) -> Option<String> {
    let run = finished(kv_conformance().run(&Short::new(flaw)));
    run.err().map(|failures| failures.to_string())
}

/// What is said of `kv`, which holds a record under a longer key.
fn laid(kv: &Short) -> Option<String> {
    let longer = key(&["left", "k".repeat(2 * MOST).as_str()]);
    finished(kv.kv.set_if(&longer, b"left".to_vec(), None)).unwrap();
    let said = held(kv, &longer, b"left").err();
    if said.is_none() {
        assert_eq!(finished(kv.kv.get(&longer)), Ok(None));
    }
    said
}

fn held(kv: &Short, longer: &[String], value: &[u8]) -> Result<(), String> {
    finished(reads_a_longer_key(kv, longer, value)).map_err(|failure| failure.to_string())
}

#[test]
fn a_store_that_writes_no_longer_key_or_says_which_passes() {
    for flaw in [Flaw::None, Flaw::Names] {
        assert_eq!(suite(flaw), None, "{flaw:?}");
        for together in [true, false] {
            let kv = Short {
                together,
                ..Short::new(flaw)
            };
            for _ in 0..2 {
                assert_eq!(laid(&kv), None, "{flaw:?}");
            }
        }
    }
}

#[test]
fn a_store_whose_bound_is_of_more_than_writing_or_is_not_as_it_says_fails() {
    for (flaw, why) in [
        (Flaw::SaysItNames, "the key is longer than the 200 bytes"),
        (Flaw::Loses, "a key it says it writes was not read back"),
        (
            Flaw::SaysItDoesNot,
            "it says it does not write a key of the most bytes it keeps",
        ),
        (Flaw::Reads, "the key is longer than the 200 bytes"),
        (Flaw::Deletes, "the key is longer than the 200 bytes"),
        (
            Flaw::DeletesNothing,
            "a key longer than it keeps, with nothing at it, was deleted",
        ),
        (Flaw::Batches, "the key is longer than the 200 bytes"),
        (
            Flaw::Misnames,
            "a batch that deletes a longer key, with nothing at it, did not name it as moved",
        ),
    ] {
        let said = suite(flaw).unwrap_or_default();
        assert!(said.contains(why), "{flaw:?}: {said}");
    }
}

#[test]
fn a_store_that_does_not_read_move_and_delete_a_longer_key_fails() {
    const LISTED: &str = "a record under a longer key was not listed";
    for (flaw, together, why) in [
        (Flaw::Reads, true, "the key is longer than the 200 bytes"),
        (
            Flaw::Loses,
            true,
            "a record under a longer key was not read",
        ),
        (
            Flaw::ReadsAnother,
            true,
            "a record under a longer key was read as another",
        ),
        (Flaw::Lists, true, LISTED),
        (Flaw::ListsAnother, true, LISTED),
        (Flaw::ListsElsewhere, true, LISTED),
        (Flaw::Keys, true, LISTED),
        (
            Flaw::Replaces,
            true,
            "a longer key was written again, or refused in other words",
        ),
        (Flaw::Batches, true, "the key is longer than the 200 bytes"),
        (
            Flaw::Moves,
            true,
            "a record moved from a longer key is not at the shorter one alone",
        ),
        (
            Flaw::MovesNothing,
            true,
            "a record was not moved from a longer key",
        ),
        (Flaw::Deletes, false, "the key is longer than the 200 bytes"),
        (
            Flaw::KeepsIt,
            false,
            "a record under a longer key was not deleted",
        ),
    ] {
        let kv = Short {
            together,
            ..Short::new(flaw)
        };
        let said = laid(&kv).unwrap_or_default();
        assert!(said.contains(why), "{flaw:?}: {said}");
    }
}

#[test]
fn what_an_earlier_run_left_at_the_shorter_key_is_no_store_s_fault() {
    let kv = Short::new(Flaw::None);
    let shorter = key(&["moved"]);
    finished(kv.kv.set_if(&shorter, b"before".to_vec(), None)).unwrap();
    assert_eq!(laid(&kv), None);
    assert_eq!(finished(kv.kv.get(&shorter)), Ok(None));
}

#[test]
fn a_record_that_is_not_under_a_longer_key_holds_no_store_to_anything() {
    let kv = Short::new(Flaw::None);
    for short in [key(&["left"]), Vec::new()] {
        let why = "the record is under a key the store writes";
        assert_eq!(held(&kv, &short, b"left"), Err(why.to_owned()));
    }
    let none = key(&["left", "k".repeat(MOST).as_str()]);
    let why = "a record under a longer key was not read";
    assert_eq!(held(&kv, &none, b"left"), Err(why.to_owned()));
}
