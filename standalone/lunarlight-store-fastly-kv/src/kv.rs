//! The port, over the items of a store.

use std::fmt;
use std::future::ready;
use std::time::Duration;

use lunarlight_encoding::encode_hex;
use lunarlight_rand::{Random, Undrawn};
use lunarlight_store::{
    Cursor, Kv, Page, PageSize, Pair, Stamped, StoreError, Versionstamp, key_held,
};

use crate::items::{Item, Items, Write};
use crate::key;
use crate::layout::{Layout, Stamps};

/// A [`Kv`] over a Fastly KV store. Read the [warning](crate) before choosing it.
pub struct FastlyKv<I, R> {
    items: I,
    random: R,
    /// Whether `random` draws, so that a layout whose versionstamps are
    /// drawn may be chosen.
    draws: bool,
    remembered: Duration,
    layout: Layout,
}

impl<I: Items> FastlyKv<I, Undrawn> {
    /// The store with `items`, whose versionstamps are the generations Fastly
    /// gives each write, as [`Stamps::Generation`] says, so that nothing is
    /// drawn and no generator is needed. Its names and its tombstone are this
    /// crate's own, unless [`laid_out`](Self::laid_out) says otherwise, and a
    /// layout whose versionstamps are drawn is refused there.
    ///
    /// **That one of several writers wins is Fastly's promise, and not proven.** The
    /// [crate's documentation](crate) says what that means, and what else is different
    /// about this store.
    #[must_use]
    pub fn generations_overwrite_protection_unproven(items: I) -> Self {
        Self {
            items,
            random: Undrawn,
            draws: false,
            remembered: Self::REMEMBERED,
            layout: Layout {
                stamps: Stamps::Generation,
                ..Layout::default()
            },
        }
    }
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
            draws: true,
            remembered: Self::REMEMBERED,
            layout: Layout::default(),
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

    /// The same store, its items laid out as `layout` says, for a store that
    /// another program writes as well.
    ///
    /// # Errors
    ///
    /// When the layout could not be read back: a tombstone that is no text, or
    /// one a drawn versionstamp may be, or parts joined by `%` or a
    /// hexadecimal digit. And when its versionstamps are drawn, where the store
    /// was made with nothing to draw them from.
    pub fn laid_out(self, layout: Layout) -> Result<Self, StoreError> {
        if layout.stamps == Stamps::Drawn && !self.draws {
            let why =
                "the layout: versionstamps are drawn, and this store has nothing to draw them from";
            return Err(self.named(StoreError::refused(why)));
        }
        let layout = layout.checked().map_err(|error| self.named(error))?;
        Ok(Self { layout, ..self })
    }

    /// `error`, saying which store it is of.
    fn named(&self, error: StoreError) -> StoreError {
        let reason = format!("the KV store {}: {}", self.items.name(), error.reason());
        error.with_reason(reason)
    }

    /// What `answer` says of the item at `key`, naming the store where it is
    /// refused, or `none` where Fastly has no item of a name so long.
    fn at<T>(
        &self,
        key: &[String],
        none: T,
        answer: impl FnOnce(&str) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let answered = key::name(self.layout.names, key)
            .and_then(|name| name.map_or(Ok(none), |name| answer(&name)));
        answered.map_err(|error| self.named(error))
    }

    /// The item `name`, deleted or not.
    ///
    /// Where versionstamps are drawn, one without a versionstamp was written by
    /// something else, which would change it and not its versionstamp.
    fn item(&self, name: &str) -> Result<Option<Item>, StoreError> {
        let item = self.items.read(name)?;
        let drawn = self.layout.stamps == Stamps::Drawn;
        if drawn && item.as_ref().is_some_and(|item| item.metadata.is_empty()) {
            return Err(StoreError::refused("an item there has no versionstamp"));
        }
        Ok(item)
    }

    /// The item `name`, where it is there and was not deleted.
    fn live(&self, name: &str) -> Result<Option<Item>, StoreError> {
        let item = self.item(name)?;
        Ok(item.filter(|item| !self.deleted(item)))
    }

    /// Whether `item` marks its key as deleted.
    fn deleted(&self, item: &Item) -> bool {
        item.metadata == self.layout.tombstone
    }

    /// The versionstamp of the value `item` holds.
    fn stamp(&self, item: &Item) -> Versionstamp {
        Versionstamp(match self.layout.stamps {
            Stamps::Drawn => item.metadata.clone(),
            Stamps::Generation => item.generation.to_string(),
        })
    }

    /// The item `name`, where its versionstamp is `expected`.
    fn holding(&self, name: &str, expected: &Versionstamp) -> Result<Option<Item>, StoreError> {
        let item = self.live(name)?;
        Ok(item.filter(|item| self.stamp(item) == *expected))
    }

    fn value(&self, name: &str) -> Result<Option<Stamped>, StoreError> {
        Ok(self.live(name)?.map(|item| Stamped {
            versionstamp: self.stamp(&item),
            value: item.value,
        }))
    }

