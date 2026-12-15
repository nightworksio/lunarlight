//! Sessions in a cookie: an opaque id in the browser, and the session kept
//! in the store.
//!
//! The cookie holds 256 random bits and nothing else, so there is nothing
//! in it to read or to forge, and a session is ended by removing it from
//! the store, which a signed cookie cannot be. The store keeps it under
//! the id's SHA-256, so a copy of the store names no session a browser
//! could present.
//!
//! A session is begun anew on every sign-in, with an id drawn then, and
//! the session the browser carried before is ended: an id somebody planted
//! in the browser before the person signed in, or one copied from it, is
//! not the one they are signed in under. Nothing presented is ever taken
//! as an id: one the store does not hold is refused, never begun.

use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use http::request::Parts;
use http::{Extensions, HeaderMap};
use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_http::SetCookie;
use lunarlight_json::New;
use lunarlight_moth::{Extract, Incoming, Response};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::Kv;
use lunarlight_token::Token;

use crate::cookie::{self, Jar, Presented};
use crate::kept::{self, Place, Record};
use crate::refused::{AuthRefusal, stored};

/// The session cookie's name unless the application names another: with
/// the `__Host-` prefix, which a browser takes only from this host, over
/// TLS, for the path `/`, so that no other host of the same site can set
/// it in the browser in its place.
pub const SESSION_COOKIE: &str = "__Host-session";

/// How long a session is kept unused unless the application says.
pub const IDLE: Duration = Duration::from_hours(2);

/// How long a session is kept from its sign-in, however much it is used,
/// unless the application says.
pub const ABSOLUTE: Duration = Duration::from_hours(24);

/// How often, at most, a session's last use is written: every request
/// that writes it is a write to the store, and a minute's error is nothing
/// to an idle time of hours. A session idle for less is written at half of
/// it.
const TOUCH: Duration = Duration::from_secs(60);

/// What setting a refusal of a session's names.
const WHAT: &str = "session's cookie";

/// What setting the refusal of a session nothing admitted names.
const UNADMITTED: &str = "admission of sessions";

/// How sessions are kept: the cookie that names one, how long one lasts
/// unused and at all, and where in the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sessions {
    jar: Jar,
    idle: Duration,
    absolute: Duration,
    place: Place,
}

impl Default for Sessions {
    fn default() -> Self {
        Self::new()
    }
}

