//! A key-value store whose writes are conditional on what was read.

use std::fmt;

use lunarlight_secret::REDACTED;

use crate::error::StoreError;
use crate::page::{Cursor, Page, PageSize};
use crate::together::{Together, Write};

/// The version a key-value store keeps beside a value.
///
/// It is the store's own word for it, and says nothing to anyone else: two are
/// the same or they are not, and neither is the later one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Versionstamp(pub String);

/// A value and its versionstamp.
#[derive(Clone, PartialEq, Eq)]
pub struct Stamped {
    /// The value.
    pub value: Vec<u8>,
    /// Its versionstamp.
    pub versionstamp: Versionstamp,
}

/// The value is not shown: the application may keep a credential in it.
impl fmt::Debug for Stamped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stamped")
            .field("value", &format_args!("{REDACTED}"))
            .field("versionstamp", &self.versionstamp)
            .finish()
    }
}

/// The longest key a store writes, in bytes: the bytes of its parts and
/// one for each part, as a store that closes each part with a byte writes it.
///
/// It is the one bound a program holds its keys to, whatever store it runs
/// over: 512 fits each store of the kit, Postgres's index of a name that
/// writes a byte three ways and `DynamoDB`'s sort key among them. A store
/// refuses a longer key with the same words and kind on every backend, so a
/// key that is too long is found where the program is tried, not where it
/// first meets the strictest store. Two kinds take less, as their
/// [`Kv::most_key`] says: a store that keeps a key over several of the store
/// beneath, and one whose host gives a key a shorter name, as Fastly does.
///
/// The bound is of writing alone. A record under a longer key, written before
/// a store was held to the bound or by another program, is read, listed and
/// deleted as any other is: it has to be read, moved to a shorter key and
/// deleted once, and a store that refused to would hold it for ever.
pub const MOST_KEY_BYTES: usize = 512;

/// How long `key` is, as [`MOST_KEY_BYTES`] counts it: the bytes of its parts
/// and one for each part.
#[must_use]
pub fn key_bytes(key: &[String]) -> usize {
    key.iter()
        .map(|part| part.len().saturating_add(1))
        .fold(0, usize::saturating_add)
}

/// `key`, held to `most` bytes as [`key_bytes`] counts them: the one check of
/// the length of a key it writes that every store makes, with the one refusal.
///
/// # Errors
///
/// [`StoreError::refused`] where it is longer.
pub fn key_held(key: &[String], most: usize) -> Result<(), StoreError> {
    if key_bytes(key) > most {
        return Err(StoreError::refused(format_args!(
            "the key is longer than the {most} bytes the store keeps, its parts' and one for each part"
        )));
    }
    Ok(())
}

/// `value`, held to `most` bytes: the one check of a value's length that
/// every store makes, with the one refusal.
///
/// # Errors
///
/// [`StoreError::refused`] where it is longer.
pub fn value_held(value: &[u8], most: usize) -> Result<(), StoreError> {
    if value.len() > most {
        return Err(StoreError::refused(format_args!(
            "the value is larger than the {most} bytes the store keeps"
        )));
    }
    Ok(())
}

/// A key and its value.
#[derive(Clone, PartialEq, Eq)]
pub struct Pair {
    /// The key.
    pub key: Vec<String>,
    /// The value.
    pub value: Vec<u8>,
}

/// Neither half is shown. A session is kept under its own token as often as
/// not, so a key is no safer to print than a value.
impl fmt::Debug for Pair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pair")
            .field("key", &format_args!("{REDACTED}"))
            .field("value", &format_args!("{REDACTED}"))
            .finish()
    }
}

