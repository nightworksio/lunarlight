//! A flow read more than once before it is answered, as a device's
//! sign-in and a half sign-in are: held, written again, and taken at its
//! end.

use http::HeaderMap;
use lunarlight_clock::Clock;
#[cfg(feature = "oauth")]
use lunarlight_json::New;
use lunarlight_secret::Secret;
use lunarlight_store::{Current, Kv, Versionstamp};

use super::Flow;
use crate::kept;
#[cfg(feature = "oauth")]
use crate::link::Link;
use crate::refused::{SignInRefusal, stored};

/// A flow read back and left in place, to be written again or taken: a
/// device's sign-in, which the browser asks about until the person has
/// answered, and a half sign-in, which stands while a wrong code is typed
/// again. Its `Debug` shows its record redacted.
#[derive(Debug)]
pub(crate) struct Held {
    key: Vec<String>,
    stamp: Versionstamp,
    record: Secret<String>,
}

impl Held {
    /// The record, as JSON.
    pub(crate) fn record(&self) -> &str {
        self.record.expose()
    }
}

impl Flow {
    /// The flow the browser's `headers` name, read and left in place.
    ///
    /// # Errors
    ///
    /// As [`take`](Self::take) says. A flow whose time is up is no longer
    /// kept once it is read.
    pub(crate) async fn hold<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Held, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let key = self.named(headers)?;
        let read = kept::read(kv, &key).await?;
        let stamped = read.ok_or_else(|| self.link.missing())?;
        let record = self.link.read(stamped.value)?;
        if let Err(refused) = self.link.standing(record.expose(), clock) {
            kept::remove(kv, &key).await?;
            return Err(refused);
        }
        Ok(Held {
            key,
            stamp: stamped.versionstamp,
            record,
        })
    }

    /// `held`, written again with `members` in place of what it held, its
    /// end kept as it was, and held again as it was written; nothing where
    /// another request wrote it or took it since it was read.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFlow`] where what was read holds no end, and
    /// [`SignInRefusal::Store`] where the store did not answer.
    #[cfg(feature = "oauth")]
    pub(crate) async fn rewrite<K: Kv + Current + ?Sized>(
        kv: &K,
        held: Held,
        members: Vec<(&str, New<'_>)>,
    ) -> Result<Option<Held>, SignInRefusal> {
        let expires = Link::ends(held.record()).ok_or(SignInRefusal::NoFlow)?;
        let record = Link::ending(members, expires);
        let written = kv
            .set_if(&held.key, record.clone().into_bytes(), Some(held.stamp))
            .await
            .map_err(|error| stored(&error))?;
        Ok(written.map(|stamp| Held {
            key: held.key,
            stamp,
            record: Secret::new(record),
        }))
    }

    /// `held`, taken: no longer kept, so that it is answered once.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFlow`] where another request wrote it or took it
    /// since it was read, and [`SignInRefusal::Store`] where the store did
    /// not answer.
    pub(crate) async fn end<K: Kv + Current + ?Sized>(
        kv: &K,
        held: &Held,
    ) -> Result<(), SignInRefusal> {
        let removed = kv
            .delete_if(&held.key, held.stamp.clone())
            .await
            .map_err(|error| stored(&error))?;
        if removed {
            Ok(())
        } else {
            Err(SignInRefusal::NoFlow)
        }
    }
}
