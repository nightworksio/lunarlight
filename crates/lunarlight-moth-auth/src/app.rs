//! What an application gains with this crate: each request's bearer token
//! and session found before its route's handler runs, and what a sign-in
//! sends sent once it was answered.
//!
//! An extractor reads what a request holds and does not wait, so a token's
//! signature and a session in the store are checked first, by an admission
//! the application takes through the core's `App::admitting`. Each host
//! hands every request to the application, so each admits alike.

#[cfg(feature = "schedule")]
use std::sync::Arc;

use http::request::Parts;
use lunarlight_clock::Clock;
use lunarlight_crypto::{DynSealer, DynVerifier, Sealer, Verifier};
#[cfg(feature = "schedule")]
use lunarlight_moth::JobError;
#[cfg(feature = "oauth")]
use lunarlight_moth::RouteError;
use lunarlight_moth::{Admission, App, Hold, mark_admitted};
use lunarlight_said::Message;
#[cfg(feature = "schedule")]
use lunarlight_schedule::Schedule;
#[cfg(feature = "access-key")]
use lunarlight_signin::AccessKeys;
use lunarlight_signin::{Bearers, IrrevocableSessions, Outbox, Sessions, SignInRefusal};
#[cfg(feature = "schedule")]
use lunarlight_store::PageSize;
use lunarlight_store::{Current, CurrentKv, Kv};

#[cfg(feature = "oauth")]
use crate::access::ApiAccess;
#[cfg(feature = "access-key")]
use crate::access_key::KeyAdmission;
use crate::bearer::Carried;
use crate::messages;
use crate::outbox::Posting;
use crate::session::Admitted;

/// The name of the job [`AppAuth::sweep_sign_ins`] adds.
#[cfg(feature = "schedule")]
pub const SWEEP_JOB: &str = "sign-in-sweep";

