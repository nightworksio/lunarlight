//! A store of whole objects by key, in memory.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_files::{
    FilesErrorKind, Keys, Objects, ObjectsError, PartedObjects, RangedObjects, Unfinished, Version,
};

use crate::awaited::awaited;
use crate::held::Held;

/// An [`Objects`] in memory: a bucket, for the test of what keeps its
/// state in one, with no S3 or R2 under it. Files kept in it through
/// `lunarlight_files::ObjectFiles` pass
/// [`files_conformance`](crate::conformance::files_conformance) as files
/// kept in a real bucket do, those staged in it
/// [`staged_conformance`](crate::conformance::staged_conformance), and those
/// opened in it
/// [`opened_conformance`](crate::conformance::opened_conformance). It passes
/// [`objects_conformance`](crate::conformance::objects_conformance),
/// [`ranged_conformance`](crate::conformance::ranged_conformance) and
/// [`parted_conformance`](crate::conformance::parted_conformance) itself.
///
/// What it keeps of the port's contract:
///
/// - A key is any text, and `/` means nothing in it: `a/b` and `a/` are two
///   keys, and neither needs the other.
/// - A get of a key it holds nothing at answers nothing, and one of an
///   object larger than its bound is [`FilesErrorKind::TooLarge`] and hands
///   back none of it.
/// - A put replaces the object whole, and a delete of a key it holds
///   nothing at does nothing.
/// - A put only where the key holds nothing is decided and done in the one
///   call, so of several callers at once one is answered that it put it.
/// - The keys below a prefix are named in the order of their bytes, after
///   the key it is asked to go on after, a thousand an answer unless
///   [`FakeObjects::naming`] says otherwise. Asked not to go deep, it
///   names once, as a prefix, what the keys with a `/` after the prefix
///   begin with, and names a prefix again that it is asked to go on
///   after, for the keys below it, as a store may.
/// - An object is taken in parts, each of
///   [`FakeObjects::parting`]'s bytes but the last, which stand nowhere until
///   they are joined, by the tag each was given and in the order of their
///   numbers. An upload neither joined nor let go of is named as unfinished.
/// - A range of an object is answered of the one put under the tag it is asked
///   by, and refused as [`FilesErrorKind::Changed`] once another was put or it
///   was deleted. No more than a part is asked for at once.
///
/// It tells time by its puts and by the uploads begun: the first object put
/// was put one second after 1970, the next two, so a test knows which of two
/// was put later with no clock.
///
/// A store refuses what is asked of it for reasons of its own, an absent
/// bucket or a role that may not, so a test that needs a refusal asks for
/// it with [`FakeObjects::fail_next`].
///
/// It keeps the key of every call that was waited for, in order, whatever
/// it answered: what a test asks to see which keys a reader looked at. A
/// call that names keys is kept by its prefix.
///
/// A call nobody waits for does nothing, as with a real store, and is not
/// kept. Its `Debug` shows nothing of what it holds, which may be a
/// credential.
///
/// [`FilesErrorKind::TooLarge`]: lunarlight_files::FilesErrorKind::TooLarge
#[derive(Debug, Default)]
pub struct FakeObjects(Held<Bucket>);

/// What it holds.
#[derive(Default)]
struct Bucket {
    fails: Option<ObjectsError>,
    store: Store,
    asked: Vec<String>,
    /// How many keys and prefixes an answer names, where a test said.
    named: Option<usize>,
    /// How many bytes a part is, where a test said.
    parting: Option<usize>,
    /// What the bucket is called, where a test said.
    called: String,
}

/// How many keys and prefixes an answer names, as S3 names them.
const NAMED: usize = 1_000;

/// How many bytes a part is, as S3 takes at least.
const PART: usize = 5 << 20;

/// What parts a key into the directories a store has none of.
const MARK: char = '/';

/// Its objects, and when each was put.
#[derive(Default)]
struct Store {
    held: BTreeMap<String, Vec<u8>>,
    /// When each object was put, in puts since the first.
    put: BTreeMap<String, u64>,
    /// How many objects it was asked to put, and uploads to begin.
    puts: u64,
    /// The uploads under way, by the count each was begun at.
    uploads: BTreeMap<u64, Uploaded>,
}

