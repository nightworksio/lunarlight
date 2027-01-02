//! Deno KV, through what `Deno.openKv()` answers.

use std::fmt;
use std::future::Future;

use js_sys::{Array, Object, TypeError, Uint8Array};
use lunarlight_store::{
    Current, Cursor, Kv, MOST_KEY_BYTES, Page, PageSize, Pair, Stamped, StoreError, Together,
    Versionstamp, Write, key_held, value_held,
};
use lunarlight_store_js::{member, message};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

use crate::stamp::{never_given, respelled};

#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    type Store;

    type Entries;

    type Atomic;

    #[wasm_bindgen(method, catch)]
    async fn get(this: &Store, key: &Array, options: &Object) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn list(this: &Store, selector: &Object, options: &Object) -> Result<Entries, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn next(this: &Entries) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn atomic(this: &Store) -> Result<Atomic, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn check(this: &Atomic, check: &Object) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn set(this: &Atomic, key: &Array, value: &Uint8Array) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn delete(this: &Atomic, key: &Array) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn commit(this: &Atomic) -> Result<JsValue, JsValue>;
}

/// The most checks Deno takes in one atomic operation, one for each write of a
/// batch.
const MOST_CHECKS: usize = 100;

/// The most bytes of a value Deno holds.
const MOST_VALUE: usize = 64 * 1024;

/// A Deno KV store.
///
/// Deno holds a value of up to 64 KiB, and a larger one is refused before it
/// is asked, as every store refuses a value past its bound. A key or a value
/// that another program put there, of another type than text and bytes, is refused
/// when it is read.
///
/// Keys are listed and paged in Deno's order: that of their parts, each compared
/// byte by byte as UTF-8. Deno hands over the value of each key it lists, so a page
/// has the values of its own keys read by the host, and none of them is copied out
/// of it.
///
/// A batch of up to 100 writes is one atomic operation, a check and a set or a
/// delete for each, and the check alone for a key that was only read, which Deno
/// commits whole or not at all. Its keys and values are up to 800 KiB together, and
/// a larger batch is refused.
pub struct DenoKv {
    store: SendWrapper<Store>,
}

impl DenoKv {
    /// The store that `Deno.openKv()` answered.
    ///
    /// It is used on the thread it was made on, which is the one it was opened on.
    #[must_use]
    pub fn new(opened: JsValue) -> Self {
        Self {
            store: SendWrapper::new(opened.unchecked_into()),
        }
    }

