//! A key-value store whose values are sealed before they reach it.
//!
//! Whoever can read a store can read what is in it: a backup, a dashboard, a
//! colleague with a query window. [`Sealed`] is a [`Kv`] over another `Kv`
//! that seals each value on its way in and opens it on its way out, through
//! the [`Sealer`] port of `lunarlight-crypto`, so the store holds nothing a
//! reader without the key can use or change unnoticed.
//!
//! A value is sealed for the purpose the store was made with, and bound to
//! the key it is kept under. The bound data is the key's parts in their
//! order, each as the eight bytes of its length in bytes, most significant
//! first, and then its UTF-8 bytes, so no two keys are bound alike. A sealed
//! value copied to another key therefore does not open there, and neither
//! does one written under another secret, for another purpose, or changed
//! since. What does not open is answered as a store that refused, with no
//! value: a reader is never handed bytes nobody vouches for.
//!
//! A store whose values were sealed in the earlier form of the port, which
//! has no salt, is read by a [`Sealed`] told so, by
//! [`opening_earlier`](Sealed::opening_earlier), and by no other: a value it
//! does not open is refused, never answered as one that is not there.
//!
//! Keys are not sealed. A store finds a value by its key and lists by
//! prefix, so the key is kept as it is given, and nothing that must stay
//! private belongs in one.

use std::fmt;

use lunarlight_crypto::{
    CryptoError, NONCE_LENGTH, SEALED_SALT_LENGTH, Sealer, Sealing, SharedKey, TAG_LENGTH,
};
use lunarlight_secret::Secret;

use crate::current::Current;
use crate::error::StoreError;
use crate::fleeting::Fleeting;
use crate::kv::{Kv, Pair, Stamped, Versionstamp};
use crate::page::{Cursor, Page, PageSize};
use crate::together::{Together, Write};

/// How many bytes a sealed value is longer than the value: its salt, its nonce
/// and its tag.
const AROUND: usize = SEALED_SALT_LENGTH + NONCE_LENGTH + TAG_LENGTH;

/// A [`Kv`] that keeps every value sealed in the store beneath it.
///
/// It is a `Kv` itself, so whatever is written over a `Kv` is written over
/// this one unchanged, and the versionstamps are the store's own.
pub struct Sealed<K, S> {
    kv: K,
    sealer: S,
    key: SharedKey,
    purpose: String,
    /// Whether what does not open is read in the earlier form too.
    earlier: bool,
}

impl<K, S> Sealed<K, S> {
    /// `kv`, with every value sealed by `sealer` under `key` for `purpose`.
    ///
    /// The purpose names what the store is for, as `sessions` or
    /// `acme/tokens`. One secret then seals several stores, and a value of
    /// one does not open in another.
    #[must_use]
    pub fn new(kv: K, sealer: S, key: SharedKey, purpose: impl Into<String>) -> Self {
        Self {
            kv,
            sealer,
            key,
            purpose: purpose.into(),
            earlier: false,
        }
    }

    /// The same, opening values sealed in the earlier form too, as
    /// [`Sealer::open_earlier`] reads it: for a store that holds values
    /// written in it.
    ///
    /// Each value is asked for in the form of [`Sealer::seal`] first, and in
    /// the earlier one where it did not open, under the same key, for the
    /// same purpose and bound to the same place. So whoever could write one
    /// that opens holds the key, and would write it in either form: a value
    /// copied to another place opens there in neither.
    ///
    /// Every write seals in the form of [`Sealer::seal`], and a value only
    /// read stays as it is. So a store is rid of the earlier form once each
    /// value it held was written again, and this is then left out. A build
    /// that reads the earlier form alone does not open what was written
    /// since.
    ///
    /// Without it such a value is refused as any that does not open, and
    /// stays in the store.
    #[must_use]
    pub fn opening_earlier(mut self) -> Self {
        self.earlier = true;
        self
    }
}

/// Shows the purpose and the name of the secret the key was read from, never
/// its bytes. Neither the store nor the sealer is asked to print itself.
impl<K, S> fmt::Debug for Sealed<K, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sealed")
            .field("key", &self.key)
            .field("purpose", &self.purpose)
            .finish_non_exhaustive()
    }
}

/// What a value kept under `key` is bound to: each part's length in bytes
/// as eight bytes, most significant first, and then the part. The lengths
/// keep `["ab", "c"]` and `["a", "bc"]` apart, which the parts on their own
/// would not.
fn bound(key: &[String]) -> Vec<u8> {
    let mut bound = Vec::new();
    for part in key {
        bound.extend_from_slice(&(part.len() as u64).to_be_bytes());
        bound.extend_from_slice(part.as_bytes());
    }
    bound
}

