//! Tokens that end, renewed before they do.
//!
//! An [`Api`] holds the token it was made with, and so does every
//! [`Repository`](crate::Repository) it names. A GitHub App's installation
//! token lasts an hour, so a service that runs longer asks for a new one
//! before the old one ends. Nothing here sends a request, so the token is
//! not asked for in a flow: a [`Renewing`] client stands between the flows
//! and the client that sends their requests, asks its [`Tokens`] for a
//! token where the one it holds is near its end, and writes it on each
//! request to the API, each forge's own way.
//!
//! A [`Fixed`] token is the simple case: lent once, ending never.

use std::fmt;
use std::future::Future;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::base::origin_of;
use lunarlight_http::{Base, Http, HttpError, Plain, Request, Response, UnansweredKind};

use crate::api::{Access, Api, Forge, Token};
use crate::app::InstallationToken;
use crate::error::Error;

/// How long before a token ends a [`Renewing`] client asks for a new one,
/// where the caller sets no other: a request sent with a token about to end
/// may reach the forge after it ended.
pub const RENEWED_BEFORE: Duration = Duration::from_mins(5);

/// The headers a forge takes a token in: a request that carries one has a
/// credential of its own.
const CREDENTIALS: [&str; 2] = ["Authorization", "JOB-TOKEN"];

/// A token a [`Tokens`] source lent: the token, and when it ends where it
/// does.
///
/// It holds the token as a [`Token`] does, and its `Debug` is written
/// through the token's own, so it shows none.
#[derive(Clone)]
pub struct Lent {
    token: Token,
    ends: Option<Timestamp>,
}

impl fmt::Debug for Lent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lent")
            .field("token", &self.token)
            .field("ends", &self.ends)
            .finish()
    }
}

impl Lent {
    /// `token`, which ends never: a personal access token, or one whose end
    /// the forge does not say.
    #[must_use]
    pub const fn lasting(token: Token) -> Self {
        Self { token, ends: None }
    }

    /// `token`, which ends at `ends`.
    #[must_use]
    pub const fn until(token: Token, ends: Timestamp) -> Self {
        Self {
            token,
            ends: Some(ends),
        }
    }

    /// The token.
    #[must_use]
    pub const fn token(&self) -> &Token {
        &self.token
    }

    /// When it ends, where it does.
    #[must_use]
    pub const fn ends(&self) -> Option<Timestamp> {
        self.ends
    }
}

/// A GitHub App's installation token, sent as an access token until it
/// expires.
impl From<InstallationToken> for Lent {
    fn from(installed: InstallationToken) -> Self {
        let ends = installed.expires();
        Self::until(Token::Access(installed.into_token()), ends)
    }
}

lunarlight_port::port! {
    /// Where the token an API's requests carry comes from: a source a
    /// [`Renewing`] client asks again before the token it lent ends, such as
    /// one that asks GitHub for a new installation token.
    pub trait Tokens: Sync {
        /// A token, and when it ends.
        ///
        /// # Errors
        ///
        /// Where no token was had: the request it was asked for is then not
        /// sent.
        fn token(&self) -> impl Future<Output = Result<Lent, Error>> + Send => token_boxed;
    }
    /// [`Tokens`] as a trait object: every `Tokens` is one.
    pub trait DynTokens;
}

/// One token, lent as it is and ending never: what an API holds where it
/// is given a token by [`Api::token`].
#[derive(Debug, Clone)]
pub struct Fixed(Token);

impl Fixed {
    /// `token`, lent each time.
    #[must_use]
    pub const fn new(token: Token) -> Self {
        Self(token)
    }
}

impl Tokens for Fixed {
    fn token(&self) -> impl Future<Output = Result<Lent, Error>> + Send {
        let lent = Lent::lasting(self.0.clone());
        async move { Ok(lent) }
    }
}

/// The token a [`Renewing`] client holds, checked, and when it ends.
#[derive(Clone)]
struct Held {
    access: Access,
    ends: Option<Timestamp>,
}

