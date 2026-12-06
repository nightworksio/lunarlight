//! The port, over the rows of a store.

use std::fmt;
use std::future::ready;

use lunarlight_rand::Random;
use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};

use crate::bucket::Bucket;
use crate::{key, row};

/// A [`Kv`] over a key-value store of a component's host. Read the
/// [warning](crate) before choosing it.
pub struct SpinKv<B, R> {
    bucket: B,
    random: R,
}

impl<B: Bucket, R: Random> SpinKv<B, R> {
    /// The store with the rows of `bucket`, whose versionstamps `random` makes.
    ///
    /// **Of several writers that make a key that never was, each may be told it
    /// won**, where the host writes such a row whatever is there by then, as Spin's
    /// built-in store does. The [crate's documentation](crate) says what is and is
    /// not protected, and what else is different about this store.
    #[must_use]
    pub fn making_unprotected(bucket: B, random: R) -> Self {
        Self { bucket, random }
    }

    /// A versionstamp no row has had.
    fn stamp(&self) -> Result<Vec<u8>, StoreError> {
        self.random
            .bytes(row::STAMP)
            .map_err(StoreError::unavailable)
    }

    /// What the row `name` holds, where the key has a value, and the hold on the
    /// row.
    fn held(&self, name: &str) -> Result<(Option<Stamped>, B::Held), StoreError> {
        let (there, held) = self.bucket.hold(name)?;
        Ok((read(there)?, held))
    }

    fn value(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        read(self.bucket.get(&key::name(key)?)?)
    }

    fn set(
        &self,
        key: &[String],
        value: &[u8],
        expected: Option<&Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let (there, held) = self.held(&key::name(key)?)?;
        if there.as_ref().map(|there| &there.versionstamp) != expected {
            return Ok(None);
        }
        let stamp = self.stamp()?;
        let written = self.bucket.swap(held, row::value(&stamp, value))?;
        Ok(written.then(|| row::versionstamp(&stamp)))
    }

    /// The row stays, as the mark of a deleted key: the host has no delete that
    /// names what it deletes, and one that names nothing would take the value
    /// another writer made there in between.
    fn delete(&self, key: &[String], expected: &Versionstamp) -> Result<bool, StoreError> {
        let (there, held) = self.held(&key::name(key)?)?;
        if there.map(|there| there.versionstamp).as_ref() != Some(expected) {
            return Ok(false);
        }
        self.bucket.swap(held, row::deleted(&self.stamp()?))
    }

    fn under(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let prefix = key::prefix(prefix);
        let mut pairs = Vec::new();
        for name in self.bucket.names()? {
            if name == prefix || !name.starts_with(&prefix) {
                continue;
            }
            let Some(key) = key::read(&name) else {
                continue;
            };
            if let Some(Stamped { value, .. }) = read(self.bucket.get(&name)?)? {
                pairs.push(Pair { key, value });
            }
        }
        Ok(pairs)
    }
}

/// The value and the versionstamp in what a row holds, where there is a row and
/// its key was not deleted.
fn read(there: Option<Vec<u8>>) -> Result<Option<Stamped>, StoreError> {
    there.map_or(Ok(None), |there| row::read(&there))
}

/// The host answers each call before the component runs on, so every future here
/// is done the first time it is asked.
impl<B: Bucket, R: Random> Kv for SpinKv<B, R> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        ready(self.value(key)).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        ready(self.set(key, &value, expected.as_ref())).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        ready(self.delete(key, &expected)).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        ready(self.under(prefix)).await
    }
}

/// Neither half is shown: what is behind them is the application's.
impl<B, R> fmt::Debug for SpinKv<B, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpinKv").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