/// What an application gains with this crate: the bearer token and the
/// session each request it routes carries, checked before its handler
/// runs, for the [`Bearer`](crate::Bearer), [`Session`](crate::Session),
/// [`MaybeSession`](crate::MaybeSession) and
/// [`SameOrigin`](crate::SameOrigin) a handler takes.
///
/// An application admits bearer tokens one way and sessions one way: a
/// second call of either is refused, an [`AdmitError`], since it would put
/// tokens that outlive a reset, or sessions nobody can end, in place of
/// those the first call said. An application one of whose
/// routes takes a [`Bearer`](crate::Bearer) or a
/// [`Session`](crate::Session) and that admits none does not start, since
/// nothing could ever let a request past the route: its start names the
/// route, what it takes and which of these gives it.
///
/// ```
/// use std::sync::Arc;
/// use std::time::Duration;
///
/// use lunarlight_crypto::SharedKey;
/// use lunarlight_crypto_rustcrypto::RustCrypto;
/// use lunarlight_moth::App;
/// use lunarlight_moth_auth::{AppAuth, Bearer};
/// use lunarlight_rand::Undrawn;
/// use lunarlight_secret::Secret;
/// use lunarlight_signin::{Bearers, Sessions};
/// use lunarlight_testkit::{FakeKv, StoppedClock};
/// use lunarlight_token::Keys;
///
/// let key = SharedKey::new(Secret::named("API_KEY", vec![7; 32]))?;
/// let (kv, clock) = (Arc::new(FakeKv::default()), StoppedClock::default());
/// let sessions = Sessions::new().idle(Duration::from_mins(10));
/// let app = App::new(())
///     .bearers(
///         Bearers::new(Keys::new().hmac("api-1", key)?, "api"),
///         RustCrypto::new(Undrawn),
///         clock.clone(),
///         sessions.clone(),
///         Arc::clone(&kv),
///     )?
///     .sessions(sessions, kv, clock)?
///     .get("/me", |bearer: Bearer| async move {
///         bearer.subject().unwrap_or_default().to_owned()
///     })?;
/// # drop(app);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait AppAuth: Sized {
    /// The application, checking the bearer token of each request it
    /// routes as `bearers` says, through `verifier` at the time `clock`
    /// reads, and holding it to its subject's sessions as `sessions`
    /// keeps them in `kv`: a token issued in the second they were last
    /// all ended, or before it, is refused
    /// [`SignInRefusal::BearerEnded`]. So a password reset ends the
    /// account's bearer tokens with its sessions.
    ///
    /// `sessions` and `kv` are the ones the application's sessions are
    /// kept by. The store is read once for each request whose token is
    /// taken and names a subject; where it does not answer, the request
    /// is refused as the store is.
    ///
    /// The two seconds compared are read by two clocks: the token's by
    /// whoever minted it, the ending's by this application. A token
    /// minted in the second of the ending is refused, since nothing says
    /// which came first: one minted for whoever just reset a password is
    /// minted a second later. A minter whose clock is behind by some
    /// seconds has its tokens refused for that long after an ending. One
    /// whose clock is ahead by some seconds has a token minted that long
    /// before an ending taken, so the minter's clock is kept in step
    /// with the application's.
    ///
    /// # Errors
    ///
    /// [`AdmitError::Bearers`] where it admits bearer tokens already.
    fn bearers<V, T, K>(
        self,
        bearers: Bearers,
        verifier: V,
        clock: T,
        sessions: Sessions,
        kv: K,
    ) -> Result<Self, AdmitError>
    where
        V: Verifier + Send + 'static,
        T: Clock + Send + 'static,
        K: Kv + Current + Send + 'static;

    /// The application, checking the bearer token of each request it
    /// routes as `bearers` says, through `verifier` at the time `clock`
    /// reads, without the store: a token is taken until it expires,
    /// whatever became of its subject's sessions since it was issued.
    ///
    /// What it gives up is in its name. A token issued before its
    /// subject's password was reset opens what it opened, for whoever
    /// holds it, until its own time is up. It is for tokens of no
    /// account with a password, an operator's or another service's,
    /// which no reset is meant to end, and for an application that
    /// keeps no store.
    ///
    /// # Errors
    ///
    /// [`AdmitError::Bearers`] where it admits bearer tokens already.
    fn bearers_outliving_resets<V, T>(
        self,
        bearers: Bearers,
        verifier: V,
        clock: T,
    ) -> Result<Self, AdmitError>
    where
        V: Verifier + Send + 'static,
        T: Clock + Send + 'static;

    /// The application, finding the access key of each request it routes as
    /// `keys` says, in `kv`, at the time `clock` reads, for the
    /// [`AccessKey`](crate::AccessKey) a handler takes.
    ///
    /// A key ends with its holder's sessions where `keys` is not made
    /// `outliving_resets`, so `kv` is the store those are kept in. An
    /// application may admit bearer tokens beside them: a request carries
    /// one credential, and each route says which it takes.
    #[cfg(feature = "access-key")]
    #[must_use]
    fn access_keys<K, T>(self, keys: AccessKeys, kv: K, clock: T) -> Self
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static;

    /// The application, finding the session of each request it routes as
    /// `sessions` says, in `kv`, at the time `clock` reads.
    ///
    /// # Errors
    ///
    /// [`AdmitError::Sessions`] where it admits sessions already.
    fn sessions<K, T>(self, sessions: Sessions, kv: K, clock: T) -> Result<Self, AdmitError>
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static;

    /// The application, reading the session of each request it routes out of
    /// the cookie that holds it, as `sessions` says, opened through `sealer`
    /// at the time `clock` reads, with no store asked: for an application
    /// that has none [`AppAuth::sessions`] takes.
    ///
    /// What it gives up is in its name. Nobody can end one of these sessions
    /// before its time is up, not by a sign-out and not for an account that
    /// was closed, as [`IrrevocableSessions`] says. An application that has a
    /// store that is `Current` takes [`AppAuth::sessions`] instead.
    ///
    /// A handler takes a [`Session`](crate::Session), a
    /// [`MaybeSession`](crate::MaybeSession) and a
    /// [`SameOrigin`](crate::SameOrigin) as it does of sessions in a store,
    /// and the application admits sessions one way: of this and
    /// [`AppAuth::sessions`], the later call is refused.
    ///
    /// ```
    /// use lunarlight_crypto::SharedKey;
    /// use lunarlight_crypto_rustcrypto::RustCrypto;
    /// use lunarlight_moth::App;
    /// use lunarlight_moth_auth::{AppAuth, Session};
    /// use lunarlight_rand::Undrawn;
    /// use lunarlight_secret::Secret;
    /// use lunarlight_signin::{CookieKeys, IrrevocableSessions};
    /// use lunarlight_testkit::StoppedClock;
    ///
    /// let key = SharedKey::new(Secret::named("COOKIE_KEY", vec![7; 32]))?;
    /// let sessions = IrrevocableSessions::new(CookieKeys::new(key)?);
    /// let app = App::new(())
    ///     .irrevocable_sessions(sessions, RustCrypto::new(Undrawn), StoppedClock::default())?
    ///     .get("/me", |session: Session| async move {
    ///         session.subject().to_owned()
    ///     })?;
    /// # drop(app);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`AdmitError::Sessions`] where it admits sessions already.
    fn irrevocable_sessions<S, T>(
        self,
        sessions: IrrevocableSessions,
        sealer: S,
        clock: T,
    ) -> Result<Self, AdmitError>
    where
        S: Sealer + Send + 'static,
        T: Clock + Send + 'static;

    /// The application, checking the access token of each request it routes
    /// as `access` says, for the [`AccessToken`](crate::AccessToken) a
    /// handler takes, and answering a `GET` of the API's metadata at its
    /// well-known path (RFC 9728), which each refusal's challenge names.
    ///
    /// The tokens are an authorization server's, such as a company's sign-in
    /// server, and not the application's own, which [`AppAuth::bearers`]
    /// admits. A route that takes one of either is asked for that one alone.
    ///
    /// Which to take is said by who makes the token. One of the
    /// application's own, or of a service that shares its key, is a
    /// [`Bearer`](crate::Bearer), made for a purpose and, where that service
    /// makes them for others too, for an audience `Bearers::audience` names.
    /// One of an authorization server, which publishes its keys and grants
    /// scopes, is an `AccessToken`, whose audience is the API itself.
    ///
    /// ```
    /// use lunarlight_http::{Headers, Method, Response};
    /// use lunarlight_moth::App;
    /// use lunarlight_moth_auth::{AccessToken, ApiAccess, AppAuth, Scopes};
    /// use lunarlight_oauth::{Client, Introspector, ProtectedResource};
    /// use lunarlight_secret::Secret;
    /// use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
    ///
    /// /// What reading the notes needs.
    /// struct Reads;
    ///
    /// impl Scopes for Reads {
    ///     const SCOPES: &[&str] = &["notes:read"];
    /// }
    ///
    /// async fn notes(token: AccessToken<Reads>) -> String {
    ///     format!("the notes of {}", token.subject().unwrap_or("nobody"))
    /// }
    ///
    /// let endpoint = "https://id.example/introspect";
    /// let says = r#"{"active":true,"sub":"ada","aud":"https://api.example","scope":"notes:read"}"#;
    /// let http = ScriptedHttp::default().answering(
    ///     Method::Post,
    ///     endpoint,
    ///     Response::new(200, Headers::new(), says),
    /// );
    ///
    /// let api = ProtectedResource::new("https://api.example")?
    ///     .authorization_server("https://id.example")
    ///     .scope("notes:read");
    /// let client = Client::basic("notes-api", Secret::named("CLIENT_SECRET", "s3cr3t"));
    /// let issuer = Introspector::new(endpoint, client)?.audience("https://api.example");
    /// let access = ApiAccess::introspected(api, issuer, http, StoppedClock::default())?;
    /// let app = App::new(()).access_tokens(access)?.get("/notes", notes)?;
    ///
    /// let asked = http::Request::get("/notes").header("authorization", "Bearer 2YotnFZ");
    /// let answer = answered(app.answer(asked.body(Vec::new())?))?;
    /// assert_eq!(answer.body(), b"the notes of ada");
    ///
    /// let refused = answered(app.answer(http::Request::get("/notes").body(Vec::new())?))?;
    /// assert_eq!(refused.status(), 401);
    /// assert_eq!(
    ///     refused.headers()["www-authenticate"],
    ///     r#"Bearer scope="notes:read", resource_metadata="https://api.example/.well-known/oauth-protected-resource""#
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As `App::route` says, where the application has a route at the path
    /// of the metadata already.
    #[cfg(feature = "oauth")]
    fn access_tokens(self, access: ApiAccess) -> Result<Self, RouteError>;

    /// The application, handing `outbox` to each handler that takes an
    /// [`Outbox`](crate::Outbox), and sending what is put in it once the
    /// request was answered, as the work `App::after` keeps: a native
    /// process within a second and within its grace as it stops, and every
    /// other host before it is done with the event.
    ///
    /// An application one of whose routes takes one and that names none
    /// does not start, and neither does one that names one on a host that
    /// works no longer than its answer.
    #[must_use]
    fn outbox(self, outbox: Outbox) -> Self;

    /// The application, removing what is past its time of all `sessions` keep
    /// in `kv`, as `Sessions::sweep` says, from the job [`SWEEP_JOB`] each
    /// time `schedule` fires, `size` records at a time until all were seen.
    ///
    /// Each hour is often enough for any application, and each day the least:
    /// anybody who asks for a sign-in or a reset has a record kept, and
    /// nothing else removes one that nobody comes back for. A run that a
    /// store cut short fails, and the next begins again. Where a host lets a
    /// job ask the store no more than so often, call `Sessions::sweep` from a
    /// job of your own and keep where it was.
    ///
    /// `sessions` are the application's, set as they are where a request's is
    /// found.
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use lunarlight_moth::App;
    /// use lunarlight_moth_auth::{AppAuth, SWEEP_JOB};
    /// use lunarlight_signin::Sessions;
    /// use lunarlight_store::PageSize;
    /// use lunarlight_testkit::schedule::utc;
    /// use lunarlight_testkit::{FakeKv, StoppedClock};
    ///
    /// let (kv, clock) = (Arc::new(FakeKv::default()), StoppedClock::default());
    /// let (hourly, size) = (utc("7 * * * *")?, PageSize::new(200)?);
    /// let app = App::new(()).sweep_sign_ins(Sessions::new(), kv, clock, (hourly, size))?;
    /// assert_eq!(app.jobs().next().map(|(name, _)| name), Some(SWEEP_JOB));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job named
    /// [`SWEEP_JOB`] already.
    #[cfg(feature = "schedule")]
    fn sweep_sign_ins<K, T>(
        self,
        sessions: Sessions,
        kv: K,
        clock: T,
        every: (Schedule, PageSize),
    ) -> Result<Self, JobError>
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static;
}

