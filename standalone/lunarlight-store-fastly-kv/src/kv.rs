//! The port, over the items of a store.

use std::fmt;
use std::future::ready;
use std::time::Duration;

use lunarlight_rand::Random;
use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};

use crate::items::{Item, Items, Write};
use crate::key;

/// The metadata of a key that was deleted. No versionstamp is this short.
const DELETED: &str = "deleted";

/// A [`Kv`] over a Fastly KV store. Read the [warning](crate) before choosing it.
pub struct FastlyKv<I, R> {
    items: I,
    random: R,
    remembered: Duration,
}

impl<I: Items, R: Random> FastlyKv<I, R> {
    /// The store with `items`, whose versionstamps `random` makes.
    ///
    /// **That one of several writers wins is Fastly's promise, and not proven.** The
    /// [crate's documentation](crate) says what that means, and what else is different
    /// about this store.
    #[must_use]
    pub fn overwrite_protection_unproven(items: I, random: R) -> Self {
        Self {
            items,
            random,
            remembered: Self::REMEMBERED,
        }
    }

    /// How long a deleted key stays in the store where nothing else is said: a day.
    ///
    /// The mark has to outlast every writer that read the key while it was there,
    /// because a write that names a generation may succeed where there is no item at
    /// all. A day outlasts any request, and a scheduled job that reads at the start
    /// of its run and writes at the end.
    pub const REMEMBERED: Duration = Duration::from_hours(24);

    /// The same store, keeping a deleted key for `remembered`, and at least a second,
    /// the least Fastly counts an item's time to live in.
    ///
    /// A shorter time takes less of the store for keys that come and go. It is safe
    /// only where no writer takes longer than it between reading a key and writing
    /// it: past it, a write that read the key before it was deleted makes it again.
    #[must_use]
    pub fn remembering(self, remembered: Duration) -> Self {
        Self {
            remembered: remembered.max(Duration::from_secs(1)),
            ..self
        }
    }

    /// The item `name`, deleted or not.
    ///
    /// One without a versionstamp was written by something else, which would change it
    /// and not its versionstamp.
    fn item(&self, name: &str) -> Result<Option<Item>, StoreError> {
        let item = self.items.read(name)?;
        if item.as_ref().is_some_and(|item| item.metadata.is_empty()) {
            return Err(StoreError::refused("an item there has no versionstamp"));
        }
        Ok(item)
    }

    /// The item `name`, where it is there and was not deleted.
    fn live(&self, name: &str) -> Result<Option<Item>, StoreError> {
        let item = self.item(name)?;
        Ok(item.filter(|item| item.metadata != DELETED))
    }

    /// The item `name`, where its versionstamp is `expected`.
    fn holding(&self, name: &str, expected: &Versionstamp) -> Result<Option<Item>, StoreError> {
        let item = self.live(name)?;
        Ok(item.filter(|item| item.metadata == expected.0))
    }

    fn value(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        Ok(self.live(&key::name(key)?)?.map(|item| Stamped {
            value: item.value,
            versionstamp: Versionstamp(item.metadata),
        }))
    }

    fn set(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<&Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let name = key::name(key)?;
        let replaces = if let Some(expected) = expected {
            let Some(item) = self.holding(&name, expected)? else {
                return Ok(None);
            };
            Some(item.generation)
        } else {
            match self.item(&name)? {
                Some(item) if item.metadata != DELETED => return Ok(None),
                item => item.map(|deleted| deleted.generation),
            }
        };
        let stamp = self.random.bytes(16).map_err(StoreError::unavailable)?;
        let stamp = key::hex(&stamp);
        let write = Write {
            value,
            metadata: stamp.clone(),
            kept: None,
            replaces,
        };
        let written = self.items.write(&name, write)?;
        Ok(written.then_some(Versionstamp(stamp)))
    }

    fn delete(&self, key: &[String], expected: &Versionstamp) -> Result<bool, StoreError> {
        let name = key::name(key)?;
        let Some(item) = self.holding(&name, expected)? else {
            return Ok(false);
        };
        let write = Write {
            value: Vec::new(),
            metadata: DELETED.to_owned(),
            kept: Some(self.remembered),
            replaces: Some(item.generation),
        };
        self.items.write(&name, write)
    }

    fn under(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let prefix = key::prefix(prefix);
        let mut pairs = Vec::new();
        for name in self.items.names(&prefix)? {
            let Some(key) = key::read(&name).filter(|_| name != prefix) else {
                continue;
            };
            if let Some(item) = self.live(&name)? {
                let value = item.value;
                pairs.push(Pair { key, value });
            }
        }
        Ok(pairs)
    }
}

/// Fastly's library waits for each answer itself, so every future here is done the
/// first time it is asked.
impl<I: Items, R: Random> Kv for FastlyKv<I, R> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        ready(self.value(key)).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        ready(self.set(key, value, expected.as_ref())).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        ready(self.delete(key, &expected)).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        ready(self.under(prefix)).await
    }
}

/// Neither half is shown: what is behind them is the application's.
impl<I, R> fmt::Debug for FastlyKv<I, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FastlyKv").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