    fn set(
        &self,
        name: &str,
        value: Vec<u8>,
        expected: Option<&Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let replaces = if let Some(expected) = expected {
            let Some(item) = self.holding(name, expected)? else {
                return Ok(None);
            };
            Some(item.generation)
        } else {
            match self.item(name)? {
                Some(item) if !self.deleted(&item) => return Ok(None),
                item => item.map(|deleted| deleted.generation),
            }
        };
        let metadata = match self.layout.stamps {
            Stamps::Drawn => encode_hex(&self.random.bytes(16).map_err(StoreError::unavailable)?),
            Stamps::Generation => String::new(),
        };
        // What is read back is compared with what was written.
        let written = (self.layout.stamps == Stamps::Generation).then(|| value.clone());
        let write = Write {
            value,
            metadata: metadata.clone(),
            kept: None,
            replaces,
        };
        if !self.items.write(name, write)? {
            return Ok(None);
        }
        Ok(Some(match written {
            None => Versionstamp(metadata),
            Some(written) => self.made(name, &written)?,
        }))
    }

    /// The versionstamp of `written`, just written as `name`, read back, because a
    /// write does not answer with the generation it made.
    ///
    /// Where the key was deleted since, or holds another value, its generation is
    /// not that of `written`: another writer came between, and its value is one the
    /// caller never read. The empty text, which no generation is, is held by no
    /// value, so the caller's next write is refused, and it reads the key again. A
    /// value the same as `written` is answered with its generation, as the caller's
    /// view of the key is then true.
    fn made(&self, name: &str, written: &[u8]) -> Result<Versionstamp, StoreError> {
        let item = self.live(name)?.filter(|item| item.value == written);
        Ok(item.map_or_else(|| Versionstamp(String::new()), |item| self.stamp(&item)))
    }

    fn delete(&self, name: &str, expected: &Versionstamp) -> Result<bool, StoreError> {
        let Some(item) = self.holding(name, expected)? else {
            return Ok(false);
        };
        let write = Write {
            value: Vec::new(),
            metadata: self.layout.tombstone.clone(),
            kept: Some(self.remembered),
            replaces: Some(item.generation),
        };
        self.items.write(name, write)
    }

    /// The name of each item under `prefix`, deleted or not, and its key, in the
    /// order Fastly answers the names in.
    fn beneath(&self, prefix: &[String]) -> Result<Vec<(String, Vec<String>)>, StoreError> {
        let names = self.layout.names;
        let mut found = Vec::new();
        let under = key::prefix(names, prefix);
        // Fastly has no item of a name so long, and so none that starts with it.
        if under.len() > key::MOST_NAME_BYTES {
            return Ok(found);
        }
        for name in self.items.names(&under)? {
            // The key that the prefix is, and an item of another, are not under it.
            let key = key::read(names, &name)
                .filter(|key| key.len() > prefix.len() && key.starts_with(prefix));
            if let Some(key) = key {
                found.push((name, key));
            }
        }
        Ok(found)
    }

    fn under(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let mut pairs = Vec::new();
        for (name, key) in self.beneath(prefix)? {
            if let Some(item) = self.live(&name)? {
                let value = item.value;
                pairs.push(Pair { key, value });
            }
        }
        Ok(pairs)
    }

    /// Fastly promises no order of its names, and its own cursor is a text that
    /// names no key, which a [`Cursor`] has no place for. So the page is cut from
    /// the names, and the items of its own keys alone are read. A deleted key is
    /// told by its item, and left out with its place on the page: a run of them
    /// makes pages of no key, and no long read.
    fn page_under(
        &self,
        prefix: &[String],
        after: Option<&Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let named = self.beneath(prefix)?.into_iter().map(|(_, key)| key);
        let page = Page::cut(prefix, named.collect(), after, size)?;
        let mut keys = Vec::new();
        for key in page.keys {
            if let Some(name) = key::name(self.layout.names, &key)?
                && self.live(&name)?.is_some()
            {
                keys.push(key);
            }
        }
        let next = page.next;
        Ok(Page { keys, next })
    }
}

/// Fastly's library waits for each answer itself, so every future here is done the
/// first time it is asked. Each error names the store it is of.
impl<I: Items, R: Random> Kv for FastlyKv<I, R> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        ready(self.at(key, None, |name| self.value(name))).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        // Told before anything is asked, and of the key, not of the store.
        let set = self
            .keeps(key)
            .and_then(|()| self.at(key, None, |name| self.set(name, value, expected.as_ref())));
        ready(set).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        ready(self.at(key, false, |name| self.delete(name, &expected))).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        ready(self.under(prefix).map_err(|error| self.named(error))).await
    }

    /// In the order of the keys' parts, each compared byte by byte.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let page = self.page_under(prefix, after.as_ref(), size);
        ready(page.map_err(|error| self.named(error))).await
    }

    /// Fastly does not say that its check of an item's generation and its
    /// write are one step, so nothing here says it either.
    fn one_wins(&self) -> bool {
        false
    }

    /// 341 bytes, which are kept whatever they are: an item's name is 1024 at
    /// most, and a byte of a key is written as three where it is no letter, digit
    /// or `-`. It is 256 where a layout joins the parts by a character four bytes
    /// long. A longer key is kept where its name fits, which
    /// [`keeps`](Kv::keeps) tells.
    fn most_key(&self) -> usize {
        key::most(self.layout.names)
    }

    /// Every key whose name is at most 1024 bytes, however long the key is.
    fn keeps(&self, key: &[String]) -> Result<(), StoreError> {
        match key::name(self.layout.names, key) {
            Ok(None) => key_held(key, self.most_key()).and_then(|()| {
                let why = "a key whose first part is empty is given no name Fastly has an item of";
                Err(StoreError::refused(why))
            }),
            // A key of no parts is refused where its item is asked for.
            Ok(Some(_)) | Err(_) => Ok(()),
        }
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
