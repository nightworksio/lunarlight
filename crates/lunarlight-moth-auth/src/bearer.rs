//! Bearer tokens, checked by `lunarlight-token`.
//!
//! A client that is not a browser, a script or another service, signs in
//! by the token it carries in its `Authorization`, as RFC 6750 has it.
//! The token is one of `lunarlight-token`'s, made for one purpose under a
//! key the application holds, so what a token says is checked without
//! the store, and one made for another purpose, a magic link's, opens
//! nothing here.
//!
//! A token that is taken is then held to its subject's sessions, which
//! the store keeps: one issued no later than they were last all ended is
//! of before a password was reset, and is refused. An application whose
//! tokens are to outlive a reset says so as it admits them.

use std::sync::Arc;
use std::time::Duration;

use http::header::AUTHORIZATION;
use http::request::Parts;
use http::{Extensions, HeaderMap};
use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_http::{Authorization, Headers};
use lunarlight_moth::{Extract, Incoming, Need, Wiring};
use lunarlight_store::Kv;
use lunarlight_token::{Claims, Expect, Keys, Kind, LEEWAY};

use crate::app::BearerAdmission;
use crate::refused::AuthRefusal;
use crate::session::Sessions;

/// How bearer tokens are checked: the keys they are read under, and the
/// purpose they are made for.
#[derive(Debug, Clone)]
pub struct Bearers {
    keys: Keys,
    purpose: String,
    leeway: Duration,
}

impl Bearers {
    /// Bearer tokens made for `purpose`, such as `api`, read under `keys`,
    /// with `lunarlight-token`'s leeway for a clock that is off.
    #[must_use]
    pub fn new(keys: Keys, purpose: &str) -> Self {
        Self {
            keys,
            purpose: purpose.to_owned(),
            leeway: LEEWAY,
        }
    }

    /// Bearer tokens read with `leeway` either side of their times.
    #[must_use]
    pub const fn leeway(mut self, leeway: Duration) -> Self {
        self.leeway = leeway;
        self
    }

    /// The bearer token the request's `headers` carry, checked through
    /// `verifier` at the time `clock` reads.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::NoBearer`] where they carry no `Authorization`, or
    /// credentials of another scheme; [`AuthRefusal::Bearer`] where the
    /// `Authorization` cannot be read, is there twice, is of the `Bearer`
    /// scheme with no token, or carries a token `lunarlight-token`
    /// refuses; and [`AuthRefusal::Setting`] where the
    /// purpose is none a token carries or the verifier could not check
    /// with a key.
    pub async fn check<V, C>(
        &self,
        verifier: &V,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Bearer, AuthRefusal>
    where
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        let unread = || AuthRefusal::Bearer {
            reason: Kind::Malformed,
        };
        let Some(authorization) = Authorization::read(&Headers::from(headers)) else {
            return Err(if headers.contains_key(AUTHORIZATION) {
                unread()
            } else {
                AuthRefusal::NoBearer
            });
        };
        // Credentials of another scheme are no bearer token, which is asked
        // for; the `Bearer` scheme with no token in it is one unread.
        let token = match authorization.bearer() {
            Some(token) => token,
            None if authorization.is("Bearer") => return Err(unread()),
            None => return Err(AuthRefusal::NoBearer),
        };
        let expect = Expect::new(&self.purpose).leeway(self.leeway);
        match self
            .keys
            .read(verifier, clock, token.expose(), &expect)
            .await
        {
            Ok(claims) => Ok(Bearer { claims }),
            Err(error) if error.reason().refused() => Err(AuthRefusal::Bearer {
                reason: error.reason(),
            }),
            Err(_) => Err(AuthRefusal::Setting {
                what: "bearer token's keys",
            }),
        }
    }

    /// The bearer token the request of `request` carries put beside it,
    /// for the extractor a handler takes it by: its [`Bearer`], or why it
    /// was refused, [`AuthRefusal::NoBearer`] where it carries none. So
    /// a request that carries nothing beside it was never admitted, which
    /// is the application's setting and not the request's fault.
    ///
    /// A token that is taken is held to its subject's sessions: one
    /// issued no later than they were last all ended, as `sessions`
    /// keeps it in `kv`, is refused [`AuthRefusal::BearerEnded`], and one
    /// whose subject's epoch the store did not answer for is refused as
    /// the store is. The store is read for a token that is taken and
    /// names a subject, and for no other.
    ///
    /// [`AppAuth::bearers`](crate::AppAuth::bearers) admits each request
    /// so before the application answers it: an extractor does not wait
    /// for a verifier or a store.
    pub(crate) async fn admit<V, C, K>(
        &self,
        verifier: &V,
        clock: &C,
        sessions: &Sessions,
        kv: &K,
        request: &mut Parts,
    ) where
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
        K: Kv + ?Sized,
    {
        let mut checked = self.check(verifier, clock, &request.headers).await;
        if let Ok(bearer) = &checked
            && let Err(ended) = sessions.still(kv, bearer).await
        {
            checked = Err(ended);
        }
        request.extensions.insert(Carried(checked));
    }

    /// As [`admit`](Self::admit), with no store read: a token is taken
    /// whatever became of its subject's sessions, as
    /// [`AppAuth::bearers_outliving_resets`](crate::AppAuth::bearers_outliving_resets)
    /// admits each request.
    pub(crate) async fn admit_unheld<V, C>(&self, verifier: &V, clock: &C, request: &mut Parts)
    where
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        let checked = self.check(verifier, clock, &request.headers).await;
        request.extensions.insert(Carried(checked));
    }
}

/// A bearer token a request carried, checked: what it claims.
///
/// A handler takes it as an argument, and a request whose token was not
/// taken, or that carries none, is answered with the refusal in the
/// handler's place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bearer {
    claims: Claims,
}

impl Bearer {
    /// What the token claims: its purpose, its times, its subject and its
    /// hash.
    #[must_use]
    pub const fn claims(&self) -> &Claims {
        &self.claims
    }

    /// Whom the token is of, where it names someone.
    #[must_use]
    pub fn subject(&self) -> Option<&str> {
        self.claims.subject()
    }

    /// The bearer token admitted beside a request whose `extensions` are
    /// these: for a connection a host holds past the router, whose request
    /// the application admitted as it admits any.
    ///
    /// # Errors
    ///
    /// The refusal of the token the request carried, or of its having
    /// none; and [`AuthRefusal::Setting`] where nothing admitted it, as
    /// for an application that admits no bearer token.
    pub fn admitted(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        match extensions.get::<Carried>() {
            Some(Carried(checked)) => checked.clone(),
            None => Err(AuthRefusal::Setting { what: UNADMITTED }),
        }
    }
}

/// What setting the refusal of a bearer token nothing admitted names.
const UNADMITTED: &str = "admission of bearer tokens";

/// What a request's bearer token was found to be, put beside the request
/// by its admission.
#[derive(Debug, Clone)]
struct Carried(Result<Bearer, AuthRefusal>);

impl<C> Extract<C> for Bearer {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        let by = "`AppAuth::bearers`";
        Wiring::of(Need::admission::<BearerAdmission>("a bearer token", by))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, AuthRefusal> {
        Self::admitted(incoming.extensions())
    }
}

#[cfg(test)]
mod tests;
