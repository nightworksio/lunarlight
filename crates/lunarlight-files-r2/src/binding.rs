//! R2, through its binding.

use std::fmt;
use std::future::Future;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use js_sys::{Array, BigInt, Date, Error, Object, Promise, Reflect, Uint8Array};
use lunarlight_files::{
    FilesErrorKind, Keys, ObjectFiles, Objects, ObjectsError, PartedObjects, RangedObjects,
    Unfinished, Version,
};
use lunarlight_secret::withheld::Quoted;
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    type Bucket;

    #[wasm_bindgen(method, catch)]
    async fn get(this: &Bucket, key: &str) -> Result<JsValue, JsValue>;

    /// The range of an object `options` names, under the conditions it names:
    /// an object with no body where they did not hold.
    #[wasm_bindgen(method, catch, js_name = get)]
    async fn get_where(this: &Bucket, key: &str, options: &Object) -> Result<JsValue, JsValue>;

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

    /// Begins an upload in parts to `key`.
    #[wasm_bindgen(method, catch, js_name = createMultipartUpload)]
    async fn create_multipart_upload(this: &Bucket, key: &str) -> Result<JsValue, JsValue>;

    /// The upload `id` to `key`, whether or not R2 knows it: nothing is asked
    /// of R2 for it.
    #[wasm_bindgen(method, catch, js_name = resumeMultipartUpload)]
    fn resume_multipart_upload(this: &Bucket, key: &str, id: &str) -> Result<Upload, JsValue>;

    /// An upload in parts.
    type Upload;

    #[wasm_bindgen(method, getter, js_name = uploadId)]
    fn upload_id(this: &Upload) -> String;

    #[wasm_bindgen(method, catch, js_name = uploadPart)]
    async fn upload_part(
        this: &Upload,
        number: u16,
        value: &Uint8Array,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn complete(this: &Upload, parts: &Array) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn abort(this: &Upload) -> Result<JsValue, JsValue>;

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

    /// Its entity tag, as an `ETag` header writes it.
    #[wasm_bindgen(method, getter, js_name = httpEtag)]
    fn http_etag(this: &Held) -> String;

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
#[derive(Clone)]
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
    UNIX_EPOCH.checked_add(Duration::from_millis(whole(millis)?))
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
            let size = whole(held.size());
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

/// The number `counted` is, where it is a whole one: JavaScript makes a
/// `BigInt` of no other, and one of a size or a time fits.
fn whole(counted: f64) -> Option<u64> {
    let whole = BigInt::new(&JsValue::from_f64(counted)).ok()?;
    u64::try_from(whole).ok()
}

/// What a read of a range asks R2: the `length` bytes from `first`, of the
/// object tagged `tag`, stated as the header `If-Match`.
fn asking_range(tag: &str, first: u64, length: u64) -> Result<Object, JsValue> {
    let set = |of: &Object, name: &str, value: &JsValue| {
        Reflect::set(of, &JsValue::from_str(name), value)
    };
    let range = Object::new();
    // JavaScript counts bytes in numbers that hold any size R2 keeps.
    set(&range, "offset", &counted(first)?)?;
    set(&range, "length", &counted(length)?)?;
    let headers = Headers::new();
    headers.set("If-Match", tag)?;
    let options = Object::new();
    set(&options, "range", &range)?;
    set(&options, "onlyIf", &headers)?;
    Ok(options)
}

/// `bytes`, as JavaScript counts them.
fn counted(bytes: u64) -> Result<JsValue, JsValue> {
    let number: f64 = bytes
        .to_string()
        .parse()
        .map_err(|_| JsValue::from_str("a count of bytes is no number"))?;
    Ok(JsValue::from_f64(number))
}

/// How many bytes of a file are asked for at once: enough that a call for each
/// is a small part of the time they take, and few enough that an isolate of 128
/// MB hands out many files at once.
const PIECE: u64 = 1 << 20;

/// A range of an object, which R2 holds to the object's tag in the one call.
impl RangedObjects for R2Objects {
    fn piece_bytes(&self) -> u64 {
        PIECE
    }

    fn stored(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Version>, ObjectsError>> + Send {
        let (bucket, key) = (self.bucket.clone(), key.to_owned());
        SendWrapper::new(async move {
            let held = bucket.head(&key).await.map_err(|threw| thrown(&threw))?;
            if !answered(&held) {
                return Ok(None);
            }
            let held: Held = held.unchecked_into();
            let length = whole(held.size())
                .ok_or_else(|| ObjectsError::refused("R2 answered an object and no size of it"))?;
            Ok(Some(Version {
                length,
                tag: held.http_etag(),
                modified: at(held.uploaded().get_time()),
            }))
        })
    }

    fn get_piece(
        &self,
        key: &str,
        tag: &str,
        first: u64,
        length: u64,
    ) -> impl Future<Output = Result<Vec<u8>, ObjectsError>> + Send {
        let (bucket, key, tag) = (self.bucket.clone(), key.to_owned(), tag.to_owned());
        SendWrapper::new(async move {
            let options = asking_range(&tag, first, length).map_err(|threw| thrown(&threw))?;
            let held = bucket.get_where(&key, &options).await;
            let held = held.map_err(|threw| thrown(&threw))?;
            let changed = || Err(ObjectsError::new(FilesErrorKind::Changed, ""));
            if !answered(&held) {
                return changed();
            }
            let held: Held = held.unchecked_into();
            // R2 answers the object and no body where another has the key.
            if held.http_etag() != tag || !answered(&held.body()) {
                return changed();
            }
            let buffer = held.array_buffer().await.map_err(|threw| thrown(&threw))?;
            let bytes = Uint8Array::new(&buffer).to_vec();
            if u64::try_from(bytes.len()) == Ok(length) {
                Ok(bytes)
            } else {
                Err(ObjectsError::refused(
                    "R2 answered other bytes than those asked for",
                ))
            }
        })
    }
}

/// How many bytes a part of a file is: more than the 5 MiB R2 takes at least,
/// and few enough that an isolate of 128 MB holds several uploads at once.
const PART: usize = 8 << 20;

/// The part `number`, tagged `tag`, as R2 is told of it to join it.
fn told(number: u16, tag: &str) -> Result<Object, JsValue> {
    let part = Object::new();
    let set = |name: &str, value: JsValue| Reflect::set(&part, &JsValue::from_str(name), &value);
    set("partNumber", JsValue::from(number))?;
    set("etag", JsValue::from_str(tag))?;
    Ok(part)
}

/// The parts tagged `tags`, in the order of their numbers from one, as R2 is
/// told of them.
fn listed_parts(tags: &[String]) -> Result<Array, JsValue> {
    let parts = Array::new();
    for (number, tag) in (1_u16..).zip(tags) {
        let part = told(number, tag)?;
        parts.push(&part);
    }
    Ok(parts)
}

/// R2's upload in parts.
///
/// R2 names no upload nobody finished through its binding, so a sweep is
/// refused as unsupported: it lets go of each itself, seven days after it was
/// begun unless the bucket's lifecycle rules say otherwise.
impl PartedObjects for R2Objects {
    fn part_bytes(&self) -> usize {
        PART
    }

    fn begin(&self, key: &str) -> impl Future<Output = Result<String, ObjectsError>> + Send {
        let (bucket, key) = (self.bucket.clone(), key.to_owned());
        SendWrapper::new(async move {
            let upload = bucket.create_multipart_upload(&key).await;
            let upload: Upload = upload.map_err(|threw| thrown(&threw))?.unchecked_into();
            Ok(upload.upload_id())
        })
    }

    fn put_part(
        &self,
        key: &str,
        upload: &str,
        number: u16,
        contents: Vec<u8>,
    ) -> impl Future<Output = Result<String, ObjectsError>> + Send {
        let upload = self.bucket.resume_multipart_upload(key, upload);
        SendWrapper::new(async move {
            let upload = upload.map_err(|threw| thrown(&threw))?;
            let value = Uint8Array::from(contents.as_slice());
            let part = upload.upload_part(number, &value).await;
            let part = part.map_err(|threw| thrown(&threw))?;
            let tag = Reflect::get(&part, &JsValue::from_str("etag"));
            let tag = tag.map_err(|threw| thrown(&threw))?.as_string();
            tag.ok_or_else(|| ObjectsError::refused("R2 put a part and gave it no tag"))
        })
    }

    fn join(
        &self,
        key: &str,
        upload: &str,
        tags: &[String],
    ) -> impl Future<Output = Result<(), ObjectsError>> + Send {
        let upload = self.bucket.resume_multipart_upload(key, upload);
        let parts = listed_parts(tags);
        SendWrapper::new(async move {
            let upload = upload.map_err(|threw| thrown(&threw))?;
            let parts = parts.map_err(|threw| thrown(&threw))?;
            let joined = upload.complete(&parts).await;
            joined.map_err(|threw| thrown(&threw))?;
            Ok(())
        })
    }

    fn let_go(
        &self,
        key: &str,
        upload: &str,
    ) -> impl Future<Output = Result<(), ObjectsError>> + Send {
        let upload = self.bucket.resume_multipart_upload(key, upload);
        SendWrapper::new(async move {
            let upload = upload.map_err(|threw| thrown(&threw))?;
            upload.abort().await.map_err(|threw| thrown(&threw))?;
            Ok(())
        })
    }

    fn unfinished(
        &self,
        _prefix: &str,
        _after: Option<Unfinished>,
    ) -> impl Future<Output = Result<Vec<Unfinished>, ObjectsError>> + Send {
        std::future::ready(Err(ObjectsError::unsupported(
            "R2 names no unfinished upload through its binding, and lets go of each itself",
        )))
    }
}
