//! A session begun for a test, which the test's requests are made with.

use std::fmt;

use http::header::COOKIE;
use http::{HeaderMap, HeaderValue};
use lunarlight_clock::Clock;
use lunarlight_moth::Actor;
use lunarlight_rand::Random;
use lunarlight_signin::{Session, Sessions, SignInRefusal, Started};
use lunarlight_store::{Current, Kv};

/// A session begun for a test, so that the test's requests are made as
/// whoever it is of: an [`Actor`] for the core's `TestRequest::acting`,
/// which puts the session's cookie on a request.
///
/// It is a session as any other, begun in the store the application
/// admits sessions from, so a request made with it passes the
/// application's own admission and guards as a browser's would, and the
/// test proves them too. Nothing is put beside the request in their
/// place.
///
/// It is begun under its subject's epoch as the store holds it, so
/// [`Sessions::end_all`] ends it with the subject's other sessions, and a
/// test of a password reset finds it ended.
///
/// It comes with the `testing` feature, which is off by default: a crate
/// takes it among its dev-dependencies, and no build that ships has it.
///
/// ```
/// use lunarlight_moth::{App, TestHost};
/// use lunarlight_moth_auth::{AppAuth, Session, TestSession};
/// use lunarlight_signin::Sessions;
/// use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};
/// use std::sync::Arc;
///
/// async fn me(session: Session) -> String {
///     session.subject().to_owned()
/// }
///
/// let (kv, clock) = (Arc::new(FakeKv::default()), StoppedClock::default());
/// let app = App::new(())
///     .sessions(Sessions::new(), Arc::clone(&kv), clock.clone())?
///     .get("/me", me)?;
/// let host = answered(TestHost::start(app))??;
///
/// let (sessions, random) = (Sessions::new(), FakeRandom::seeded(7));
/// let begun = TestSession::start(&sessions, &kv, &random, &clock, "account-7");
/// let account = answered(begun)??;
/// host.get("/me").acting(&account).answer()?.status(200)?.text("account-7")?;
/// host.get("/me").answer()?.status(401)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct TestSession(Started);

impl TestSession {
    /// A session begun for `subject` as `sessions` begins one: its id
    /// drawn from `random`, kept in `kv` at the time `clock` reads.
    ///
    /// `sessions` is set as the application's are, and `kv` is the store
    /// the application admits sessions from, or the application holds no
    /// such session.
    ///
    /// # Errors
    ///
    /// As [`Sessions::proving`] and [`Sessions::start`].
    pub async fn start<K, R, C>(
        sessions: &Sessions,
        kv: &K,
        random: &R,
        clock: &C,
        subject: &str,
    ) -> Result<Self, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let browser = HeaderMap::new();
        let proven = sessions.proving(kv, subject).await?.held();
        let started = sessions.start(kv, random, clock, &browser, &proven).await?;
        Ok(Self(started))
    }

    /// The session: whose it is, and the token its forms carry, which a
    /// request that changes something sends back.
    #[must_use]
    pub const fn session(&self) -> &Session {
        self.0.session()
    }
}

/// A session the test began itself, such as one its cookie alone holds, which
/// `IrrevocableSessions::start` answers.
impl From<Started> for TestSession {
    fn from(started: Started) -> Self {
        Self(started)
    }
}

/// The session's cookie, as a browser carries it back beside what cookies
/// the request has.
impl Actor for TestSession {
    fn signs(&self, headers: &mut HeaderMap) {
        let cookie = self.0.cookie();
        let pair = format!("{}={}", cookie.name(), cookie.value().expose());
        // A cookie this crate makes is one a header holds as it is.
        if let Ok(mut pair) = HeaderValue::from_str(&pair) {
            pair.set_sensitive(true);
            headers.append(COOKIE, pair);
        }
    }
}

/// The session as it shows itself, and nothing of its cookie.
impl fmt::Debug for TestSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TestSession")
            .field(self.0.session())
            .finish()
    }
}

#[cfg(test)]
mod tests;