impl Sessions {
    /// Sessions in the cookie [`SESSION_COOKIE`], `Secure`, `HttpOnly` and
    /// `SameSite=Lax`, kept [`IDLE`] unused and [`ABSOLUTE`] at most, below
    /// [`PREFIX`](crate::PREFIX) in the store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            jar: Jar::fixed(SESSION_COOKIE),
            idle: IDLE,
            absolute: ABSOLUTE,
            place: Place::new(crate::PREFIX, "session"),
        }
    }

    /// Sessions in the cookie `name`. A name without the `__Host-` prefix
    /// lets another host of the site set the cookie, so it is for an
    /// application that cannot be served from a host of its own.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Setting`] where `name` is not a token.
    pub fn cookie(self, name: &str) -> Result<Self, AuthRefusal> {
        Ok(Self {
            jar: Jar::named(name, WHAT)?,
            ..self
        })
    }

    /// Sessions whose cookie is `SameSite=Strict`: not sent on a link
    /// followed from another site, so a person who follows one arrives
    /// signed out. For an application that every page of which changes
    /// something.
    #[must_use]
    pub fn strict(self) -> Self {
        Self {
            jar: self.jar.strict(),
            ..self
        }
    }

    /// Sessions kept `idle` unused: a session not used for that long is
    /// ended when it is next presented.
    #[must_use]
    pub const fn idle(mut self, idle: Duration) -> Self {
        self.idle = idle;
        self
    }

    /// Sessions kept `absolute` at most from their sign-in, however much
    /// they are used, and the cookie kept by the browser as long.
    #[must_use]
    pub const fn absolute(mut self, absolute: Duration) -> Self {
        self.absolute = absolute;
        self
    }

    /// Sessions kept below `prefix` in the store, beside what else the
    /// application keeps there.
    #[must_use]
    pub fn prefix(self, prefix: &str) -> Self {
        Self {
            place: self.place.below(prefix),
            ..self
        }
    }

    /// The cookie's name.
    #[must_use]
    pub fn cookie_name(&self) -> &str {
        self.jar.name()
    }

    /// A session begun for `subject`, who just signed in: its id and its
    /// form's token drawn from `random`, kept in `kv`, and the cookie that
    /// carries its id. The session the request's `headers` carried before,
    /// where the store holds one, is ended, whoever it was of.
    ///
    /// The subject is the application's own id of whoever signed in, such
    /// as an account's number, and no secret.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Setting`] where `subject` is empty,
    /// [`AuthRefusal::Unrandom`] where no id could be drawn, and
    /// [`AuthRefusal::Store`] where the store did not answer.
    pub async fn start<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        headers: &HeaderMap,
        subject: &str,
    ) -> Result<Started, AuthRefusal>
    where
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        if subject.is_empty() {
            return Err(AuthRefusal::Setting {
                what: "session's subject",
            });
        }
        if let Presented::One(before) = self.jar.presented(headers) {
            kept::remove(kv, &self.place.key(before.expose())).await?;
        }
        let now = whole_second(clock.now());
        self.begun(kv, random, subject, (now, now)).await
    }

    /// The session the request's `headers` carry, where they carry its
    /// cookie: none where they carry none, as a request to a page anyone
    /// may see does.
    ///
    /// A session whose time is up, unused for longer than its idle time
    /// or older than its absolute lifetime, is ended as it is found. One
    /// that is used is written as used now, at most once a minute.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::NoSession`] where the cookie is there twice, or
    /// names no session the store holds; [`AuthRefusal::SessionIdle`] and
    /// [`AuthRefusal::SessionExpired`] where its time is up; and
    /// [`AuthRefusal::Store`] where the store did not answer.
    pub async fn load<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Option<Session>, AuthRefusal>
    where
        K: Kv + ?Sized,
        C: Clock + ?Sized,
    {
        let id = match self.jar.presented(headers) {
            Presented::Absent => return Ok(None),
            Presented::Many => return Err(AuthRefusal::NoSession),
            Presented::One(id) => id,
        };
        let key = self.place.key(id.expose());
        let stamped = kept::read(kv, &key).await?.ok_or(AuthRefusal::NoSession)?;
        let Some(found) = Kept::read(&stamped.value) else {
            kept::remove(kv, &key).await?;
            return Err(AuthRefusal::NoSession);
        };
        let now = whole_second(clock.now());
        if now >= found.created.saturating_add(whole_seconds(self.absolute)) {
            kept::remove(kv, &key).await?;
            return Err(AuthRefusal::SessionExpired);
        }
        if now >= found.seen.saturating_add(whole_seconds(self.idle)) {
            kept::remove(kv, &key).await?;
            return Err(AuthRefusal::SessionIdle);
        }
        let mut session = found.into_session(key);
        if now.saturating_sub(session.seen) >= whole_seconds(self.touch()) {
            let touched = Kept::of(&session, now).written();
            // A write lost to a request that wrote the session first loses
            // nothing: that one wrote it as used as late.
            let written = kv
                .set_if(
                    &session.key,
                    touched.into_bytes(),
                    Some(stamped.versionstamp),
                )
                .await
                .map_err(|error| stored(&error))?;
            if written.is_some() {
                session.seen = now;
            }
        }
        Ok(Some(session))
    }

    /// `session`, begun again under a new id, its form's token drawn anew,
    /// and the old id ended: for a session whose holder was just asked to
    /// prove themselves again, or whose rights changed, so that a copy of
    /// the cookie taken before is of no use. It keeps its subject and its
    /// sign-in's time, so its absolute lifetime is counted as it was.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Unrandom`] where no id could be drawn, and
    /// [`AuthRefusal::Store`] where the store did not answer.
    pub async fn rotate<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        session: &Session,
    ) -> Result<Started, AuthRefusal>
    where
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        kept::remove(kv, &session.key).await?;
        let now = whole_second(clock.now());
        self.begun(kv, random, &session.subject, (session.created, now))
            .await
    }

    /// `session` ended: no longer kept, and the cookie that takes its id
    /// away from the browser.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Store`] where the store did not answer.
    pub async fn end<K: Kv + ?Sized>(
        &self,
        kv: &K,
        session: &Session,
    ) -> Result<SetCookie, AuthRefusal> {
        kept::remove(kv, &session.key).await?;
        self.cleared()
    }

    /// The cookie that takes a session's id away from the browser: for the
    /// answer to a request whose session is no longer kept.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Setting`], which an empty value never is.
    pub fn cleared(&self) -> Result<SetCookie, AuthRefusal> {
        self.jar.cleared(WHAT)
    }

    /// The session the request of `request` carries put beside it, for the
    /// extractors a handler takes it by: its [`Session`], or the refusal
    /// of the cookie it carries, [`AuthRefusal::NoSession`] where it
    /// carries none. So a request that carries nothing beside it was never
    /// admitted, which is the application's setting and not the request's
    /// fault, and a page anyone may see is answered whatever its cookies.
    ///
    /// [`AppAuth::sessions`](crate::AppAuth::sessions) admits each request
    /// so before the application answers it: an extractor does not wait
    /// for the store.
    pub(crate) async fn admit<K, C>(&self, kv: &K, clock: &C, request: &mut Parts)
    where
        K: Kv + ?Sized,
        C: Clock + ?Sized,
    {
        let admitted = match self.load(kv, clock, &request.headers).await {
            Ok(None) => Err(AuthRefusal::NoSession),
            Ok(Some(session)) => Ok(session),
            Err(refused) => Err(refused),
        };
        request.extensions.insert(Admitted(admitted));
    }

    /// A session of `subject`, signed in to at `created` and used last at
    /// `now`, under an id drawn from `random`, and the cookie that carries
    /// it for as long as it is kept.
    async fn begun<K, R>(
        &self,
        kv: &K,
        random: &R,
        subject: &str,
        (created, now): (i64, i64),
    ) -> Result<Started, AuthRefusal>
    where
        K: Kv + ?Sized,
        R: Random + ?Sized,
    {
        let id = Token::random(random).map_err(|_| AuthRefusal::Unrandom)?;
        let csrf = Token::random(random).map_err(|_| AuthRefusal::Unrandom)?;
        let session = Session {
            key: self.place.key(id.expose()),
            subject: subject.to_owned(),
            csrf: Secret::new(csrf.expose().to_owned()),
            created,
            seen: now,
        };
        kept::put(kv, &session.key, Kept::of(&session, now).written()).await?;
        let (value, lasting) = (Secret::new(id.expose().to_owned()), self.left(created, now));
        let cookie = self.jar.issued(value, lasting, WHAT)?;
        Ok(Started { session, cookie })
    }

    /// How long a session begun at `created` is kept from `now`, at most.
    fn left(&self, created: i64, now: i64) -> Duration {
        let end = created.saturating_add(whole_seconds(self.absolute));
        Duration::from_secs(u64::try_from(end.saturating_sub(now)).unwrap_or_default())
    }

    /// How long a session goes unused before its use is written again.
    fn touch(&self) -> Duration {
        TOUCH.min(self.idle.checked_div(2).unwrap_or_default())
    }
}