/// An upload under way: the key it is to, and its parts by their numbers.
struct Uploaded {
    key: String,
    parts: BTreeMap<u16, Vec<u8>>,
}

/// What the store calls the upload begun at `count`.
fn upload_id(count: u64) -> String {
    format!("upload-{count}")
}

/// The tag of the part `number`.
fn tag(number: u16) -> String {
    format!("tag-{number}")
}

/// The time `count` seconds after 1970, which no clock runs out of.
fn at(count: u64) -> SystemTime {
    let at = UNIX_EPOCH.checked_add(Duration::from_secs(count));
    at.unwrap_or(UNIX_EPOCH)
}

impl Store {
    /// The keys that begin with `prefix` and sort after `after`, at most
    /// `most` of them and of the prefixes that stand for the rest.
    fn named(&self, prefix: &str, after: &str, deep: bool, most: usize) -> Keys {
        let mut keys: Vec<String> = Vec::new();
        let mut prefixes: Vec<String> = Vec::new();
        let mut last = None;
        let asked = |key: &&String| key.starts_with(prefix) && key.as_str() > after;
        for key in self.held.keys().filter(asked) {
            let rest = key.strip_prefix(prefix).unwrap_or(key);
            let rolled = rest.contains(MARK) && !deep;
            let name = if rolled {
                let head = rest.split_inclusive(MARK).next().unwrap_or(rest);
                format!("{prefix}{head}")
            } else {
                key.clone()
            };
            if rolled && prefixes.last() == Some(&name) {
                continue;
            }
            if keys.len().saturating_add(prefixes.len()) >= most {
                return Keys::new(keys, prefixes, last);
            }
            last = Some(name.clone());
            if rolled {
                prefixes.push(name);
            } else {
                keys.push(name);
            }
        }
        Keys::new(keys, prefixes, None)
    }

    /// Puts `contents` at `key`, in place of any object there.
    fn put(&mut self, key: &str, contents: Vec<u8>) {
        let count = self.count();
        self.put.insert(key.to_owned(), count);
        self.held.insert(key.to_owned(), contents);
    }

    /// The count of the put being made, or the upload begun.
    fn count(&mut self) -> u64 {
        // No test makes `u64::MAX` puts; past it, the count stays there.
        self.puts = self.puts.saturating_add(1);
        self.puts
    }

    /// The count `upload` to `key` was begun at, where it is under way.
    fn under_way(&self, key: &str, upload: &str) -> Result<u64, ObjectsError> {
        let mut uploads = self.uploads.iter();
        let found = uploads.find(|(count, one)| one.key == key && upload_id(**count) == upload);
        found
            .map(|(count, _)| *count)
            .ok_or_else(|| ObjectsError::refused("no such upload is under way"))
    }

    /// Joins `upload` to `key`, its parts tagged `tags` and each but the last
    /// `part` bytes long.
    fn join(
        &mut self,
        key: &str,
        upload: &str,
        tags: &[String],
        part: usize,
    ) -> Result<(), ObjectsError> {
        let count = self.under_way(key, upload)?;
        let parts = self.uploads.get(&count).map(|one| &one.parts);
        let parts = parts.into_iter().flatten();
        let held: Vec<(String, &Vec<u8>)> = parts.map(|(at, held)| (tag(*at), held)).collect();
        if held.is_empty() || !held.iter().map(|(tag, _)| tag).eq(tags) {
            return Err(ObjectsError::refused("the parts named are not those put"));
        }
        let whole = held.split_last().map_or(&[][..], |(_, whole)| whole);
        if whole.iter().any(|(_, held)| held.len() != part) {
            return Err(ObjectsError::refused("a part but the last is not whole"));
        }
        let joined = held.iter().flat_map(|(_, held)| held.iter().copied());
        let joined = joined.collect();
        self.uploads.remove(&count);
        self.put(key, joined);
        Ok(())
    }
}

