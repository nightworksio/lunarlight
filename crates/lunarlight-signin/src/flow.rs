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
use lunarlight_store::{Current, Kv};

use crate::cookie::{Jar, Presented};
use crate::link::Link;
use crate::refused::SignInRefusal;

#[cfg(feature = "oauth")]
mod carried;
mod held;

pub(crate) use held::Held;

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

impl Flow {
    /// The flow whose cookie is `cookie`, kept as `kind` below `auth`,
    /// lasting [`FLOW_LASTS`].
    pub(crate) fn new(cookie: &'static str, kind: &'static str) -> Self {
        let link = Link::new(kind, FLOW_LASTS);
        Self {
            jar: Jar::fixed(cookie),
            link: link.refusing(SignInRefusal::NoFlow, SignInRefusal::FlowExpired),
        }
    }

    /// It, named in the browser by the cookie `name`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] of the flow's cookie where `name` is no
    /// token.
    pub(crate) fn cookie(self, name: &str) -> Result<Self, SignInRefusal> {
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
    /// [`SignInRefusal::Unrandom`] where no token could be drawn, and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub(crate) async fn begin<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        members: Vec<(&str, New<'_>)>,
        lasts: Option<Duration>,
    ) -> Result<SetCookie, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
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
    /// [`SignInRefusal::NoFlow`] where the headers name none, or one that is
    /// not kept, taken already among them; [`SignInRefusal::FlowExpired`]
    /// where its time is up; and [`SignInRefusal::Store`] where the store did
    /// not answer.
    #[cfg(any(feature = "oauth", feature = "passkey"))]
    pub(crate) async fn take<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Secret<String>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let key = self.named(headers)?;
        self.link.take_at(kv, clock, &key).await
    }

    /// The cookie that takes the flow's name away from the browser, once
    /// it is answered.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`], which an empty value never is.
    pub(crate) fn cleared(&self) -> Result<SetCookie, SignInRefusal> {
        self.jar.cleared("flow's cookie")
    }

    /// The key of the flow `headers` name by its cookie.
    fn named(&self, headers: &HeaderMap) -> Result<Vec<String>, SignInRefusal> {
        match self.jar.presented(headers) {
            Presented::One(id) => Ok(self.link.key(id.expose())),
            Presented::Absent | Presented::Many => Err(SignInRefusal::NoFlow),
        }
    }
}

#[cfg(test)]
mod tests;
