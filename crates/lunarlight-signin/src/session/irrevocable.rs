//! Sessions their cookie alone holds, for an application whose store
//! promises no current read, or that has none.
//!
//! A session in a store is ended by a write that the next request reads. A
//! store that answers what was there before that write lets whoever signed
//! out in still, for as long as it lags, and [`Sessions`] asks for none such.
//! A cookie that holds the session itself asks no store anything, and has
//! nothing that could be written to end it. So the type says so where it is
//! named, and a session of it lasts for a time that is chosen for that.
//!
//! [`Sessions`]: crate::Sessions

use std::time::Duration;

use http::HeaderMap;
use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_crypto::Sealer;
use lunarlight_http::SetCookie;
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_session::FormToken;

use super::{SESSION_COOKIE, SUBJECT, Session, Started, WHAT};
use crate::cookie::{Jar, Presented};
use crate::kept::Record;
use crate::refused::SignInRefusal;
use crate::sealed::{CookieKeys, Seal};

/// How long a session its cookie alone holds lasts unless the application
/// says: a copy of its cookie signs in as long, whatever its holder does.
pub const IRREVOCABLE_LASTS: Duration = Duration::from_hours(1);

/// The longest a session its cookie alone holds lasts.
pub const MOST_IRREVOCABLE_LASTS: Duration = Duration::from_hours(24);

/// What a session is sealed for: no other value sealed under the key opens as
/// one.
const PURPOSE: &str = "lunarlight-signin.cookie-session.v1";

/// What setting the refusal of a time no such session lasts names.
const LASTS: &str = "time a session its cookie alone holds lasts";

/// How many seconds after a request a session may say it was begun: what the
/// clocks of two instances differ by. One that says more was begun by a clock
/// that was wrong, and would last for longer than it was to.
const AHEAD: i64 = 60;

/// Sessions held by their cookie alone, sealed under the application's key:
/// for an application that has no store that is
/// [`Current`](lunarlight_store::Current), where
/// [`Sessions`](crate::Sessions) cannot be used.
///
/// **No session of it can be ended before its time is up.** Nothing here
/// signs a person out of a cookie somebody copied, ends the others of one
/// account, or ends any as a password is reset:
///
/// - [`cleared`](Self::cleared) takes the cookie away from the browser that
///   asks, and a copy of it stays good;
/// - replacing the key with none named as the one before
///   ([`CookieKeys::sealed_before`]) ends every session of everybody;
/// - what else ends one is its time, [`IRREVOCABLE_LASTS`] unless
///   [`lasts`](Self::lasts) says, counted from its sign-in. There is no idle
///   time, as nobody knows of the last use.
///
/// It asks for no second factor, as it knows no account: whoever begins a
/// session by [`start`](Self::start) has judged everything of its subject.
/// What the store's sessions are begun again for, a change of what an account
/// is proven by, is refused for one of these.
///
/// ```
/// use http::{HeaderMap, HeaderValue};
/// use lunarlight_crypto::SharedKey;
/// use lunarlight_crypto_rustcrypto::RustCrypto;
/// use lunarlight_secret::Secret;
/// use lunarlight_signin::{CookieKeys, IrrevocableSessions};
/// use lunarlight_testkit::{StoppedClock, FakeRandom, answered};
///
/// let key = SharedKey::new(Secret::named("COOKIE_KEY", vec![7; 32]))?;
/// let sessions = IrrevocableSessions::new(CookieKeys::new(key)?);
/// let (random, clock) = (FakeRandom::seeded(7), StoppedClock::default());
/// let sealer = RustCrypto::new(FakeRandom::seeded(8));
///
/// // Once whoever signs in has proved who they are, their cookie holds it.
/// let may_read = Secret::new("notes,tasks".to_owned());
/// let begun = sessions.start(&sealer, &random, &clock, "ada", Some(&may_read));
/// let started = answered(begun)??;
///
/// // The browser's next request carries it back, and no store is asked.
/// let cookie = started.cookie();
/// let pair = format!("{}={}", cookie.name(), cookie.value().expose());
/// let mut headers = HeaderMap::new();
/// headers.insert("cookie", HeaderValue::from_str(&pair)?);
/// let session = answered(sessions.load(&sealer, &clock, &headers))??;
/// let session = session.ok_or("a session is held")?;
/// assert_eq!(session.subject(), "ada");
/// assert_eq!(session.holds(), Some(&may_read));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct IrrevocableSessions {
    jar: Jar,
    keys: CookieKeys,
    lasts: Duration,
}

impl IrrevocableSessions {
    /// Sessions sealed under `keys` in the cookie [`SESSION_COOKIE`],
    /// `Secure`, `HttpOnly` and `SameSite=Lax`, lasting
    /// [`IRREVOCABLE_LASTS`].
    #[must_use]
    pub fn new(keys: CookieKeys) -> Self {
        Self {
            jar: Jar::fixed(SESSION_COOKIE),
            keys,
            lasts: IRREVOCABLE_LASTS,
        }
    }

    /// Sessions in the cookie `name`, which one sealed for another name does
    /// not open as. A name without the `__Host-` prefix lets another host of
    /// the site set the cookie, as
    /// [`Sessions::cookie`](crate::Sessions::cookie) says.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `name` is not a token.
    pub fn cookie(self, name: &str) -> Result<Self, SignInRefusal> {
        Ok(Self {
            jar: Jar::named(name, WHAT)?,
            ..self
        })
    }

    /// Sessions whose cookie is `SameSite=Strict`, as
    /// [`Sessions::strict`](crate::Sessions::strict) says.
    #[must_use]
    pub fn strict(self) -> Self {
        Self {
            jar: self.jar.strict(),
            ..self
        }
    }