impl<C: Send + Sync + 'static, H: Hold> AppAuth for App<C, H> {
    fn bearers<V, T, K>(
        self,
        bearers: Bearers,
        verifier: V,
        clock: T,
        sessions: Sessions,
        kv: K,
    ) -> Result<Self, AdmitError>
    where
        V: Verifier + Send + 'static,
        T: Clock + Send + 'static,
        K: Kv + Current + Send + 'static,
    {
        let mut admission = BearerAdmission::unheld(bearers, verifier, clock);
        admission.held = Some((sessions, CurrentKv::new(kv)));
        once(self, admission, AdmitError::Bearers)
    }

    fn bearers_outliving_resets<V, T>(
        self,
        bearers: Bearers,
        verifier: V,
        clock: T,
    ) -> Result<Self, AdmitError>
    where
        V: Verifier + Send + 'static,
        T: Clock + Send + 'static,
    {
        let admission = BearerAdmission::unheld(bearers, verifier, clock);
        once(self, admission, AdmitError::Bearers)
    }

    #[cfg(feature = "access-key")]
    fn access_keys<K, T>(self, keys: AccessKeys, kv: K, clock: T) -> Self
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static,
    {
        self.admitting(KeyAdmission::new(keys, kv, clock))
    }

    fn sessions<K, T>(self, sessions: Sessions, kv: K, clock: T) -> Result<Self, AdmitError>
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static,
    {
        let admission = SessionAdmission::new(sessions, kv, clock);
        once(self, admission, AdmitError::Sessions)
    }

    fn irrevocable_sessions<S, T>(
        self,
        sessions: IrrevocableSessions,
        sealer: S,
        clock: T,
    ) -> Result<Self, AdmitError>
    where
        S: Sealer + Send + 'static,
        T: Clock + Send + 'static,
    {
        let admission = SessionAdmission::irrevocable(sessions, sealer, clock);
        once(self, admission, AdmitError::Sessions)
    }

    #[cfg(feature = "oauth")]
    fn access_tokens(self, access: ApiAccess) -> Result<Self, RouteError> {
        access.mounted(self)
    }

    fn outbox(self, outbox: Outbox) -> Self {
        self.admitting(Posting(outbox.clone()))
            .after(Posting(outbox))
    }

    #[cfg(feature = "schedule")]
    fn sweep_sign_ins<K, T>(
        self,
        sessions: Sessions,
        kv: K,
        clock: T,
        (schedule, size): (Schedule, PageSize),
    ) -> Result<Self, JobError>
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static,
    {
        let held = Arc::new((sessions, kv, clock));
        self.schedule(SWEEP_JOB, schedule, move |_, _| {
            let held = Arc::clone(&held);
            async move {
                let (sessions, kv, clock) = &*held;
                let mut after = None;
                loop {
                    after = sessions.sweep(kv, clock, after, size).await?.next;
                    if after.is_none() {
                        return Ok::<(), SignInRefusal>(());
                    }
                }
            }
        })
    }
}

