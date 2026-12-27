//! Deno KV, through what `Deno.openKv()` answers.

use std::fmt;
use std::future::Future;

use js_sys::{Array, Object, TypeError, Uint8Array};
use lunarlight_store::{Current, Kv, Pair, Stamped, StoreError, Versionstamp};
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

/// A Deno KV store.
///
/// Deno holds a value of up to 64 KiB and refuses a larger one. A key or a value
/// that another program put there, of another type than text and bytes, is refused
/// when it is read.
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
        let store = self.store.clone();
        let key = SendWrapper::new(parts(key));
        SendWrapper::new(async move {
            // Deno would hold it, and no key's versionstamp is that text.
            if expected.as_ref().is_some_and(|stamp| respelled(&stamp.0)) {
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
        let store = self.store.clone();
        let key = SendWrapper::new(parts(key));
        SendWrapper::new(async move {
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

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        let store = self.store.clone();
        let prefix = SendWrapper::new(parts(prefix));
        SendWrapper::new(async move {
            let entries = store
                .list(&object(&[("prefix", &prefix)]), &strong())
                .map_err(failed)?;
            let mut pairs = Vec::new();
            loop {
                let next = entries.next().await.map_err(failed)?;
                if member(&next, "done").is_truthy() {
                    return Ok(pairs);
                }
                let entry = member(&next, "value");
                let key = Array::from(&member(&entry, "key")).into_iter();
                let key = key.map(|part| part.as_string()).collect::<Option<_>>();
                pairs.push(Pair {
                    key: key
                        .ok_or_else(|| StoreError::refused("a key has a part that is no text"))?,
                    value: value(&entry)?,
                });
            }
        })
    }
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
