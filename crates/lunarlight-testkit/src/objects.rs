//! A store of whole objects by key, in memory.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_files::{Objects, ObjectsError};

use crate::awaited::awaited;
use crate::held::Held;

/// An [`Objects`] in memory: a bucket, for the test of what keeps its
/// state in one, with no S3 or R2 under it. Files kept in it through
/// `lunarlight_files::ObjectFiles` pass
/// [`files_conformance`](crate::conformance::files_conformance) as files
/// kept in a real bucket do.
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
///
/// It tells time by its puts: the first object put was put one second
/// after 1970, the next two, so a test knows which of two was put later
/// with no clock.
///
/// A store refuses what is asked of it for reasons of its own, an absent
/// bucket or a role that may not, so a test that needs a refusal asks for
/// it with [`FakeObjects::fail_next`].
///
/// It keeps the key of every call that was waited for, in order, whatever
/// it answered: what a test asks to see which keys a reader looked at.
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
}

/// Its objects, and when each was put.
#[derive(Default)]
struct Store {
    held: BTreeMap<String, Vec<u8>>,
    /// When each object was put, in puts since the first.
    put: BTreeMap<String, u64>,
    /// How many objects it was asked to put.
    puts: u64,
}

impl Store {
    /// Puts `contents` at `key`, in place of any object there.
    fn put(&mut self, key: &str, contents: Vec<u8>) {
        // No test makes `u64::MAX` puts; past it, the count stays there.
        self.puts = self.puts.saturating_add(1);
        self.put.insert(key.to_owned(), self.puts);
        self.held.insert(key.to_owned(), contents);
    }
}

impl FakeObjects {
    /// An empty bucket.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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

    async fn modified(&self, key: &str) -> Result<Option<SystemTime>, ObjectsError> {
        awaited(|| {
            self.answer(key, |store| {
                let put = store.put.get(key).copied();
                // A count of puts is seconds no clock runs out of.
                Ok(put.and_then(|put| UNIX_EPOCH.checked_add(Duration::from_secs(put))))
            })
        })
        .await
    }
}

#[cfg(test)]
mod tests;