/// `app`, admitting through `admission`, which is the first of its type, or
/// `twice` where one is held already.
fn once<C, H, A>(app: App<C, H>, admission: A, twice: AdmitError) -> Result<App<C, H>, AdmitError>
where
    C: Send + Sync + 'static,
    H: Hold,
    A: Admission + Send + 'static,
{
    if app.admits::<A>() {
        return Err(twice);
    }
    Ok(app.admitting(admission))
}

/// Why an application did not take a way of admitting a credential: it
/// admits that kind one way, and has one already.
///
/// The core puts a second admission of a type in place of the first, and a
/// second call here would leave tokens that outlive a password reset, or
/// sessions nobody can end, where the first call said otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AdmitError {
    /// It admits bearer tokens already, by [`AppAuth::bearers`] or
    /// [`AppAuth::bearers_outliving_resets`].
    Bearers,
    /// It admits sessions already, by [`AppAuth::sessions`] or
    /// [`AppAuth::irrevocable_sessions`].
    Sessions,
}

impl AdmitError {
    /// The kind of the error, in `snake_case`: `bearers` or `sessions`, the
    /// credential the application admits already.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Bearers => "bearers",
            Self::Sessions => "sessions",
        }
    }

    const fn message(self) -> Message<'static> {
        match self {
            Self::Bearers => messages::admit_bearers(),
            Self::Sessions => messages::admit_sessions(),
        }
    }
}