/// A client that writes a token of its [`Tokens`] on each request to an
/// API and sends it through another, asking for a new token before the one
/// it holds ends: [`Api::renewing`] makes one.
///
/// The token goes only on a request to the API's origin, its GraphQL API
/// among it, that carries no credential of its own; any other is sent as it
/// is. So a request made with a token of its own, as the revocation of an
/// installation token is made with the token it revokes, keeps it, and no
/// request carries two. The API it was made from is made with no token of
/// its own, so its requests carry none but the one written here.
///
/// The token is held behind a lock of the standard library, held across no
/// wait, so it needs no runtime. Two requests sent together as a token
/// nears its end may each ask for a new one; the one asked last is kept.
/// Its `Debug` shows no token.
pub struct Renewing<H, T, C> {
    http: H,
    tokens: T,
    clock: C,
    forge: Forge,
    origin: String,
    before: Duration,
    held: Mutex<Option<Held>>,
}

impl Api {
    /// A client that sends each request through `http` with a token of
    /// `tokens` written on it where it goes to this API's origin, a new one
    /// asked for [`RENEWED_BEFORE`] the one it holds ends by `clock`.
    #[must_use]
    pub fn renewing<H, T, C>(&self, http: H, tokens: T, clock: C) -> Renewing<H, T, C> {
        let origin = Base::new(self.base(), Plain::Allowed)
            .map(|base| base.origin())
            .unwrap_or_default();
        Renewing {
            http,
            tokens,
            clock,
            forge: self.forge(),
            origin,
            before: RENEWED_BEFORE,
            held: Mutex::new(None),
        }
    }
}

impl<H, T, C> Renewing<H, T, C> {
    /// The same client, asking for a new token `before` the one it holds
    /// ends, in place of [`RENEWED_BEFORE`].
    #[must_use]
    pub const fn renewed_before(mut self, before: Duration) -> Self {
        self.before = before;
        self
    }

    /// Forgets the token it holds, so the next request asks for a new one:
    /// for a caller whose token the forge refused before it was to end, as
    /// it does one revoked.
    pub fn forget(&self) {
        *self.slot() = None;
    }

    /// The token held. A caller that panicked while it held the lock left
    /// it whole: it is swapped in one statement.
    fn slot(&self) -> MutexGuard<'_, Option<Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The token held, where it does not end within `before` of `now`.
    fn fresh(&self, now: Timestamp) -> Option<Held> {
        let before = i64::try_from(self.before.as_secs()).unwrap_or(i64::MAX);
        let held = self.slot().clone()?;
        let lasts = |ends: Timestamp| ends.as_second().saturating_sub(now.as_second()) > before;
        held.ends.is_none_or(lasts).then_some(held)
    }

    /// Whether `request` goes to the API's origin, where its token may go,
    /// and carries no credential of its own, which it is sent with.
    fn reaches(&self, request: &Request) -> bool {
        let own = CREDENTIALS
            .iter()
            .any(|name| request.headers.get(name).is_some());
        !own && !self.origin.is_empty()
            && origin_of(request.url.expose().as_str()).is_some_and(|origin| origin == self.origin)
    }
}

impl<H: Http, T: Tokens, C: Clock> Renewing<H, T, C> {
    /// `request` with the token written on it: the one held, or a new one
    /// where that is near its end or there is none.
    ///
    /// # Errors
    ///
    /// [`UnansweredKind::Unconnected`] where the source had no token, or
    /// lent one no header carries as it is: nothing of the request left.
    async fn authorized(&self, request: Request) -> Result<Request, HttpError> {
        let held = if let Some(held) = self.fresh(self.clock.now()) {
            held
        } else {
            let refused = |error: &Error| {
                let said = format!("no token was lent for it: {error}");
                HttpError::new(UnansweredKind::Unconnected, &request.url, said)
            };
            let lent = self.tokens.token().await.map_err(|error| refused(&error))?;
            let ends = lent.ends;
            let access = Access::of(lent.token).map_err(|error| refused(&error))?;
            let held = Held { access, ends };
            *self.slot() = Some(held.clone());
            held
        };
        Ok(held.access.written(self.forge, request))
    }
}

impl<H: Http, T: Tokens, C: Clock> Http for Renewing<H, T, C> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let request = if self.reaches(&request) {
            self.authorized(request).await?
        } else {
            request
        };
        self.http.send(request).await
    }
}

impl<H, T, C> std::fmt::Debug for Renewing<H, T, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renewing")
            .field("forge", &self.forge)
            .field("origin", &self.origin)
            .field("before", &self.before)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