    /// Sessions lasting `lasts` from their sign-in: how long a cookie that
    /// was copied, or whose holder signed out, signs in still. A session
    /// ends at the time it was begun for, or at this one where that is
    /// sooner, so a shorter time ends those begun before it too.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where it is under a second or more than
    /// [`MOST_IRREVOCABLE_LASTS`].
    pub fn lasts(self, lasts: Duration) -> Result<Self, SignInRefusal> {
        if whole_seconds(lasts) < 1 || lasts > MOST_IRREVOCABLE_LASTS {
            return Err(SignInRefusal::Setting { what: LASTS });
        }
        Ok(Self { lasts, ..self })
    }

    /// The cookie's name.
    #[must_use]
    pub fn cookie_name(&self) -> &str {
        self.jar.name()
    }

    /// A session begun for `subject`, who proved who they are: sealed through
    /// `sealer` into the cookie the answer sets, with a form's token drawn
    /// from `random`. A cookie the browser carried before gives way to it.
    ///
    /// The subject is the application's own id of whoever signs in. `holding`
    /// is what else the application has to know of them at each request, such
    /// as what they may see, as it was at their sign-in; whoever holds the
    /// cookie cannot read it. It counts for the length of the cookie, which a
    /// browser keeps up to 4,096 bytes: some 2,700 are left for it.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `subject` is empty,
    /// [`SignInRefusal::Unrandom`] where nothing could be drawn or sealed, and
    /// [`SignInRefusal::Overfull`] where the cookie would be longer than a
    /// browser keeps.
    pub async fn start<S, R, C>(
        &self,
        sealer: &S,
        random: &R,
        clock: &C,
        subject: &str,
        holding: Option<&Secret<String>>,
    ) -> Result<Started, SignInRefusal>
    where
        S: Sealer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        if subject.is_empty() {
            return Err(SignInRefusal::Setting { what: SUBJECT });
        }
        let created = whole_second(clock.now());
        let session = Session {
            key: Vec::new(),
            subject: subject.to_owned(),
            csrf: FormToken::draw(random).map_err(|_| SignInRefusal::Unrandom)?,
            epoch: 0,
            created,
            seen: created,
            holds: holding.cloned(),
        };
        let record = self.record(&session);
        let seal = self.seal();
        let cookie = seal.cookie(sealer, &self.jar, &record, self.lasts);
        let cookie = cookie.await?;
        Ok(Started { session, cookie })
    }

    /// The session the request's `headers` carry, where they carry its
    /// cookie: none where they carry none, as a request to a page anyone may
    /// see does.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoSession`] where the cookie is there twice, or was
    /// not sealed for this under any of the application's keys; and
    /// [`SignInRefusal::SessionExpired`] where its time is up.
    pub async fn load<S, C>(
        &self,
        sealer: &S,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Option<Session>, SignInRefusal>
    where
        S: Sealer + ?Sized,
        C: Clock + ?Sized,
    {
        let presented = match self.jar.presented(headers) {
            Presented::Absent => return Ok(None),
            Presented::Many => return Err(SignInRefusal::NoSession),
            Presented::One(value) => value,
        };
        let record = self.seal().opened(sealer, &presented).await;
        let (session, expires) = record
            .and_then(|record| read(&record))
            .ok_or(SignInRefusal::NoSession)?;
        let now = whole_second(clock.now());
        if session.created > now.saturating_add(AHEAD) {
            return Err(SignInRefusal::NoSession);
        }
        if now >= expires.min(self.ends(session.created)) {
            return Err(SignInRefusal::SessionExpired);
        }
        Ok(Some(session))
    }

    /// The cookie that takes a session's away from the browser, for the route
    /// that signs a person out of it.
    ///
    /// It ends no session: a copy of the cookie that was taken signs in still
    /// until its time is up.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`], which an empty value never is.
    pub fn cleared(&self) -> Result<SetCookie, SignInRefusal> {
        self.jar.cleared(WHAT)
    }

    /// The second a session begun at `created` ends at.
    fn ends(&self, created: i64) -> i64 {
        created.saturating_add(whole_seconds(self.lasts))
    }

    /// How its cookies are sealed: bound to the cookie's name, so that of two
    /// kinds of session under one key neither is taken for the other.
    fn seal(&self) -> Seal<'_> {
        Seal {
            keys: &self.keys,
            purpose: PURPOSE,
            bound: self.jar.name().to_owned(),
            what: WHAT,
        }
    }

    /// `session` as its cookie holds it.
    fn record(&self, session: &Session) -> Secret<String> {
        let created = session.created.to_string();
        let expires = self.ends(session.created).to_string();
        let mut members = vec![
            ("subject", New::String(&session.subject)),
            ("csrf", New::String(session.csrf.expose())),
            ("created", New::Number(&created)),
            ("expires", New::Number(&expires)),
        ];
        if let Some(holds) = &session.holds {
            members.push(("holds", New::String(holds.expose())));
        }
        Secret::new(New::Object(members).compact())
    }
}

/// The session `record` holds, and the second it was begun to end at.
fn read(record: &Secret<String>) -> Option<(Session, i64)> {
    let record = Record::read(record.expose())?;
    let created = record.number("created")?;
    let session = Session {
        key: Vec::new(),
        subject: record.text("subject")?.to_owned(),
        csrf: FormToken::kept(record.text("csrf")?.to_owned()),
        epoch: 0,
        created,
        seen: created,
        holds: record
            .text("holds")
            .map(|holds| Secret::new(holds.to_owned())),
    };
    Some((session, record.number("expires")?))
}

#[cfg(test)]
mod tests;
