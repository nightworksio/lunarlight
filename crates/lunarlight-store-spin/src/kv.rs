//! The port, over the rows of a store.

use std::fmt;
use std::future::ready;

use lunarlight_rand::Random;
use lunarlight_store::{
    Current, Cursor, Kv, MOST_KEY_BYTES, Page, PageSize, Pair, Stamped, StoreError, Versionstamp,
    key_held, names,
};

use crate::bucket::Bucket;
use crate::cell::{self, Stamp};

mod swept;

pub use swept::Swept;

/// How often a value is read again because it was replaced between the read of its
/// cell and the read of its row.
const READS: usize = 8;

/// The versionstamp in a cell, where its key has a value, and the hold on the cell.
type Cell<H> = (Option<Stamp>, H);

/// A [`Kv`] over the key-value store Spin gives a component. The
/// [crate's documentation](crate) says which of Spin's stores it is for.
pub struct SpinKv<B, R> {
    bucket: B,
    random: R,
}

impl<B: Bucket, R: Random> SpinKv<B, R> {
    /// The store with the rows of `bucket`, whose versionstamps `random` makes.
    #[must_use]
    pub fn new(bucket: B, random: R) -> Self {
        Self { bucket, random }
    }

    /// A versionstamp, which is never the cell of a key without a value.
    fn stamp(&self) -> Result<Stamp, StoreError> {
        let mut stamp = cell::EMPTY;
        self.random
            .fill(&mut stamp)
            .map_err(StoreError::unavailable)?;
        if stamp == cell::EMPTY {
            stamp = [1, 0, 0, 0, 0, 0, 0, 0];
        }
        Ok(stamp)
    }

    /// The versionstamp in the cell `name` and the hold on the cell, or `None`
    /// where there is no cell.
    fn held(&self, name: &str) -> Result<Option<Cell<B::Held>>, StoreError> {
        let (there, held) = self.bucket.hold(name)?;
        let Some(there) = there else {
            return Ok(None);
        };
        Ok(Some((cell::read(&there)?, held)))
    }

    /// The same, of a key that is to be made, so its cell is made where there is
    /// none.
    ///
    /// The host writes a row that was absent when it was held whatever is there by
    /// then, so no cell is written through such a hold. Its count makes the cell,
    /// or leaves the one another writer made, and the hold is taken after it.
    fn begun(&self, name: &str) -> Result<Cell<B::Held>, StoreError> {
        if let Some(held) = self.held(name)? {
            return Ok(held);
        }
        self.bucket.begin(name)?;
        self.held(name)?.ok_or_else(|| {
            StoreError::refused("the host keeps no row where it began a count, so no key is made")
        })
    }

    /// The value of the key whose cell is `name`.
    ///
    /// The cell and the row of the value are two reads, and a writer may replace the
    /// value and clear its row between them. The cell then names another row, and
    /// both are read again.
    fn value(&self, name: &str) -> Result<Option<Stamped>, StoreError> {
        let mut missed = None;
        for _ in 0..READS {
            let Some(there) = self.bucket.get(name)? else {
                return Ok(None);
            };
            let Some(stamp) = cell::read(&there)? else {
                return Ok(None);
            };
            if let Some(value) = self.bucket.get(&cell::value(name, stamp))? {
                return Ok(Some(Stamped {
                    value,
                    versionstamp: cell::versionstamp(stamp),
                }));
            }
            if missed == Some(stamp) {
                return Err(StoreError::refused(
                    "the row of a value is gone, which nothing of this store deletes",
                ));
            }
            missed = Some(stamp);
        }
        Err(StoreError::unavailable(
            "a value was replaced each time it was read",
        ))
    }

    /// The value is written to a row of its own first, under a name nothing else
    /// has, and the swap of the cell is what makes it the key's. A row that is left
    /// over, of the value that was replaced or of this one where the swap was lost,
    /// is deleted, and where that fails it stays as a row nothing reads.
    fn set(
        &self,
        key: &[String],
        value: &[u8],
        expected: Option<&Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        key_held(key, MOST_KEY_BYTES)?;
        let name = names::name(key)?;
        let held = match expected {
            None => Some(self.begun(&name)?),
            Some(_) => self.held(&name)?,
        };
        let Some((there, held)) = held else {
            return Ok(None);
        };
        if there.map(cell::versionstamp).as_ref() != expected {
            return Ok(None);
        }
        let stamp = self.stamp()?;
        let row = cell::value(&name, stamp);
        self.bucket.set(&row, value)?;
        if !self.bucket.swap(held, stamp.to_vec())? {
            let _ = self.bucket.delete(&row);
            return Ok(None);
        }
        if let Some(replaced) = there {
            let _ = self.bucket.delete(&cell::value(&name, replaced));
        }
        Ok(Some(cell::versionstamp(stamp)))
    }

