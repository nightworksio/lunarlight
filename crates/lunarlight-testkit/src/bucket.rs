//! The rows of a component host's key-value store, in memory.

use std::collections::BTreeMap;

use lunarlight_store::{Current, StoreError};
use lunarlight_store_spin::Bucket;

use crate::held::Held;

/// A [`Bucket`] in memory that does what Spin's built-in store does, for the
/// tests of what reads and writes through one: a row that was not there when
/// it was held is written whatever is there by then, and a count stops where
/// the row holds anything but eight bytes. A
/// [`SpinKv`](lunarlight_store_spin::SpinKv) over it passes
/// [`kv_conformance`](crate::conformance::kv_conformance) as one over the
/// host's store does.
#[derive(Debug, Default)]
pub struct FakeBucket(Held<Rows>);

/// What it holds, and the error the next call fails with, if any.
#[derive(Default)]
struct Rows {
    fails: Option<StoreError>,
    rows: BTreeMap<String, Vec<u8>>,
}

/// The eight bytes of the host's count of nothing.
const NOTHING: [u8; 8] = [0; 8];

impl FakeBucket {
    /// Fails the next call with `error`, with nothing read or written.
    pub fn fail_next(&self, error: StoreError) {
        self.0.lock().fails = Some(error);
    }

    /// The rows, unless this call is to fail.
    fn answer<T>(
        &self,
        answer: impl FnOnce(&mut BTreeMap<String, Vec<u8>>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut held = self.0.lock();
        match held.fails.take() {
            Some(error) => Err(error),
            None => answer(&mut held.rows),
        }
    }
}

impl Current for FakeBucket {}

impl Bucket for FakeBucket {
    /// The name of the row and what it held.
    type Held = (String, Option<Vec<u8>>);

    fn get(&self, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.answer(|rows| Ok(rows.get(name).cloned()))
    }

    fn set(&self, name: &str, value: &[u8]) -> Result<(), StoreError> {
        self.answer(|rows| {
            rows.insert(name.to_owned(), value.to_vec());
            Ok(())
        })
    }

    fn delete(&self, name: &str) -> Result<(), StoreError> {
        self.answer(|rows| {
            rows.remove(name);
            Ok(())
        })
    }

    fn hold(&self, name: &str) -> Result<(Option<Vec<u8>>, Self::Held), StoreError> {
        self.answer(|rows| {
            let there = rows.get(name).cloned();
            Ok((there.clone(), (name.to_owned(), there)))
        })
    }

    fn swap(&self, (name, held): Self::Held, value: Vec<u8>) -> Result<bool, StoreError> {
        self.answer(|rows| {
            let swapped = held.is_none() || rows.get(&name) == held.as_ref();
            if swapped {
                rows.insert(name, value);
            }
            Ok(swapped)
        })
    }

    fn begin(&self, name: &str) -> Result<(), StoreError> {
        self.answer(|rows| match rows.get(name) {
            Some(there) if there.len() != NOTHING.len() => Err(StoreError::refused(
                "the row holds what the host does not read as a count",
            )),
            Some(_) => Ok(()),
            None => {
                rows.insert(name.to_owned(), NOTHING.to_vec());
                Ok(())
            }
        })
    }

    fn names(&self) -> Result<Vec<String>, StoreError> {
        self.answer(|rows| Ok(rows.keys().cloned().collect()))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_rand::SystemRandom;
    use lunarlight_store_spin::SpinKv;

    use super::*;
    use crate::conformance::kv_conformance;
    use crate::testing::finished;

    #[test]
    fn a_store_over_it_passes_the_conformance_suite() {
        let kv = SpinKv::new(FakeBucket::default(), SystemRandom);
        finished(kv_conformance().run(&kv)).unwrap();
    }

    #[test]
    fn a_row_that_was_not_there_when_held_is_written_whatever_is_there_by_then() {
        let bucket = FakeBucket::default();
        let (there, held) = bucket.hold("a").unwrap();
        assert_eq!(there, None);
        bucket.set("a", b"other").unwrap();
        assert!(bucket.swap(held, b"mine".to_vec()).unwrap());
        assert_eq!(bucket.get("a").unwrap(), Some(b"mine".to_vec()));
    }

    #[test]
    fn a_row_that_was_there_is_held_to_what_was_read() {
        let bucket = FakeBucket::default();
        bucket.set("a", b"one").unwrap();
        let (there, held) = bucket.hold("a").unwrap();
        assert_eq!(there, Some(b"one".to_vec()));
        bucket.set("a", b"two").unwrap();
        assert!(!bucket.swap(held.clone(), b"mine".to_vec()).unwrap());
        assert_eq!(bucket.get("a").unwrap(), Some(b"two".to_vec()));
        bucket.set("a", b"one").unwrap();
        assert!(bucket.swap(held, b"mine".to_vec()).unwrap());
        assert_eq!(bucket.get("a").unwrap(), Some(b"mine".to_vec()));
    }

    #[test]
    fn a_count_is_begun_only_where_there_is_none_and_only_of_eight_bytes() {
        let bucket = FakeBucket::default();
        bucket.begin("count").unwrap();
        assert_eq!(bucket.get("count").unwrap(), Some(NOTHING.to_vec()));
        bucket.set("count", &[1; 8]).unwrap();
        bucket.begin("count").unwrap();
        assert_eq!(bucket.get("count").unwrap(), Some(vec![1; 8]));
        bucket.set("text", b"words").unwrap();
        let refused = bucket.begin("text").unwrap_err();
        assert_eq!(refused.kind(), "refused");
        assert_eq!(bucket.get("text").unwrap(), Some(b"words".to_vec()));
    }

    #[test]
    fn a_row_is_deleted_and_every_name_is_listed() {
        let bucket = FakeBucket::default();
        bucket.set("b", b"2").unwrap();
        bucket.set("a", b"1").unwrap();
        assert_eq!(bucket.names().unwrap(), ["a", "b"]);
        bucket.delete("a").unwrap();
        bucket.delete("missing").unwrap();
        assert_eq!(bucket.names().unwrap(), ["b"]);
        assert_eq!(bucket.get("a").unwrap(), None);
    }

    #[test]
    fn a_call_that_is_told_to_fail_does_nothing_and_the_next_is_answered() {
        let bucket = FakeBucket::default();
        let away = StoreError::unavailable("the test took it away");
        bucket.fail_next(away.clone());
        assert_eq!(bucket.set("a", b"1"), Err(away));
        assert_eq!(bucket.get("a").unwrap(), None);
        bucket.set("a", b"1").unwrap();
        assert_eq!(bucket.get("a").unwrap(), Some(b"1".to_vec()));
    }

    #[test]
    fn neither_a_name_nor_a_row_is_shown() {
        let bucket = FakeBucket::default();
        bucket.set("tok-4f9a", b"secret").unwrap();
        assert_eq!(format!("{bucket:?}"), "FakeBucket(..)");
    }
}
