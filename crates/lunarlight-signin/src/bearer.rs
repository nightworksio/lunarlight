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
//! the store keeps, by [`Sessions::still`](crate::Sessions::still): one
//! issued no later than they were last all ended is of before a password
//! was reset, and is refused. An application whose tokens are to outlive a
//! reset asks nothing of the store.

use std::time::Duration;

use http::HeaderMap;
use http::header::AUTHORIZATION;
use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_http::{Authorization, Headers};
use lunarlight_secret::Secret;
use lunarlight_token::{Claims, Expect, Keys, Kind, LEEWAY};

use crate::refused::SignInRefusal;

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

    /// The bearer token the request's `headers` carry, as it was sent and
    /// checked by nobody: for whatever takes tokens of another kind, such as
    /// an access token of an authorization server's.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoBearer`] where they carry no `Authorization`, or
    /// credentials of another scheme, and [`SignInRefusal::Bearer`] where
    /// the `Authorization` cannot be read, is there twice, or is of the
    /// `Bearer` scheme with no token.
    pub fn presented(headers: &HeaderMap) -> Result<Secret<String>, SignInRefusal> {
        let unread = || SignInRefusal::Bearer {
            reason: Kind::Malformed,
        };
        let Some(authorization) = Authorization::read(&Headers::from(headers)) else {
            return Err(if headers.contains_key(AUTHORIZATION) {
                unread()
            } else {
                SignInRefusal::NoBearer
            });
        };
        // Credentials of another scheme are no bearer token, which is asked
        // for; the `Bearer` scheme with no token in it is one unread.
        match authorization.bearer() {
            Some(token) => Ok(token.clone()),
            None if authorization.is("Bearer") => Err(unread()),
            None => Err(SignInRefusal::NoBearer),
        }
    }

    /// The bearer token the request's `headers` carry, checked through
    /// `verifier` at the time `clock` reads.
    ///
    /// # Errors
    ///
    /// As [`presented`](Self::presented) says; [`SignInRefusal::Bearer`]
    /// too where `lunarlight-token` refuses the token; and
    /// [`SignInRefusal::Setting`] where the purpose is none a token carries
    /// or the verifier could not check with a key.
    pub async fn check<V, C>(
        &self,
        verifier: &V,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Bearer, SignInRefusal>
    where
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        let token = Self::presented(headers)?;
        let expect = Expect::new(&self.purpose).leeway(self.leeway);
        match self
            .keys
            .read(verifier, clock, token.expose(), &expect)
            .await
        {
            Ok(claims) => Ok(Bearer { claims }),
            Err(error) if error.reason().refused() => Err(SignInRefusal::Bearer {
                reason: error.reason(),
            }),
            Err(_) => Err(SignInRefusal::Setting {
                what: "bearer token's keys",
            }),
        }
    }
}

/// A bearer token a request carried, checked: what it claims.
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
}

#[cfg(test)]
mod tests;