/// A session a request carries, as the store keeps it: whose it is, its
/// form's token, and when it was begun and last used.
///
/// Its `Debug` shows its subject and its times, which are the
/// application's ids and no secret, and neither its key nor its token.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    key: Vec<String>,
    subject: String,
    csrf: Secret<String>,
    created: i64,
    seen: i64,
}

impl Session {
    /// Whose it is: the application's id of whoever signed in.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// The token its forms carry, which a request that says nothing of
    /// where it was sent from has to carry back: written into a form's
    /// hidden field, or a header a page's script sends.
    #[must_use]
    pub const fn csrf(&self) -> &Secret<String> {
        &self.csrf
    }

    /// When it was begun, at sign-in, in seconds since 1970.
    #[must_use]
    pub const fn created(&self) -> i64 {
        self.created
    }

    /// When it was last written as used, in seconds since 1970.
    #[must_use]
    pub const fn seen(&self) -> i64 {
        self.seen
    }

    /// The session admitted beside a request whose `extensions` are
    /// these: for a connection a host holds past the router, whose request
    /// the application admitted as it admits any.
    ///
    /// # Errors
    ///
    /// The refusal of the cookie the request carried, or of its having
    /// none; and [`AuthRefusal::Setting`] where nothing admitted it, as
    /// for an application that admits no session.
    pub fn admitted(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        match extensions.get::<Admitted>() {
            Some(Admitted(found)) => found.clone(),
            None => Err(AuthRefusal::Setting { what: UNADMITTED }),
        }
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("subject", &self.subject)
            .field("created", &self.created)
            .field("seen", &self.seen)
            .finish_non_exhaustive()
    }
}