lunarlight_port::port! {
    /// A key-value store with versioned reads and an atomic check.
    ///
    /// A key is a list of parts, and two keys are the same where their parts are:
    /// `["a/b"]` is not `["a", "b"]`, whatever the store joins them with. A key
    /// has at least one part: one of none is refused by every store, as
    /// [`StoreError::partless`] is, and lists nothing as a prefix.
    ///
    /// A key that is written is at most [`most_key`](Kv::most_key) bytes, as
    /// [`key_bytes`] counts them, and a value at most
    /// [`most_value`](Kv::most_value): every store refuses to write a longer one
    /// before it asks anything of what it is kept in, through [`key_held`] and
    /// [`value_held`]. Every store keeps a key of [`MOST_KEY_BYTES`] but one that
    /// keeps a key over several of another's, and one whose host's names are
    /// shorter.
    ///
    /// Nothing but a write is held to the bound of a key: a record under a longer
    /// one is read, listed and deleted, and a batch that deletes it and writes it
    /// again under a shorter key is made. Where the host itself can name no such
    /// key, nothing is at it: a read answers none and a delete does nothing, with
    /// the host not asked.
    ///
    /// Nothing here writes without a condition. A write that takes no account of
    /// what is there loses whatever another writer put there in between, and the
    /// two lines it saves are the two a reader of the code needs.
    ///
    /// A reference to a store, a `Box` of one and an `Arc` of one are each a
    /// store, and so is a `dyn DynKv`, so code generic over `Kv` takes any of
    /// them with no wrapper type between.
    pub trait Kv: Sync {
        /// The value at `key`, and its versionstamp.
        ///
        /// # Errors
        ///
        /// When the store could not be reached, as [`StoreError`] says.
        fn get(
            &self,
            key: &[String],
        ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send => get_boxed;

        /// Sets `key` to `value` if its versionstamp is `expected`, or if it is
        /// absent when `expected` is `None`. Answers the new versionstamp, which
        /// `key` never had before, or `None` when the check failed and nothing was
        /// written.
        ///
        /// Of any number of writers that expect the same, one is answered a
        /// versionstamp.
        ///
        /// # Errors
        ///
        /// When the store could not be reached or does not hold such a value. One
        /// that became unreachable may have kept the value all the same, which
        /// reading it again tells.
        fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send => set_if_boxed;

        /// Deletes `key` if its versionstamp is `expected`. Answers whether it did:
        /// nothing is deleted when the check failed or the key is absent.
        ///
        /// # Errors
        ///
        /// When the store could not be reached, as [`StoreError`] says.
        fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> impl Future<Output = Result<bool, StoreError>> + Send => delete_if_boxed;

        /// Every key that starts with the parts of `prefix` and has more of its
        /// own, with its value, in no order. The whole store where `prefix` is
        /// empty.
        ///
        /// All of them are read into memory, so keep what may grow without end
        /// under a prefix that is never listed.
        ///
        /// # Errors
        ///
        /// When the store could not be reached, as [`StoreError`] says.
        fn list(
            &self,
            prefix: &[String],
        ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send => list_boxed;

        /// The keys [`list`](Kv::list) answers under `prefix`, in the order it
        /// answers them, without their values.
        ///
        /// A caller that needs only the keys says so, and a store that can
        /// read them without the values, as a branch reads one tree, does so.
        /// Every other store answers its list with the values dropped.
        ///
        /// # Errors
        ///
        /// As [`list`](Kv::list) is refused.
        fn keys(
            &self,
            prefix: &[String],
        ) -> impl Future<Output = Result<Vec<Vec<String>>, StoreError>> + Send => keys_boxed {
            let listed = self.list(prefix);
            async move {
                let pairs = listed.await?;
                Ok(pairs.into_iter().map(|pair| pair.key).collect())
            }
        }

        /// At most `size` of the keys under `prefix`, without their values:
        /// the first of them where `after` is `None`, and those after the
        /// page that answered `after` where it is a cursor. With them comes
        /// the cursor the next page is asked with, or `None` where the
        /// listing is done.
        ///
        /// The pages follow one order, the store's own, which its
        /// documentation names and which may not be the order of
        /// [`list`](Kv::list). A key that is under `prefix` from
        /// the first page to the last is answered once. One that is made
        /// or deleted in between is answered once or not at all.
        ///
        /// A page may hold fewer keys than `size`, and none, while it has
        /// a cursor: a store that reads past what is no key of the listing
        /// answers so. The listing is done where `next` is `None`, and not
        /// before. A store that finds the end only by reading on answers a
        /// last page with no key.
        ///
        /// A cursor is one a page of this store answered, read back from
        /// its text or not, and no other: another store's stands at a
        /// place in another order. A cursor is a place and no permission: a
        /// text that was altered is refused, or is another place under the
        /// same prefix, and none reads a key of another.
        ///
        /// A store that can read from a key on reads the page alone. One
        /// that has no way but to read all its keys at once answers each
        /// page from all of them, as [`Page::cut`] does. So does every
        /// store with no `page` of its own, from its [`keys`](Kv::keys).
        ///
        /// # Errors
        ///
        /// As [`keys`](Kv::keys) is refused, and where `after` was
        /// answered for another prefix.
        fn page(
            &self,
            prefix: &[String],
            after: Option<Cursor>,
            size: PageSize,
        ) -> impl Future<Output = Result<Page, StoreError>> + Send => page_boxed {
            let keys = self.keys(prefix);
            async move { Page::cut(prefix, keys.await?, after.as_ref(), size) }
        }

        /// Whether it is known that of several writers that expect the same,
        /// one is answered a versionstamp, as [`set_if`](Kv::set_if) says.
        ///
        /// Every store says so but one whose host does not promise it. What
        /// has a thing done once by a conditional write, such as a queue whose
        /// messages are claimed, asks this as it is made, and refuses such a
        /// store or is told to do without the promise.
        fn one_wins(&self) -> bool => one_wins_erased {
            true
        }

        /// How many writes [`write_together`](Kv::write_together) makes at
        /// once at most: none where the store makes no two writes together.
        ///
        /// A store that writes keys together does so in one step of its
        /// host's, a transaction or one atomic call, and says how many writes
        /// that step takes. One whose host has no such step says none. It is
        /// never made to seem to by writes made one after another: a reader
        /// between two of them would find the first made and the second not,
        /// and a writer that stopped between them would leave them so.
        ///
        /// What keeps one thing over several keys asks this as it is made,
        /// and refuses a store that says fewer than it writes, or is told to
        /// write them in an order a later run can finish.
        fn together(&self) -> usize => together_erased {
            0
        }

        /// Makes every one of `writes` or none of them, each held to the
        /// versionstamp it expects as [`set_if`](Kv::set_if) and
        /// [`delete_if`](Kv::delete_if) hold one write, and a
        /// [`Write::Check`] to a key it only read. Answers the versionstamp
        /// each set gave its key, or the write whose key was not at what it
        /// expected, as [`Together`] says.
        ///
        /// Of any number of batches that expect the same of one key, one is
        /// written. A batch of no writes is written with nothing asked of the
        /// store.
        ///
        /// A store with no way of its own refuses every batch that holds a
        /// write, as this does.
        ///
        /// # Errors
        ///
        /// Refused, with nothing written, where the batch holds more writes
        /// than [`together`](Kv::together) says, or a key twice, as
        /// [`Write::checked`] tells, or a key or a value longer than the
        /// store keeps, as [`Write::held`] does. Otherwise as [`set_if`](Kv::set_if) is:
        /// a store that became unreachable may have kept every write all the
        /// same, and reading them again tells.
        fn write_together(
            &self,
            writes: Vec<Write>,
        ) -> impl Future<Output = Result<Together, StoreError>> + Send => write_together_boxed {
            let none = Write::checked(&writes, 0);
            std::future::ready(none.map(|()| Together::Written(Vec::new())))
        }

        /// The longest key it keeps, as [`key_bytes`] counts it:
        /// [`MOST_KEY_BYTES`], or less for a store that keeps a key over
        /// several of the store beneath, which adds parts to it, and for one
        /// whose host names an item in fewer bytes.
        ///
        /// A key of as many bytes is kept whatever its parts hold. A longer one
        /// is refused, but by a store whose host counts the bytes of a key's
        /// name, which [`keeps`](Kv::keeps) asks.
        fn most_key(&self) -> usize => most_key_erased {
            MOST_KEY_BYTES
        }

        /// Whether it writes `key`, by its length alone, with nothing asked of
        /// what it is kept in: what a program that makes keys of what a
        /// stranger wrote asks before it writes one.
        ///
        /// # Errors
        ///
        /// [`StoreError::refused`], as [`key_held`] refuses a key longer than
        /// [`most_key`](Kv::most_key), where it does not.
        fn keeps(&self, key: &[String]) -> Result<(), StoreError> => keeps_erased {
            key_held(key, self.most_key())
        }

        /// The largest value it keeps, in bytes: the store's own number, as
        /// its documentation says, which [`Pieced`](crate::Pieced) makes
        /// larger. A store that names none answers `usize::MAX`, and is held
        /// to what it is kept in.
        fn most_value(&self) -> usize => most_value_erased {
            usize::MAX
        }
    }

    /// [`Kv`] as a trait object: every `Kv` is one.
    ///
    /// `Kv` itself cannot be made into an object, because each of its methods
    /// returns a future of a type of its own. This is the same port with the
    /// futures boxed, for the caller that chooses a store at run time. The port
    /// never boxes; only the caller that asks for an object pays for one.
    pub trait DynKv;
}

#[cfg(test)]
mod tests;