    /// Writes `value` at `key`, or deletes it where there is none, if its
    /// versionstamp is `expected`, as text. Answers the versionstamp of the write.
    fn write(
        &self,
        key: &[String],
        value: Option<Vec<u8>>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send + use<> {
        // A delete is of a key of any length.
        let held = parted(key).and_then(|()| match &value {
            Some(value) => {
                key_held(key, MOST_KEY_BYTES)?;
                value_held(value, MOST_VALUE)
            }
            None => Ok(()),
        });
        let named = named(key);
        let store = self.store.clone();
        let key = SendWrapper::new(parts(key));
        SendWrapper::new(async move {
            held?;
            // Deno would hold it, and no key's versionstamp is that text.
            let respelt = expected.as_ref().is_some_and(|stamp| respelled(&stamp.0));
            if respelt || !named {
                return Ok(None);
            }
            let expected = expected.map_or(JsValue::NULL, |stamp| stamp.0.into());
            let check = object(&[("key", &key), ("versionstamp", &expected)]);
            let atomic = store.atomic().map_err(failed)?;
            let written = async {
                atomic.check(&check)?;
                match value {
                    Some(value) => atomic.set(&key, &Uint8Array::from(value.as_slice())),
                    None => atomic.delete(&key),
                }?;
                atomic.commit().await
            };
            match written.await {
                // A commit whose check failed has none.
                Ok(committed) => Ok(stamp(&committed)),
                Err(thrown) if unheld(&thrown) => Ok(None),
                Err(thrown) => Err(failed(thrown)),
            }
        })
    }
}

impl DenoKv {
    /// The one atomic operation of `writes`, committed: the versionstamp Deno
    /// gave every set, or nothing where a check failed.
    fn committed(
        &self,
        writes: &[Write],
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send + use<> {
        let store = self.store.clone();
        let asked: Vec<_> = writes
            .iter()
            .filter(|write| named(write.key()))
            .map(|write| {
                let expected = write
                    .expected()
                    .map_or(JsValue::NULL, |stamp| JsValue::from_str(&stamp.0));
                let value = match write {
                    Write::Set { value, .. } => Some(Uint8Array::from(value.as_slice())),
                    Write::Delete { .. } | Write::Check { .. } => None,
                };
                let deleted = matches!(write, Write::Delete { .. });
                (parts(write.key()), expected, value, deleted)
            })
            .collect();
        let asked = SendWrapper::new(asked);
        SendWrapper::new(async move {
            let atomic = store.atomic().map_err(failed)?;
            let written = async {
                for (key, expected, value, deleted) in asked.iter() {
                    atomic.check(&object(&[("key", key), ("versionstamp", expected)]))?;
                    if let Some(value) = value {
                        atomic.set(key, value)?;
                    }
                    if *deleted {
                        atomic.delete(key)?;
                    }
                }
                atomic.commit().await
            };
            match written.await {
                // A commit whose check failed has none.
                Ok(committed) => Ok(stamp(&committed)),
                Err(thrown) if unheld(&thrown) => Ok(None),
                Err(thrown) => Err(failed(thrown)),
            }
        })
    }

    /// What every key of `writes` is at against what it expects, read after
    /// Deno refused them: Deno says no more than that a check failed.
    ///
    /// Where each key reads as expected, a key that was to be absent was made
    /// and deleted between, as no versionstamp is given again: the first that
    /// was to be absent is named.
    async fn moved(&self, writes: &[Write]) -> Result<Together, StoreError> {
        if let Some(moved) = Together::found(self, writes).await? {
            return Ok(moved);
        }
        let made = writes.iter().position(|write| write.expected().is_none());
        let made = made.and_then(|place| Together::moved(writes, place));
        made.ok_or_else(|| {
            StoreError::unavailable("Deno refused a batch whose keys are as it expects")
        })
    }

    /// What `each` makes of every entry Deno lists under `prefix`, or of those
    /// after the key `after` alone, in Deno's order, and of no more than `most`
    /// of them where that is given.
    fn listed<T: 'static>(
        &self,
        prefix: &[String],
        after: Option<&[String]>,
        most: Option<u32>,
        each: fn(&JsValue) -> Result<T, StoreError>,
    ) -> impl Future<Output = Result<Vec<T>, StoreError>> + Send + use<T> {
        let store = self.store.clone();
        let (selector, named) = (under(prefix, after), named(prefix));
        let options = strong();
        if let Some(most) = most {
            let limit = object(&[("limit", &most.into())]);
            Object::assign(&options, &limit);
        }
        SendWrapper::new(async move {
            let mut listed = Vec::new();
            if !named {
                return Ok(listed);
            }
            let entries = store.list(&selector, &options).map_err(failed)?;
            loop {
                let next = entries.next().await.map_err(failed)?;
                if member(&next, "done").is_truthy() {
                    return Ok(listed);
                }
                listed.push(each(&member(&next, "value"))?);
            }
        })
    }
}

/// The most bytes of a key Deno takes, as it writes one.
const MOST_WRITTEN: usize = 2048;

/// Whether Deno has an entry at `key`, or may have some under it. A key a store
/// writes always is one; a longer one holds nothing, and Deno refuses to be
/// asked of it.
///
/// Deno writes a part of text as a byte that says what it is, its bytes with one
/// more after each that is zero, and a zero.
fn named(key: &[String]) -> bool {
    let parts = key.iter().map(|part| {
        let zeros = part.bytes().filter(|byte| *byte == 0).count();
        part.len().saturating_add(zeros).saturating_add(2)
    });
    parts.fold(0, usize::saturating_add) <= MOST_WRITTEN
}

/// Refuses `key` where it has no parts: Deno answers that nothing is at such a
/// key, and is not asked.
fn parted(key: &[String]) -> Result<(), StoreError> {
    if key.is_empty() {
        Err(StoreError::partless())
    } else {
        Ok(())
    }
}

impl fmt::Debug for DenoKv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DenoKv").finish_non_exhaustive()
    }
}

/// Deno answers a strongly consistent read from all that was written before it,
/// and every read here asks for one.
impl Current for DenoKv {}