/// A session just begun: the session, and the cookie the answer sets.
///
/// Its `Debug` shows the session as it shows itself, and the cookie
/// redacted.
#[derive(Clone)]
pub struct Started {
    session: Session,
    cookie: SetCookie,
}

impl Started {
    /// The session.
    #[must_use]
    pub const fn session(&self) -> &Session {
        &self.session
    }

    /// The cookie that carries its id, which the answer to the sign-in
    /// sets.
    #[must_use]
    pub const fn cookie(&self) -> &SetCookie {
        &self.cookie
    }

    /// `response`, setting the cookie.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Setting`], which no cookie this crate makes is.
    pub fn set(&self, response: &mut Response) -> Result<(), AuthRefusal> {
        cookie::set(response, &self.cookie, WHAT)
    }
}

impl fmt::Debug for Started {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Started")
            .field("session", &self.session)
            .field("cookie", &self.cookie)
            .finish_non_exhaustive()
    }
}

/// What a request's session's cookie was found to name, put beside the
/// request by its admission.
#[derive(Debug, Clone)]
pub(crate) struct Admitted(pub(crate) Result<Session, AuthRefusal>);

/// A handler takes the session its request carries as an argument; a
/// request that carries none, or one whose cookie was refused, is answered
/// with the refusal in the handler's place, as one of an application that
/// admits no session is.
impl<C> Extract<C> for Session {
    type Refused = AuthRefusal;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, AuthRefusal> {
        Self::admitted(incoming.extensions())
    }
}

/// The session a request carries, where it carries one the store holds:
/// for a page anyone may see, which shows more to whoever is signed in. A
/// cookie that names no session is no session here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaybeSession(pub Option<Session>);

impl<C> Extract<C> for MaybeSession {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Self(match incoming.extensions().get::<Admitted>() {
            Some(Admitted(Ok(session))) => Some(session.clone()),
            Some(Admitted(Err(_))) | None => None,
        }))
    }
}

/// A session as the store keeps it.
struct Kept {
    subject: String,
    csrf: Secret<String>,
    created: i64,
    seen: i64,
}

impl Kept {
    /// `session`, as used last at `seen`.
    fn of(session: &Session, seen: i64) -> Self {
        Self {
            subject: session.subject.clone(),
            csrf: session.csrf.clone(),
            created: session.created,
            seen,
        }
    }

    /// The session `value` keeps, where it keeps one.
    fn read(value: &[u8]) -> Option<Self> {
        let record = Record::read(std::str::from_utf8(value).ok()?)?;
        Some(Self {
            subject: record.text("subject")?.to_owned(),
            csrf: Secret::new(record.text("csrf")?.to_owned()),
            created: record.number("created")?,
            seen: record.number("seen")?,
        })
    }

    /// It, as the store keeps it.
    fn written(&self) -> String {
        let (created, seen) = (self.created.to_string(), self.seen.to_string());
        New::Object(vec![
            ("subject", New::String(&self.subject)),
            ("csrf", New::String(self.csrf.expose())),
            ("created", New::Number(&created)),
            ("seen", New::Number(&seen)),
        ])
        .compact()
    }

    /// The session it keeps at `key`.
    fn into_session(self, key: Vec<String>) -> Session {
        Session {
            key,
            subject: self.subject,
            csrf: self.csrf,
            created: self.created,
            seen: self.seen,
        }
    }
}

#[cfg(test)]
mod tests;
