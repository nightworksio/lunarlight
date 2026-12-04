//! A key-value store in memory.

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};

/// A [`Kv`] in memory, for the tests of what keeps its state in one. It passes
/// [`kv_conformance`](crate::conformance::kv_conformance) as a real one does.
#[derive(Debug, Default)]
pub struct FakeKv(Mutex<Held>);

/// What it holds, and how many writes it has taken: a versionstamp is the number
/// of the write, so none is given out twice.
#[derive(Debug, Default)]
struct Held {
    writes: u64,
    pairs: BTreeMap<Vec<String>, Stamped>,
}

impl Held {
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
        self.writes += 1;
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
    /// A test that panicked while it held the store has already failed, so
    /// another that shares it is told what the store holds and not of that.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Kv for FakeKv {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        ready(Ok(self.held().pairs.get(key).cloned()))
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        ready(Ok(self.held().set_if(key, value, expected.as_ref())))
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        ready(Ok(self.held().delete_if(key, &expected)))
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        ready(Ok(self.held().list(prefix)))
    }
}