lunarlight_said::says!(AdmitError);

impl std::error::Error for AdmitError {}

/// The admission of bearer tokens. Its ports are trait objects, so it is
/// one type whatever they are, and the core keeps one of it per
/// application.
pub(crate) struct BearerAdmission {
    bearers: Bearers,
    verifier: Box<dyn DynVerifier + Send>,
    clock: Box<dyn Clock + Send>,
    /// The sessions a token is held to, and the store they are kept in;
    /// none where the application admits tokens that outlive a reset.
    held: Option<(Sessions, CurrentKv)>,
}

impl BearerAdmission {
    /// The admission of the tokens `bearers` says, checked through
    /// `verifier` by `clock`, held to no session.
    pub(crate) fn unheld<V, T>(bearers: Bearers, verifier: V, clock: T) -> Self
    where
        V: Verifier + Send + 'static,
        T: Clock + Send + 'static,
    {
        Self {
            bearers,
            verifier: Box::new(verifier),
            clock: Box::new(clock),
            held: None,
        }
    }
}

impl Admission for BearerAdmission {
    async fn admit(&self, request: &mut Parts) {
        let (verifier, clock) = (&*self.verifier, &*self.clock);
        let mut checked = self.bearers.check(verifier, clock, &request.headers).await;
        // A token that is taken is held to its subject's sessions, so the
        // store is read for no other.
        if let (Ok(bearer), Some((sessions, kv))) = (&checked, &self.held)
            && let Err(refused) = sessions.still(kv, bearer).await
        {
            checked = Err(refused);
        }
        // What is answered to a token that held is its bearer's alone.
        if checked.is_ok() {
            mark_admitted(request);
        }
        request.extensions.insert(Carried(checked));
    }
}