    /// The cell stays, as that of a key without a value: the host has no delete
    /// that names what it deletes, and a cell is made once.
    fn delete(&self, key: &[String], expected: &Versionstamp) -> Result<bool, StoreError> {
        key_held(key, MOST_KEY_BYTES)?;
        let name = names::name(key)?;
        let Some((Some(there), held)) = self.held(&name)? else {
            return Ok(false);
        };
        if cell::versionstamp(there) != *expected {
            return Ok(false);
        }
        if !self.bucket.swap(held, cell::EMPTY.to_vec())? {
            return Ok(false);
        }
        let _ = self.bucket.delete(&cell::value(&name, there));
        Ok(true)
    }

    /// The cell of each key under `prefix`, by its name, and the key, in the
    /// order the host answers the names in. A row of a value is of no key.
    fn named(&self, prefix: &[String]) -> Result<Vec<(String, Vec<String>)>, StoreError> {
        let prefix = names::prefix(prefix);
        let mut cells = Vec::new();
        for name in self.bucket.names()? {
            if name == prefix || !name.starts_with(&prefix) {
                continue;
            }
            if let Some(key) = names::read(&name) {
                cells.push((name, key));
            }
        }
        Ok(cells)
    }

    fn under(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let mut pairs = Vec::new();
        for (name, key) in self.named(prefix)? {
            if let Some(Stamped { value, .. }) = self.value(&name)? {
                pairs.push(Pair { key, value });
            }
        }
        Ok(pairs)
    }

    /// A key has a value where its cell holds a versionstamp, so the cells
    /// alone are read, and no row of a value.
    fn keys_under(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let mut keys = Vec::new();
        for (name, key) in self.named(prefix)? {
            if self.stands(&name)? {
                keys.push(key);
            }
        }
        Ok(keys)
    }

    /// Whether the key whose cell is `name` has a value.
    fn stands(&self, name: &str) -> Result<bool, StoreError> {
        let there = self.bucket.get(name)?;
        let stamp = there.map(|there| cell::read(&there)).transpose()?;
        Ok(stamp.flatten().is_some())
    }

    /// The host answers every name at once and in no order it promises, so the
    /// names are put in order here, and their cells read from the cursor on until
    /// the page is full and one key past it is found.
    ///
    /// A deleted key keeps its cell for ever, so it is passed over and takes no
    /// place on the page. A caller that looks at a page at a time, as a queue does
    /// that lets go of what is done, would fall ever further behind the cells of
    /// the keys it deleted.
    fn page_under(
        &self,
        prefix: &[String],
        after: Option<&Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let after = after.map(|cursor| cursor.under(prefix)).transpose()?;
        let mut named = self.named(prefix)?;
        named.retain(|(_, key)| after.is_none_or(|after| key.as_slice() > after));
        named.sort_unstable_by(|(_, one), (_, other)| one.cmp(other));
        let mut keys = Vec::new();
        for (name, key) in named {
            if keys.len() > size.get() {
                break;
            }
            if self.stands(&name)? {
                keys.push(key);
            }
        }
        Page::taken(prefix, keys, size)
    }
}

/// As current as its rows.
impl<B: Current, R> Current for SpinKv<B, R> {}

/// The host answers each call before the component runs on, so every future here
/// is done the first time it is asked.
impl<B: Bucket, R: Random> Kv for SpinKv<B, R> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let name = key_held(key, MOST_KEY_BYTES).and_then(|()| names::name(key));
        ready(name.and_then(|name| self.value(&name))).await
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

    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        ready(self.keys_under(prefix)).await
    }

    /// In the order of the keys' parts, each compared byte by byte.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        ready(self.page_under(prefix, after.as_ref(), size)).await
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
