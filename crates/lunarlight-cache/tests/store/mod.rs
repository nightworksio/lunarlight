//! A key-value store in memory one of whose next calls goes wrong, each told
//! by its place: for the call in the middle of what a cache does.

use std::collections::BTreeMap;
use std::sync::Mutex;

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};
use lunarlight_testkit::FakeKv;

/// What goes wrong with a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// The store cannot be reached.
    Fails,
    /// A write or a removal loses to another writer.
    Loses,
    /// Another process has just kept "new" at the key, fresh and then stale
    /// until these milliseconds.
    Kept(i64, i64),
    /// Another process has just removed the key.
    Gone,
}

/// The store, and what goes wrong at how many calls from now.
#[derive(Default)]
pub struct Troubled {
    kv: FakeKv,
    due: Mutex<BTreeMap<usize, Trouble>>,
}

impl Troubled {
    /// Has the call `after` calls from now go wrong as `trouble` says, 0
    /// being the next.
    pub fn trouble(&self, after: usize, trouble: Trouble) {
        self.due.lock().unwrap().insert(after, trouble);
    }

    /// What goes wrong with this call, where anything does.
    fn next(&self) -> Result<Option<Trouble>, StoreError> {
        let mut due = self.due.lock().unwrap();
        let now = due.remove(&0);
        *due = due
            .iter()
            .map(|(after, trouble)| (after.saturating_sub(1), *trouble))
            .collect();
        match now {
            Some(Trouble::Fails) => Err(StoreError::unavailable("gone")),
            other => Ok(other),
        }
    }
}

impl Kv for Troubled {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let trouble = self.next()?;
        if matches!(trouble, Some(Trouble::Kept(..) | Trouble::Gone)) {
            let held = self.kv.get(key).await?.map(|held| held.versionstamp);
            if let Some(Trouble::Kept(fresh, again)) = trouble {
                let entry = format!("lunarlight-cache 1 {fresh} {again} {fresh}\nnew");
                self.kv.set_if(key, entry.into_bytes(), held).await?;
            } else if let Some(held) = held {
                self.kv.delete_if(key, held).await?;
            }
        }
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        if self.next()?.is_some() {
            return Ok(None);
        }
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        if self.next()?.is_some() {
            return Ok(false);
        }
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.next()?;
        self.kv.list(prefix).await
    }
}