/// The store and the clock an admission asks, whatever they are.
pub(crate) struct Ports {
    pub(crate) kv: CurrentKv,
    pub(crate) clock: Box<dyn Clock + Send>,
}

impl Ports {
    /// The store `kv` and the clock `clock`.
    pub(crate) fn new<K, T>(kv: K, clock: T) -> Self
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static,
    {
        Self {
            kv: CurrentKv::new(kv),
            clock: Box::new(clock),
        }
    }
}

/// The admission of sessions, of one type whatever its ports and wherever
/// they are held, as the admission of bearer tokens is.
pub(crate) enum SessionAdmission {
    /// Sessions a store keeps.
    Kept(Sessions, Ports),
    /// Sessions their cookie alone holds, what opens it, and the clock.
    Irrevocable(
        IrrevocableSessions,
        Box<dyn DynSealer + Send>,
        Box<dyn Clock + Send>,
    ),
}

impl SessionAdmission {
    /// The admission of the sessions `sessions` keeps in `kv`, by `clock`.
    pub(crate) fn new<K, T>(sessions: Sessions, kv: K, clock: T) -> Self
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static,
    {
        Self::Kept(sessions, Ports::new(kv, clock))
    }

    /// The admission of the sessions `sessions` opens through `sealer`, by
    /// `clock`.
    pub(crate) fn irrevocable<S, T>(sessions: IrrevocableSessions, sealer: S, clock: T) -> Self
    where
        S: Sealer + Send + 'static,
        T: Clock + Send + 'static,
    {
        Self::Irrevocable(sessions, Box::new(sealer), Box::new(clock))
    }
}

impl Admission for SessionAdmission {
    async fn admit(&self, request: &mut Parts) {
        let headers = &request.headers;
        let found = match self {
            Self::Kept(sessions, ports) => sessions.load(&ports.kv, &*ports.clock, headers).await,
            Self::Irrevocable(sessions, sealer, clock) => {
                sessions.load(&**sealer, &**clock, headers).await
            }
        };
        // A page anyone may see is answered whatever the cookie was, so a
        // refusal is put beside the request and refuses nothing here.
        let found = found.and_then(|session| session.ok_or(SignInRefusal::NoSession));
        // What is answered to a session is of whoever holds it.
        if found.is_ok() {
            mark_admitted(request);
        }
        request.extensions.insert(Admitted(found));
    }
}

#[cfg(test)]
mod tests;
