//! R2, through its binding.

use std::fmt;
use std::future::Future;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use js_sys::{Array, Date, Error, Object, Promise, Reflect, Uint8Array};
use lunarlight_files::{Keys, ObjectFiles, Objects, ObjectsError};
use lunarlight_secret::withheld::Quoted;
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    type Bucket;

    #[wasm_bindgen(method, catch)]
    async fn get(this: &Bucket, key: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn head(this: &Bucket, key: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn put(this: &Bucket, key: &str, value: &Uint8Array) -> Result<JsValue, JsValue>;

    /// A put under the conditions `options` names, which answers `null`
    /// where they did not hold.
    #[wasm_bindgen(method, catch, js_name = put)]
    async fn put_where(
        this: &Bucket,
        key: &str,
        value: &Uint8Array,
        options: &Object,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn delete(this: &Bucket, key: &str) -> Result<JsValue, JsValue>;

    /// The keys `options` asks for, in the order of their bytes.
    #[wasm_bindgen(method, catch)]
    async fn list(this: &Bucket, options: &Object) -> Result<JsValue, JsValue>;

    /// What R2 answers a listing with.
    type Listed;

    #[wasm_bindgen(method, getter)]
    fn objects(this: &Listed) -> Array;

    #[wasm_bindgen(method, getter)]
    fn truncated(this: &Listed) -> bool;

    #[wasm_bindgen(method, getter, js_name = delimitedPrefixes)]
    fn delimited_prefixes(this: &Listed) -> Array;

    /// The headers of a request, which a Worker has as a global, and which
    /// R2 reads a put's conditions from as an HTTP request states them.
    type Headers;

    #[wasm_bindgen(constructor)]
    fn new() -> Headers;

    #[wasm_bindgen(method, catch)]
    fn set(this: &Headers, name: &str, value: &str) -> Result<(), JsValue>;

    /// An object R2 answered with, its body not yet read.
    type Held;

    #[wasm_bindgen(method, getter)]
    fn size(this: &Held) -> f64;

    #[wasm_bindgen(method, getter)]
    fn body(this: &Held) -> Stream;

    #[wasm_bindgen(method, getter)]
    fn uploaded(this: &Held) -> Date;

    #[wasm_bindgen(method, catch, js_name = arrayBuffer)]
    async fn array_buffer(this: &Held) -> Result<JsValue, JsValue>;

    /// The stream of an object's body.
    type Stream;

    #[wasm_bindgen(method)]
    fn cancel(this: &Stream) -> Promise;
}

/// The files port kept in an R2 bucket, through the binding a Worker has
/// to it.
pub type R2Files = ObjectFiles<R2Objects>;

/// The objects of a Cloudflare R2 bucket, through the binding a Worker has
/// to it.
pub struct R2Objects {
    bucket: SendWrapper<Bucket>,
    /// What the caller says the bucket is called.
    name: String,
}

impl R2Objects {
    /// The bucket that `binding` reaches, as the Worker's `env` holds it,
    /// called `name`: the name of its binding, or of the bucket.
    ///
    /// A binding says neither, so the cursor of a walk is bound to `name`,
    /// and one a walk of a bucket called otherwise gave is refused. Two
    /// buckets called the same take each other's cursors.
    ///
    /// It is used on the thread it was made on, which in a Worker is the
    /// only one.
    #[must_use]
    pub fn new(binding: JsValue, name: &str) -> Self {
        Self {
            bucket: SendWrapper::new(binding.unchecked_into()),
            name: name.to_owned(),
        }
    }
}

impl fmt::Debug for R2Objects {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("R2Objects").finish_non_exhaustive()
    }
}

/// The most characters of what R2 said that an error quotes: enough for a
/// message, and no more of one that quotes a whole document back.
const MOST_SAID: usize = 300;

/// What R2 threw, in its words, as far as [`MOST_SAID`] characters with
/// every credential withheld: what is no error says nothing, and may be
/// anything, so nothing of it is told.
fn thrown(threw: &JsValue) -> ObjectsError {
    let said = threw.dyn_ref::<Error>().map(Error::message);
    match said {
        Some(said) => {
            let said = Quoted::excerpt(&String::from(said), MOST_SAID);
            ObjectsError::refused(format_args!("R2 threw: {}", said.as_str()))
        }
        None => ObjectsError::refused("R2 threw what is no error"),
    }
}

/// The conditions of a put that an object already there refuses: `onlyIf`,
/// as the headers `If-None-Match: *`. R2 reads `*` as any object where it
/// is stated in headers; stated as an `etagDoesNotMatch` of its own, it is
/// the tag `*`, which no object has, and the put would go over the object.
fn only_where_absent() -> Result<Object, JsValue> {
    let headers = Headers::new();
    headers.set("If-None-Match", "*")?;
    let options = Object::new();
    Reflect::set(&options, &JsValue::from_str("onlyIf"), &headers)?;
    Ok(options)
}

/// How many keys and prefixes one answer of a listing names: as many as
/// R2 names at most.
const MOST_NAMED: u32 = 1000;

/// What a listing asks R2: the keys that begin with `prefix` and sort
/// after `after`, and, where it is not `deep`, those with a `/` after the
/// prefix by what they begin with.
fn asking(prefix: &str, after: &str, deep: bool) -> Result<Object, JsValue> {
    let options = Object::new();
    let set = |name: &str, value: JsValue| Reflect::set(&options, &JsValue::from_str(name), &value);
    set("prefix", JsValue::from_str(prefix))?;
    set("limit", JsValue::from(MOST_NAMED))?;
    if !after.is_empty() {
        set("startAfter", JsValue::from_str(after))?;
    }
    if !deep {
        set("delimiter", JsValue::from_str("/"))?;
    }
    Ok(options)
}

/// The key or the prefix `named` is, which R2 names as text.
fn text(named: &JsValue) -> Result<String, ObjectsError> {
    named
        .as_string()
        .ok_or_else(|| ObjectsError::refused("R2 named a key that is no text"))
}

/// What `listed` names: its keys, its prefixes, and, where R2 holds more,
/// the last of them all to ask on after. R2 names both in one order, so
/// the last it named is the one of the two that sorts last.
fn named(listed: &Listed) -> Result<Keys, ObjectsError> {
    let key = JsValue::from_str("key");
    let (objects, rolled) = (listed.objects(), listed.delimited_prefixes());
    let keys = objects.iter().map(|object| {
        let key = Reflect::get(&object, &key).map_err(|threw| thrown(&threw))?;
        text(&key)
    });
    let keys: Vec<String> = keys.collect::<Result<_, _>>()?;
    let prefixes = rolled.iter().map(|prefix| text(&prefix));
    let prefixes: Vec<String> = prefixes.collect::<Result<_, _>>()?;
    let more = if listed.truncated() {
        let last = keys.last().max(prefixes.last()).cloned();
        let last = last.ok_or_else(|| {
            ObjectsError::refused("R2 said it holds more keys, and named none to ask on after")
        })?;
        Some(last)
    } else {
        None
    };
    Ok(Keys::new(keys, prefixes, more))
}

/// The time `millis` after 1970, as a JavaScript date counts it, where it
/// is a whole number of them that a clock holds: a date that is no time
/// is no number.
fn at(millis: f64) -> Option<SystemTime> {
    // A whole number is written without a point, so it reads as the
    // integer it is, with no cast that could round it.
    let millis: u64 = millis.to_string().parse().ok()?;
    UNIX_EPOCH.checked_add(Duration::from_millis(millis))
}

/// Whether R2 answered an object, rather than `null` for none.
fn answered(value: &JsValue) -> bool {
    !value.is_null() && !value.is_undefined()
}

impl Objects for R2Objects {
    fn get(
        &self,
        key: &str,
        most: u64,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, ObjectsError>> + Send {
        let (bucket, key) = (self.bucket.clone(), key.to_owned());
        SendWrapper::new(async move {
            let held = bucket.get(&key).await.map_err(|threw| thrown(&threw))?;
            if !answered(&held) {
                return Ok(None);
            }
            let held: Held = held.unchecked_into();
            // A whole number is written without a point, so the size reads
            // as the integer it is, with no cast that could round it.
            let size: Option<u64> = held.size().to_string().parse().ok();
            if size.is_none_or(|size| size > most) {
                // What is left of the body is not wanted: the stream is let
                // go of, unread.
                drop(held.body().cancel());
                return Err(ObjectsError::too_large(most));
            }
            let buffer = held.array_buffer().await.map_err(|threw| thrown(&threw))?;
            let bytes = Uint8Array::new(&buffer).to_vec();
            if u64::try_from(bytes.len()).is_ok_and(|length| length <= most) {
                Ok(Some(bytes))
            } else {
                Err(ObjectsError::too_large(most))
            }
        })
    }

    fn exists(&self, key: &str) -> impl Future<Output = Result<bool, ObjectsError>> + Send {
        let (bucket, key) = (self.bucket.clone(), key.to_owned());
        SendWrapper::new(async move {
            let held = bucket.head(&key).await.map_err(|threw| thrown(&threw))?;
            Ok(answered(&held))
        })
    }

    fn put(
        &self,
        key: &str,
        contents: Vec<u8>,
    ) -> impl Future<Output = Result<(), ObjectsError>> + Send {
        let (bucket, key) = (self.bucket.clone(), key.to_owned());
        SendWrapper::new(async move {
            let value = Uint8Array::from(contents.as_slice());
            bucket
                .put(&key, &value)
                .await
                .map_err(|threw| thrown(&threw))?;
            Ok(())
        })
    }

    fn delete(&self, key: &str) -> impl Future<Output = Result<(), ObjectsError>> + Send {
        let (bucket, key) = (self.bucket.clone(), key.to_owned());
        SendWrapper::new(async move {
            bucket.delete(&key).await.map_err(|threw| thrown(&threw))?;
            Ok(())
        })
    }

    fn put_absent(
        &self,
        key: &str,
        contents: Vec<u8>,
    ) -> impl Future<Output = Result<bool, ObjectsError>> + Send {
        let (bucket, key) = (self.bucket.clone(), key.to_owned());
        SendWrapper::new(async move {
            let options = only_where_absent().map_err(|threw| thrown(&threw))?;
            let value = Uint8Array::from(contents.as_slice());
            let put = bucket
                .put_where(&key, &value, &options)
                .await
                .map_err(|threw| thrown(&threw))?;
            // R2 answers the object it put, and `null` where one was there.
            Ok(answered(&put))
        })
    }

    fn list(
        &self,
        prefix: &str,
        after: &str,
        deep: bool,
    ) -> impl Future<Output = Result<Keys, ObjectsError>> + Send {
        let bucket = self.bucket.clone();
        let (prefix, after) = (prefix.to_owned(), after.to_owned());
        SendWrapper::new(async move {
            let options = asking(&prefix, &after, deep).map_err(|threw| thrown(&threw))?;
            let listed = bucket.list(&options).await;
            let listed: Listed = listed.map_err(|threw| thrown(&threw))?.unchecked_into();
            named(&listed)
        })
    }

    fn identity(&self) -> String {
        self.name.clone()
    }

    fn modified(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<SystemTime>, ObjectsError>> + Send {
        let (bucket, key) = (self.bucket.clone(), key.to_owned());
        SendWrapper::new(async move {
            let held = bucket.head(&key).await.map_err(|threw| thrown(&threw))?;
            if !answered(&held) {
                return Ok(None);
            }
            let held: Held = held.unchecked_into();
            match at(held.uploaded().get_time()) {
                Some(put) => Ok(Some(put)),
                None => Err(ObjectsError::refused(
                    "R2 answered an object and no time it was put",
                )),
            }
        })
    }
}
