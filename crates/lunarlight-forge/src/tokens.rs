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
//! A [`Fixed`] token is the simple case: lent once, ending never. A GitHub
//! App's is an [`InstallationTokens`](crate::InstallationTokens), which
//! makes each by the app's private key.

use std::fmt;
use std::future::Future;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::base::origin_of;
use lunarlight_http::{Base, Http, HttpError, Plain, Request, Response, UnansweredKind, status};
use lunarlight_lock::Lock;
use lunarlight_secret::SecretText;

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
    /// Which asking of the source it came of, the first being 1.
    asking: u64,
    /// Whether it was asked for because the forge refused the one before.
    instead: bool,
}

/// What a [`Renewing`] client knows of the tokens it asked for.
#[derive(Default)]
struct Known {
    held: Option<Held>,
    /// How many times the source was asked and answered.
    askings: u64,
    /// Why it had no token the last time it was asked, where it had none.
    failed: Option<Error>,
    /// The last asking whose token the forge took.
    taken: u64,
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
/// The source is asked once however many requests need a token at once: one
/// asks, and the others wait for what it is answered, a refusal too. The
/// wait is `lunarlight-lock`'s, which needs no runtime, and a request that
/// is dropped while it asks leaves the next to.
///
/// A forge may refuse a token before it was to end, as it does one revoked,
/// with `401`. So a request answered so asks the source for a new token and
/// is sent once more with it, a write too, and never a third time: what it
/// is answered then is its answer.
///
/// That a write refused so did nothing is taken from what `401` means: the
/// request was not applied, as it lacks credentials that are good (RFC 9110,
/// section 15.5.2). It is not something a forge says of each answer, and a
/// proxy in between could answer `401` of its own once the forge did what
/// was asked. Behind one that does, a write may be made twice.
///
/// Where
/// the source lends the same token again, or none, the first answer is. A
/// token asked for so and refused itself, before the forge took it once, is
/// not asked for again: the refusal is not of the token, and a source that
/// makes one each time would make them without end. Each request is kept
/// until it is answered for this, its body with it.
///
/// Its `Debug` shows no token.
pub struct Renewing<H, T, C> {
    http: H,
    tokens: T,
    clock: C,
    forge: Forge,
    origin: String,
    before: Duration,
    /// Held by whoever asks the source, across the asking.
    turn: Lock<()>,
    /// What is known, locked for a moment and never across a wait.
    known: Mutex<Known>,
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
            turn: Lock::new(()),
            known: Mutex::new(Known::default()),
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
    /// for a caller that revoked it itself.
    pub fn forget(&self) {
        self.known().held = None;
    }

    /// What is known. A caller that panicked while it held the lock left it
    /// whole: each part is swapped in one statement.
    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The token held, where it does not end within `before` of `now`.
    fn fresh(&self, now: Timestamp) -> Option<Held> {
        let before = i64::try_from(self.before.as_secs()).unwrap_or(i64::MAX);
        let held = self.known().held.clone()?;
        let lasts = |ends: Timestamp| ends.as_second().saturating_sub(now.as_second()) > before;
        held.ends.is_none_or(lasts).then_some(held)
    }

    /// Whether the forge took the token `held`, which `response` answers,
    /// whatever else it says; and that it did is known from then on.
    fn took(&self, held: &Held, response: &Response) -> bool {
        let took = response.status != status::UNAUTHORIZED;
        if took {
            let mut known = self.known();
            known.taken = known.taken.max(held.asking);
        }
        took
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
    /// The token a request is sent with: the one held, or a new one where
    /// that is near its end, there is none, or it is `refused`, the one the
    /// forge refused.
    ///
    /// # Errors
    ///
    /// Where the source had no token, or lent one no header carries as it
    /// is.
    async fn lent(&self, refused: Option<&Held>) -> Result<Held, Error> {
        let asked = self.known().askings;
        let other = |held: &Held| refused.is_none_or(|refused| refused.asking != held.asking);
        if let Some(held) = self.fresh(self.clock.now()).filter(other) {
            return Ok(held);
        }
        let _turn = self.turn.lock().await;
        // Whoever held the turn before asked while this waited, and was
        // answered for both, however soon the token it was lent ends.
        {
            let known = self.known();
            if known.askings > asked {
                if let Some(held) = &known.held {
                    return Ok(held.clone());
                }
                if let Some(failed) = &known.failed {
                    return Err(failed.clone());
                }
            }
        }
        // Nothing is held meanwhile, so what asks in between waits for the next.
        self.known().held = None;
        let answered = self.tokens.token().await;
        let mut known = self.known();
        // A count of askings, which no program makes enough of to end.
        known.askings = known.askings.saturating_add(1);
        let held = answered.and_then(|lent| {
            Ok(Held {
                ends: lent.ends,
                access: Access::of(lent.token)?,
                asking: known.askings,
                instead: refused.is_some(),
            })
        });
        known.held = held.as_ref().ok().cloned();
        known.failed = held.as_ref().err().cloned();
        held
    }

    /// The token to send a request once more with, where the forge refused
    /// it with `held`: another than that, or nothing where there is none.
    async fn instead(&self, held: &Held) -> Option<Held> {
        if held.instead && self.known().taken < held.asking {
            return None;
        }
        let another = self.lent(Some(held)).await.ok()?;
        (another.access != held.access).then_some(another)
    }
}

impl<H: Http, T: Tokens, C: Clock> Http for Renewing<H, T, C> {
    /// # Errors
    ///
    /// [`UnansweredKind::Unconnected`] where the source had no token, or
    /// lent one no header carries as it is: nothing of the request left. And
    /// as the client it sends through fails.
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        if !self.reaches(&request) {
            return self.http.send(request).await;
        }
        let held = match self.lent(None).await {
            Ok(held) => held,
            Err(error) => return Err(unlent(&request.url, &error)),
        };
        let sent = held.access.written(self.forge, request.clone());
        let response = self.http.send(sent).await?;
        if self.took(&held, &response) {
            return Ok(response);
        }
        let Some(another) = self.instead(&held).await else {
            return Ok(response);
        };
        let sent = another.access.written(self.forge, request);
        let response = self.http.send(sent).await?;
        self.took(&another, &response);
        Ok(response)
    }
}

/// Why a request to `url` was not sent: no token was lent for it.
fn unlent(url: &SecretText, error: &Error) -> HttpError {
    let said = format!("no token was lent for it: {error}");
    HttpError::new(UnansweredKind::Unconnected, url, said)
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
