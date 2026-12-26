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
use lunarlight_token::{Claims, Expect, Keys, LEEWAY, MOST_SUBJECT_BYTES};

use crate::refused::SignInRefusal;

/// The refusal of a request with no bearer credential, whose route is not
/// known here.
const NO_BEARER: SignInRefusal = SignInRefusal::NoBearer { needs: &[] };

/// What setting the refusal of an issuer no token names, names.
const ISSUER: &str = "bearer token's issuer";

/// What setting the refusal of an audience no token names, names.
const AUDIENCE: &str = "bearer token's audience";

/// How bearer tokens are checked: the keys they are read under, the purpose
/// they are made for, and, where the application names them, who made them
/// and whom they are for.
///
/// They are tokens of the application's own, or of another service of its
/// owner's, minted by `lunarlight-token` under a key both hold. The tokens
/// of an authorization server are another kind, which `lunarlight-oauth`
/// checks by its metadata and its published keys.
#[derive(Debug, Clone)]
pub struct Bearers {
    keys: Keys,
    purpose: String,
    leeway: Duration,
    issuer: Option<String>,
    audience: Option<String>,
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
            issuer: None,
            audience: None,
        }
    }

    /// Bearer tokens `issuer` made: one whose `iss` names another, or that
    /// has none, is refused (RFC 8725, section 3.8). Where none is named,
    /// who a token says made it is not asked.
    ///
    /// It is for keys that sign for more than one issuer, and for whoever
    /// reads the tokens of a service that is not this one.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `issuer` is empty or longer than
    /// the 128 bytes a token carries, so that none could name it.
    pub fn issuer(self, issuer: &str) -> Result<Self, SignInRefusal> {
        Ok(Self {
            issuer: Some(carried(issuer, ISSUER)?),
            ..self
        })
    }

    /// Bearer tokens made for `audience`, the name this application goes by
    /// to whoever makes them, such as its address: one whose `aud` does not
    /// name it, or that has none, is refused (RFC 8725, section 3.9).
    ///
    /// Where none is named, a token that has an `aud` is refused, as nothing
    /// says that it is for the reader. So it is named wherever one issuer
    /// makes tokens for more than one application, and a token made for one
    /// opens no other.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `audience` is empty or longer than
    /// the 128 bytes a token carries, so that none could name it.
    pub fn audience(self, audience: &str) -> Result<Self, SignInRefusal> {
        Ok(Self {
            audience: Some(carried(audience, AUDIENCE)?),
            ..self
        })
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
    /// credentials of another scheme, and [`SignInRefusal::Unread`] where
    /// the `Authorization` cannot be read, is there twice, or is of the
    /// `Bearer` scheme with no token.
    pub fn presented(headers: &HeaderMap) -> Result<Secret<String>, SignInRefusal> {
        let Some(authorization) = Authorization::read(&Headers::from(headers)) else {
            return Err(if headers.contains_key(AUTHORIZATION) {
                SignInRefusal::Unread
            } else {
                NO_BEARER
            });
        };
        // Credentials of another scheme are no bearer token, which is asked
        // for; the `Bearer` scheme with no token in it is one unread.
        match authorization.bearer() {
            Some(token) => Ok(token.clone()),
            None if authorization.is("Bearer") => Err(SignInRefusal::Unread),
            None => Err(NO_BEARER),
        }
    }

    /// The bearer token the request's `headers` carry, checked through
    /// `verifier` at the time `clock` reads.
    ///
    /// # Errors
    ///
    /// As [`presented`](Self::presented) says; [`SignInRefusal::Bearer`]
    /// where `lunarlight-token` refuses the token; and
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
        let mut expect = Expect::new(&self.purpose).leeway(self.leeway);
        if let Some(issuer) = &self.issuer {
            expect = expect.issuer(issuer);
        }
        if let Some(audience) = &self.audience {
            expect = expect.audience(audience);
        }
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

/// `name`, where it is one a token carries; the refusal of the setting
/// `what` where it is not.
fn carried(name: &str, what: &'static str) -> Result<String, SignInRefusal> {
    if (1..=MOST_SUBJECT_BYTES).contains(&name.len()) {
        Ok(name.to_owned())
    } else {
        Err(SignInRefusal::Setting { what })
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