impl<K: Kv, S: Sealer> Sealed<K, S> {
    /// `value` sealed for the store, bound to `key`.
    async fn sealed(&self, key: &[String], value: Vec<u8>) -> Result<Vec<u8>, StoreError> {
        // Held as a secret so that the plain value is zeroed once it is
        // sealed, whatever the sealer answers.
        let plain = Secret::<Vec<u8>>::new(value);
        let bound = bound(key);
        let sealing = Sealing::new(&self.purpose, &bound);
        self.sealer
            .seal(&self.key, sealing, plain.expose())
            .await
            .map_err(StoreError::refused)
    }

    /// What `sealed`, the value the store holds under `key`, was sealed
    /// from.
    async fn opened(&self, key: &[String], sealed: &[u8]) -> Result<Vec<u8>, StoreError> {
        let bound = bound(key);
        let sealing = Sealing::new(&self.purpose, &bound);
        let plain = match self.sealer.open(&self.key, sealing, sealed).await {
            Err(CryptoError::Unsealed { .. }) if self.earlier => {
                self.sealer.open_earlier(&self.key, sealing, sealed).await
            }
            opened => opened,
        }
        .map_err(StoreError::refused)?;
        // The copy the sealer made is zeroed when it is dropped here; the
        // one handed on is the caller's, as any value a store answers is.
        Ok(plain.expose().clone())
    }
}

/// As current as the store beneath.
impl<K: Current, S> Current for Sealed<K, S> {}

/// What is sealed is where the store beneath is.
impl<K: Fleeting, S> Fleeting for Sealed<K, S> {}

impl<K: Kv, S: Sealer> Kv for Sealed<K, S> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let Some(held) = self.kv.get(key).await? else {
            return Ok(None);
        };
        Ok(Some(Stamped {
            value: self.opened(key, &held.value).await?,
            versionstamp: held.versionstamp,
        }))
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let sealed = self.sealed(key, value).await?;
        self.kv.set_if(key, sealed, expected).await
    }

    /// The store beneath says it, as every write is conditional on one of
    /// its own.
    fn one_wins(&self) -> bool {
        self.kv.one_wins()
    }

    /// The store beneath says it, as a batch is that store's own.
    fn together(&self) -> usize {
        self.kv.together()
    }

    /// Each value is sealed for its key before any is handed on, so a batch
    /// whose value does not seal reaches the store beneath not at all.
    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        let mut sealed = Vec::with_capacity(writes.len());
        for write in writes {
            sealed.push(match write {
                Write::Set {
                    key,
                    value,
                    expected,
                } => {
                    let value = self.sealed(&key, value).await?;
                    Write::Set {
                        key,
                        value,
                        expected,
                    }
                }
                // Neither has a value to seal.
                kept @ (Write::Delete { .. } | Write::Check { .. }) => kept,
            });
        }
        self.kv.write_together(sealed).await
    }

    /// The store beneath keeps the key as it is given.
    fn most_key(&self) -> usize {
        self.kv.most_key()
    }

    fn keeps(&self, key: &[String]) -> Result<(), StoreError> {
        self.kv.keeps(key)
    }

    /// The store beneath's, less what the seal adds to a value, which that
    /// store holds as well; and none where that store names none.
    fn most_value(&self) -> usize {
        match self.kv.most_value() {
            usize::MAX => usize::MAX,
            most => most.saturating_sub(AROUND),
        }
    }

    /// A key is deleted without its value being opened, so one that does
    /// not open can still be cleared away.
    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    /// Every value under `prefix` is opened, and one that does not open
    /// fails the listing: a list with a value left out would read as a
    /// store that never held it.
    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let mut pairs = self.kv.list(prefix).await?;
        for pair in &mut pairs {
            pair.value = self.opened(&pair.key, &pair.value).await?;
        }
        Ok(pairs)
    }

    /// The keys are the store's beneath, which are not sealed, so none of
    /// the values is read or opened: a key whose value does not open is
    /// still listed, as it can still be deleted.
    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        self.kv.keys(prefix).await
    }

    /// A page is the store's beneath, as the keys are, and its cursor is
    /// that store's: a store beneath that reads a page alone reads no more
    /// for this one, and no value is read or opened.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        self.kv.page(prefix, after, size).await
    }
}