impl FakeObjects {
    /// An empty bucket.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same bucket, called `name`: what it tells itself from another
    /// bucket by, which the cursor of a walk of its files is bound to. A
    /// bucket is called nothing until it is told.
    #[must_use]
    pub fn called(self, name: &str) -> Self {
        name.clone_into(&mut self.0.lock().called);
        self
    }

    /// The same bucket, naming at most `most` keys and prefixes in each
    /// answer, and at least one: a store that answers in parts, for the
    /// test of what asks it on.
    #[must_use]
    pub fn naming(self, most: usize) -> Self {
        self.0.lock().named = Some(most.max(1));
        self
    }

    /// The same bucket, whose parts are `bytes` long, and at least one, and
    /// whose objects are read as many at once: for the test of a file of
    /// several that is not megabytes long.
    #[must_use]
    pub fn parting(self, bytes: usize) -> Self {
        self.0.lock().parting = Some(bytes.max(1));
        self
    }

    /// The key of every upload under way, in the order they were begun: what
    /// a test asks to see that none was left.
    #[must_use]
    pub fn uploads(&self) -> Vec<String> {
        let bucket = self.0.lock();
        let uploads = bucket.store.uploads.values();
        uploads.map(|one| one.key.clone()).collect()
    }

    /// Holds `contents` at `key`, as another program that writes to the
    /// bucket would before the test runs: not asked of it, so not kept as
    /// asked.
    pub fn hold(&self, key: &str, contents: impl Into<Vec<u8>>) {
        self.0.lock().store.put(key, contents.into());
    }

    /// Fails the next call with `error`, with nothing read, put or deleted:
    /// a bucket that is not there, a role that may not, a store that did
    /// not answer.
    pub fn fail_next(&self, error: ObjectsError) {
        self.0.lock().fails = Some(error);
    }

    /// Every key it holds an object at, in order: what a test asks to see
    /// that nothing else was put.
    #[must_use]
    pub fn keys(&self) -> Vec<String> {
        self.0.lock().store.held.keys().cloned().collect()
    }

    /// The key of every call it was asked, in order, whatever each
    /// answered.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.0.lock().asked.clone()
    }

    /// How many keys and prefixes an answer names.
    fn names(&self) -> usize {
        self.0.lock().named.unwrap_or(NAMED)
    }

    /// The bucket, with `key` kept as asked, unless this call is to fail.
    fn answer<T>(
        &self,
        key: &str,
        answer: impl FnOnce(&mut Store) -> Result<T, ObjectsError>,
    ) -> Result<T, ObjectsError> {
        let mut bucket = self.0.lock();
        bucket.asked.push(key.to_owned());
        match bucket.fails.take() {
            Some(error) => Err(error),
            None => answer(&mut bucket.store),
        }
    }
}

impl Objects for FakeObjects {
    async fn get(&self, key: &str, most: u64) -> Result<Option<Vec<u8>>, ObjectsError> {
        awaited(|| {
            self.answer(key, |store| match store.held.get(key) {
                Some(object)
                    if u64::try_from(object.len()).map_or(true, |length| length > most) =>
                {
                    Err(ObjectsError::too_large(most))
                }
                object => Ok(object.cloned()),
            })
        })
        .await
    }

    async fn exists(&self, key: &str) -> Result<bool, ObjectsError> {
        awaited(|| self.answer(key, |store| Ok(store.held.contains_key(key)))).await
    }

    async fn put(&self, key: &str, contents: Vec<u8>) -> Result<(), ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                store.put(key, contents);
                Ok(())
            })
        })
        .await
    }

    async fn delete(&self, key: &str) -> Result<(), ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                store.held.remove(key);
                store.put.remove(key);
                Ok(())
            })
        })
        .await
    }

    async fn put_absent(&self, key: &str, contents: Vec<u8>) -> Result<bool, ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                let absent = !store.held.contains_key(key);
                if absent {
                    store.put(key, contents);
                }
                Ok(absent)
            })
        })
        .await
    }

    async fn list(&self, prefix: &str, after: &str, deep: bool) -> Result<Keys, ObjectsError> {
        let most = self.names();
        awaited(|| self.answer(prefix, |store| Ok(store.named(prefix, after, deep, most)))).await
    }

    async fn modified(&self, key: &str) -> Result<Option<SystemTime>, ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                let put = store.put.get(key).copied();
                Ok(put.map(at))
            })
        })
        .await
    }

    fn identity(&self) -> String {
        self.0.lock().called.clone()
    }
}