impl Kv for DenoKv {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        let (held, named) = (parted(key), named(key));
        let store = self.store.clone();
        let key = SendWrapper::new(parts(key));
        SendWrapper::new(async move {
            held?;
            if !named {
                return Ok(None);
            }
            let entry = store.get(&key, &strong()).await.map_err(failed)?;
            let Some(versionstamp) = stamp(&entry) else {
                return Ok(None);
            };
            let value = value(&entry)?;
            Ok(Some(Stamped {
                value,
                versionstamp,
            }))
        })
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.write(key, Some(value), expected)
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let deleted = self.write(key, None, Some(expected)).await?;
        Ok(deleted.is_some())
    }

    fn together(&self) -> usize {
        MOST_CHECKS
    }

    /// Every set of a committed batch is at the one versionstamp Deno gave
    /// the commit.
    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        Write::checked(&writes, MOST_CHECKS)?;
        Write::held(&writes, MOST_KEY_BYTES, MOST_VALUE)?;
        if writes.is_empty() {
            return Ok(Together::Written(Vec::new()));
        }
        // Deno would hold it, and no key's versionstamp is that text.
        let respelt = writes
            .iter()
            .position(|write| write.expected().is_some_and(|stamp| respelled(&stamp.0)));
        if let Some(moved) = respelt.and_then(|place| Together::moved(&writes, place)) {
            return Ok(moved);
        }
        // Nothing is at a key Deno has no entry of, so a write that expects
        // something there is at odds with it. A check that expects nothing
        // there holds, and is not sent.
        let unnamed = writes
            .iter()
            .position(|write| write.expected().is_some() && !named(write.key()));
        if let Some(moved) = unnamed.and_then(|place| Together::moved(&writes, place)) {
            return Ok(moved);
        }
        let Some(committed) = self.committed(&writes).await? else {
            return self.moved(&writes).await;
        };
        let written = writes.iter().map(|write| match write {
            Write::Set { .. } => Some(committed.clone()),
            Write::Delete { .. } | Write::Check { .. } => None,
        });
        Ok(Together::Written(written.collect()))
    }

    /// Deno's own: 64 KiB.
    fn most_value(&self) -> usize {
        MOST_VALUE
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.listed(prefix, None, None, |entry| {
            let (key, value) = (key(entry)?, value(entry)?);
            Ok(Pair { key, value })
        })
    }

    /// Deno has no list of keys alone, so it reads the values too, and none is
    /// looked at or copied out of it.
    fn keys(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Vec<String>>, StoreError>> + Send {
        self.listed(prefix, None, None, key)
    }

    /// Deno lists from the first key there can be after the cursor's, whether that
    /// is still there or not, and one entry more than the page holds, which says
    /// whether another page comes. So a page costs what it holds however many keys
    /// lie under the prefix.
    ///
    /// Deno's own cursor stands for a key as well, in a text of its own, so a page
    /// needs none of it: its place is the key, as in every other store.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let left = {
            let after = after.as_ref().map(|cursor| cursor.under(prefix));
            let after = after.transpose()?;
            let most = u32::try_from(size.get()).map_or(u32::MAX, |most| most.saturating_add(1));
            self.listed(prefix, after, Some(most), key)
        };
        Page::taken(prefix, left.await?, size)
    }
}

/// What Deno lists: every key under `prefix` and longer than it, or those after
/// the key `after` alone.
///
/// Deno lists from its start on, that key included. The first key after `after` is
/// `after` and one part more, the first part there is, which is no bytes: Deno
/// sorts bytes before text, so no key between the two is passed over, though
/// another program put it there.
fn under(prefix: &[String], after: Option<&[String]>) -> Object {
    let prefix = parts(prefix);
    let Some(after) = after else {
        return object(&[("prefix", &prefix)]);
    };
    let start = parts(after);
    start.push(&Uint8Array::new_with_length(0));
    object(&[("prefix", &prefix), ("start", &start)])
}

/// What a read is asked with, so that it is not one Deno may answer late. It is
/// what Deno does unless it is told otherwise, and is not left to that.
fn strong() -> Object {
    object(&[("consistency", &JsValue::from_str("strong"))])
}

fn parts(key: &[String]) -> Array {
    key.iter().map(|part| JsValue::from_str(part)).collect()
}

/// The versionstamp of an entry or a commit, where it has one.
fn stamp(of: &JsValue) -> Option<Versionstamp> {
    member(of, "versionstamp").as_string().map(Versionstamp)
}

/// The key of an entry.
fn key(entry: &JsValue) -> Result<Vec<String>, StoreError> {
    let key = Array::from(&member(entry, "key")).into_iter();
    let key = key.map(|part| part.as_string()).collect::<Option<_>>();
    key.ok_or_else(|| StoreError::refused("a key has a part that is no text"))
}

/// The bytes of an entry.
fn value(entry: &JsValue) -> Result<Vec<u8>, StoreError> {
    let value = member(entry, "value").dyn_into::<Uint8Array>();
    value
        .map(|value| value.to_vec())
        .map_err(|_| StoreError::refused("a value is no bytes"))
}

/// Whether `thrown` is Deno's refusal of a versionstamp it could not have given,
/// which no key holds.
fn unheld(thrown: &JsValue) -> bool {
    thrown.is_instance_of::<TypeError>() && never_given(&message(thrown))
}

/// Deno throws a `TypeError` for what it does not hold, such as a value that is too
/// large, and another error for what went wrong.
fn failed(thrown: JsValue) -> StoreError {
    match thrown.dyn_into::<TypeError>() {
        Ok(refused) => StoreError::refused(message(&refused)),
        Err(thrown) => StoreError::unavailable(message(&thrown)),
    }
}

fn object(members: &[(&str, &JsValue)]) -> Object {
    let entries: Array = members
        .iter()
        .map(|(name, value)| Array::of2(&(*name).into(), value))
        .collect();
    Object::from_entries(&entries).unwrap_or_default()
}
