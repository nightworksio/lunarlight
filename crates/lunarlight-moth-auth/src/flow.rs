//! What a sign-in or a ceremony keeps while the browser is away, bound to
//! the browser that began it.
//!
//! A sign-in by a provider, a device's sign-in and a passkey ceremony each
//! hand the browser something and wait for it to come back: the state and
//! the PKCE verifier, the device code, the challenge. Each is kept here, in
//! the store and never in the browser, under a random token that a cookie
//! of its own carries. So what comes back is taken only from the browser
//! that began it, which keeps another person's sign-in from being finished
//! in it, and is taken once: a second answer finds nothing.

use std::time::Duration;

use http::HeaderMap;
use lunarlight_clock::Clock;
use lunarlight_http::SetCookie;
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::{Kv, Versionstamp};

use crate::cookie::{Jar, Presented};
use crate::kept;
use crate::link::Link;
use crate::refused::{AuthRefusal, stored};

/// How long a sign-in or a ceremony lasts unless the application says:
/// long enough to type a password and answer a second factor at the
/// provider, and short enough that a flow left open is soon of no use.
pub const FLOW_LASTS: Duration = Duration::from_mins(10);

/// One kind of flow: the cookie that names it in the browser, and the
/// token the cookie carries, which says how long it lasts and where it
/// is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Flow {
    jar: Jar,
    link: Link,
}

/// A flow read back and left in place, to be written again or taken: a
/// device's sign-in, which the browser asks about until the person has
/// answered. Its `Debug` shows its record redacted.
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
    /// The flow whose cookie is `cookie`, kept as `kind` below `auth`,
    /// lasting [`FLOW_LASTS`].
    pub(crate) fn new(cookie: &'static str, kind: &'static str) -> Self {
        let link = Link::new(kind, FLOW_LASTS);
        Self {
            jar: Jar::fixed(cookie),
            link: link.refusing(AuthRefusal::NoFlow, AuthRefusal::FlowExpired),
        }
    }

    /// It, named in the browser by the cookie `name`.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Setting`] of the flow's cookie where `name` is no
    /// token.
    pub(crate) fn cookie(self, name: &str) -> Result<Self, AuthRefusal> {
        Ok(Self {
            jar: Jar::named(name, "flow's cookie")?,
            ..self
        })
    }

    /// It, lasting `lasts`.
    pub(crate) fn lasts(self, lasts: Duration) -> Self {
        Self {
            link: self.link.lasting(lasts),
            ..self
        }
    }

    /// It, kept below `prefix`.
    pub(crate) fn prefix(self, prefix: &str) -> Self {
        Self {
            link: self.link.prefix(prefix),
            ..self
        }
    }

    /// A flow begun: `members` kept with the second it ends at, `lasts`
    /// from now, or the flow's own lifetime where `lasts` is none, under a
    /// token drawn from `random`; and the cookie that names it in the
    /// browser.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Unrandom`] where no token could be drawn, and
    /// [`AuthRefusal::Store`] where the store did not answer.
    pub(crate) async fn begin<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        members: Vec<(&str, New<'_>)>,
        lasts: Option<Duration>,
    ) -> Result<SetCookie, AuthRefusal>
    where
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let lasts = lasts.unwrap_or(self.link.lasts());
        let issued = self.link.issue_for(kv, random, clock, members, lasts);
        let id = issued.await?;
        self.jar
            .issued(Secret::new(id.expose().to_owned()), lasts, "flow's cookie")
    }

    /// The flow the browser's `headers` name, taken: its record, which is
    /// then no longer kept, so that it is answered once.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::NoFlow`] where the headers name none, or one that is
    /// not kept, taken already among them; [`AuthRefusal::FlowExpired`]
    /// where its time is up; and [`AuthRefusal::Store`] where the store did
    /// not answer.
    pub(crate) async fn take<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Secret<String>, AuthRefusal>
    where
        K: Kv + ?Sized,
        C: Clock + ?Sized,
    {
        let key = self.named(headers)?;
        self.link.take_at(kv, clock, &key).await
    }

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
    ) -> Result<Held, AuthRefusal>
    where
        K: Kv + ?Sized,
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
    /// [`AuthRefusal::NoFlow`] where what was read holds no end, and
    /// [`AuthRefusal::Store`] where the store did not answer.
    pub(crate) async fn rewrite<K: Kv + ?Sized>(
        kv: &K,
        held: Held,
        members: Vec<(&str, New<'_>)>,
    ) -> Result<Option<Held>, AuthRefusal> {
        let expires = Link::ends(held.record()).ok_or(AuthRefusal::NoFlow)?;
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
    /// [`AuthRefusal::NoFlow`] where another request wrote it or took it
    /// since it was read, and [`AuthRefusal::Store`] where the store did
    /// not answer.
    pub(crate) async fn end<K: Kv + ?Sized>(kv: &K, held: &Held) -> Result<(), AuthRefusal> {
        let removed = kv
            .delete_if(&held.key, held.stamp.clone())
            .await
            .map_err(|error| stored(&error))?;
        if removed {
            Ok(())
        } else {
            Err(AuthRefusal::NoFlow)
        }
    }

    /// The cookie that takes the flow's name away from the browser, once
    /// it is answered.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Setting`], which an empty value never is.
    pub(crate) fn cleared(&self) -> Result<SetCookie, AuthRefusal> {
        self.jar.cleared("flow's cookie")
    }

    /// The key of the flow `headers` name by its cookie.
    fn named(&self, headers: &HeaderMap) -> Result<Vec<String>, AuthRefusal> {
        match self.jar.presented(headers) {
            Presented::One(id) => Ok(self.link.key(id.expose())),
            Presented::Absent | Presented::Many => Err(AuthRefusal::NoFlow),
        }
    }
}

#[cfg(test)]
mod tests;
