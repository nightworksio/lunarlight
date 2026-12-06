//! A key-value store in memory.

use std::collections::BTreeMap;

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};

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

    #[test]
    fn neither_a_key_nor_a_value_is_shown() {
        let kv = FakeKv::default();
        finished(kv.set_if(&["tok-4f9a".to_owned()], b"one".to_vec(), None)).unwrap();
        assert_eq!(format!("{kv:?}"), "FakeKv(..)");
    }
}