impl PartedObjects for FakeObjects {
    fn part_bytes(&self) -> usize {
        self.0.lock().parting.unwrap_or(PART)
    }

    async fn begin(&self, key: &str) -> Result<String, ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                let count = store.count();
                let upload = Uploaded {
                    key: key.to_owned(),
                    parts: BTreeMap::new(),
                };
                store.uploads.insert(count, upload);
                Ok(upload_id(count))
            })
        })
        .await
    }

    async fn put_part(
        &self,
        key: &str,
        upload: &str,
        number: u16,
        contents: Vec<u8>,
    ) -> Result<String, ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                let count = store.under_way(key, upload)?;
                if let Some(one) = store.uploads.get_mut(&count) {
                    one.parts.insert(number, contents);
                }
                Ok(tag(number))
            })
        })
        .await
    }

    async fn join(&self, key: &str, upload: &str, tags: &[String]) -> Result<(), ObjectsError> {
        let part = self.part_bytes();
        awaited(|| self.answer(key, |store| store.join(key, upload, tags, part))).await
    }

    async fn let_go(&self, key: &str, upload: &str) -> Result<(), ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                let count = store.under_way(key, upload)?;
                store.uploads.remove(&count);
                Ok(())
            })
        })
        .await
    }

    async fn unfinished(
        &self,
        prefix: &str,
        after: Option<Unfinished>,
    ) -> Result<Vec<Unfinished>, ObjectsError> {
        let most = self.names();
        awaited(|| {
            self.answer(prefix, |store| {
                // They are named in the order they were begun.
                let later = |begun: SystemTime| {
                    let after = after.as_ref();
                    after.is_none_or(|after| begun > after.begun)
                };
                let below = store.uploads.iter();
                let below = below.filter(|(_, one)| one.key.starts_with(prefix));
                let left = below.map(|(count, one)| Unfinished {
                    key: one.key.clone(),
                    upload: upload_id(*count),
                    begun: at(*count),
                });
                Ok(left.filter(|left| later(left.begun)).take(most).collect())
            })
        })
        .await
    }
}

impl Store {
    /// Which version the object at `key` is, where there is one: the one the
    /// last put of it made.
    fn version(&self, key: &str) -> Option<Version> {
        let (held, put) = (self.held.get(key)?, self.put.get(key)?);
        Some(Version {
            length: u64::try_from(held.len()).unwrap_or(u64::MAX),
            tag: format!("\"put-{put}\""),
            modified: Some(at(*put)),
        })
    }
}

impl RangedObjects for FakeObjects {
    fn piece_bytes(&self) -> u64 {
        u64::try_from(self.part_bytes()).unwrap_or(u64::MAX)
    }

    async fn stored(&self, key: &str) -> Result<Option<Version>, ObjectsError> {
        awaited(|| self.answer(key, |store| Ok(store.version(key)))).await
    }

    async fn get_piece(
        &self,
        key: &str,
        tag: &str,
        first: u64,
        length: u64,
    ) -> Result<Vec<u8>, ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                if store.version(key).is_none_or(|held| held.tag != tag) {
                    return Err(ObjectsError::new(FilesErrorKind::Changed, ""));
                }
                let count = |bytes: u64| usize::try_from(bytes).unwrap_or(usize::MAX);
                let held = store.held.get(key).into_iter().flatten();
                let piece = held.skip(count(first)).take(count(length));
                Ok(piece.copied().collect())
            })
        })
        .await
    }
}

#[cfg(test)]
mod tests;
