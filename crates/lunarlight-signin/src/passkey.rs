//! Passkeys, through `lunarlight-webauthn`: a ceremony that registers one,
//! and one that signs in with one.
//!
//! Each ceremony hands the browser a challenge and keeps the ceremony in
//! the store, under a token the browser's cookie names, until the browser
//! answers. The answer takes the ceremony, so a challenge is answered
//! once, whether the answer holds or not: one replayed, or sent from
//! another browser, finds no ceremony to answer.

use std::fmt;
use std::time::Duration;

use http::HeaderMap;
use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_http::SetCookie;
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_store::Kv;
use lunarlight_webauthn::{
    Authenticated, AuthenticationResponse, Ceremony, CredentialRecord, Kind, Registered,
    RegistrationResponse, RelyingParty, User,
};

use crate::contacts::{Contacts, reached, tell};
use crate::flow::Flow;
use crate::kept::Record;
use crate::notice::Notice;
use crate::outbox::Outbox;
use crate::refused::SignInRefusal;

/// The cookie that names a passkey ceremony in the browser unless the
/// application names another.
pub const PASSKEY_COOKIE: &str = "__Host-passkey";

/// The member of a ceremony's record that holds the ceremony.
const CEREMONY: &str = "ceremony";

/// The ports a passkey is registered through, as a handler holds them in its
/// context: where a person is told of it and what sends that, the store, the
/// check of a signature, and the clock.
///
/// Its `Debug` shows none of them.
pub struct PasskeyPorts<'p, A: ?Sized, K: ?Sized, V: ?Sized, C: ?Sized> {
    /// Where the person of an account is reached.
    pub contacts: &'p A,
    /// Where what they are told waits until the request was answered.
    pub outbox: &'p Outbox,
    /// The store a ceremony is kept in.
    pub kv: &'p K,
    /// What an attestation's signature is checked through.
    pub verifier: &'p V,
    /// The time a ceremony ends at.
    pub clock: &'p C,
}

impl<A: ?Sized, K: ?Sized, V: ?Sized, C: ?Sized> fmt::Debug for PasskeyPorts<'_, A, K, V, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasskeyPorts").finish_non_exhaustive()
    }
}

/// How a relying party's passkeys are registered and signed in with.
#[derive(Debug, Clone)]
pub struct Passkeys {
    party: RelyingParty,
    flow: Flow,
}

impl Passkeys {
    /// The passkeys of `party`.
    #[must_use]
    pub fn new(party: RelyingParty) -> Self {
        Self {
            party,
            flow: Flow::new(PASSKEY_COOKIE, "passkey"),
        }
    }

    /// Its ceremonies named in the browser by the cookie `name`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `name` is not a token.
    pub fn cookie(mut self, name: &str) -> Result<Self, SignInRefusal> {
        self.flow = self.flow.cookie(name)?;
        Ok(self)
    }

    /// Its ceremonies kept `lasts` at most, in place of
    /// [`FLOW_LASTS`](crate::FLOW_LASTS). The relying party refuses an
    /// answer past the ceremony's own lifetime all the same.
    #[must_use]
    pub fn lasts(self, lasts: Duration) -> Self {
        Self {
            flow: self.flow.lasts(lasts),
            ..self
        }
    }

    /// Its ceremonies kept below `prefix` in the store.
    #[must_use]
    pub fn prefix(self, prefix: &str) -> Self {
        Self {
            flow: self.flow.prefix(prefix),
            ..self
        }
    }

    /// The relying party.
    #[must_use]
    pub const fn party(&self) -> &RelyingParty {
        &self.party
    }

    /// A passkey's registration for `user` begun, at the time `clock`
    /// reads: its challenge drawn from `random`, the ceremony kept in
    /// `kv`, and the options the browser is handed, asking for a passkey
    /// none of `excluded` is on the same authenticator as.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where the user or the list is not one
    /// `lunarlight-webauthn` takes, [`SignInRefusal::Unrandom`] where nothing
    /// could be drawn, and [`SignInRefusal::Store`] where the store did not
    /// answer.
    pub async fn begin_registration<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        user: &User<'_>,
        excluded: &[CredentialRecord],
    ) -> Result<Asked, SignInRefusal>
    where
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let begun = self
            .party
            .begin_registration(random, clock.now(), user, excluded)
            .map_err(|error| begun(error.reason()))?;
        self.asked(kv, random, clock, begun.into_parts()).await
    }

    /// The browser's answer, `response` as its `toJSON()` writes it, to the
    /// registration its `headers` name: the passkey's record, for the
    /// application to keep with the account of `subject`.
    ///
    /// [`Notice::Passkey`] is put in the outbox for the address the person is
    /// reached at, as a passkey opens the account to whoever has it. A
    /// person who is signed in adds one with a sign-in of just now, which
    /// the application asks for with
    /// [`Session::signed_in_within`](crate::Session::signed_in_within):
    /// whoever took a session would keep the account by a passkey of theirs.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFlow`] and [`SignInRefusal::FlowExpired`] where the
    /// browser names no ceremony that stands, answered already among them;
    /// [`SignInRefusal::Passkey`] where the answer does not hold, or names a
    /// ceremony that signs in; and [`SignInRefusal::Accounts`] and
    /// [`SignInRefusal::Store`] where either did not answer.
    pub async fn finish_registration<A, K, V, C>(
        &self,
        ports: &PasskeyPorts<'_, A, K, V, C>,
        headers: &HeaderMap,
        subject: &str,
        response: &[u8],
    ) -> Result<PasskeyRegistered, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + ?Sized,
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        let told = reached(ports.contacts, subject).await?;
        let ceremony = self.taken(ports.kv, ports.clock, headers).await?;
        let response =
            RegistrationResponse::from_json(response).map_err(|error| refused(&error))?;
        let registered = self
            .party
            .register(ports.verifier, &ceremony, &response, ports.clock.now())
            .await
            .map_err(|error| refused(&error))?;
        let cleared = self.flow.cleared()?;
        tell(ports.outbox, told, |address| Notice::Passkey { address });
        Ok(PasskeyRegistered {
            registered,
            cleared,
        })
    }

    /// A sign-in by passkey begun, at the time `clock` reads: its
    /// challenge drawn from `random`, the ceremony kept in `kv`, and the
    /// options the browser is handed, asking for one of `allowed`, or for
    /// any passkey of the relying party the person chooses where none is
    /// named.
    ///
    /// The options name each passkey of `allowed`, so whoever is handed them
    /// learns that the account has them. For an address somebody typed and
    /// proved nothing of, hand none.
    ///
    /// # Errors
    ///
    /// As [`begin_registration`](Self::begin_registration) says.
    pub async fn begin_authentication<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        allowed: &[CredentialRecord],
    ) -> Result<Asked, SignInRefusal>
    where
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let begun = self
            .party
            .begin_authentication(random, clock.now(), allowed)
            .map_err(|error| begun(error.reason()))?;
        self.asked(kv, random, clock, begun.into_parts()).await
    }

    /// The browser's answer to a sign-in by passkey, as its `toJSON()`
    /// writes it, read: for the application to find the passkey's record
    /// by its [`id`](AuthenticationResponse::id) before
    /// [`finish_authentication`](Self::finish_authentication).
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Passkey`] where it is not an answer.
    pub fn answer(response: &[u8]) -> Result<AuthenticationResponse, SignInRefusal> {
        AuthenticationResponse::from_json(response).map_err(|error| refused(&error))
    }

    /// The browser's `response` to the sign-in its `headers` name,
    /// checked against the passkey's `record` through `verifier` at the
    /// time `clock` reads: the record brought up to date, for the
    /// application to keep in its place.
    ///
    /// # Errors
    ///
    /// As [`finish_registration`](Self::finish_registration) says, of a
    /// sign-in.
    pub async fn finish_authentication<K, V, C>(
        &self,
        kv: &K,
        verifier: &V,
        clock: &C,
        headers: &HeaderMap,
        response: &AuthenticationResponse,
        record: &CredentialRecord,
    ) -> Result<PasskeySignedIn, SignInRefusal>
    where
        K: Kv + ?Sized,
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        let ceremony = self.taken(kv, clock, headers).await?;
        let authenticated = self
            .party
            .authenticate(verifier, &ceremony, response, record, clock.now())
            .await
            .map_err(|error| refused(&error))?;
        Ok(PasskeySignedIn {
            authenticated,
            cleared: self.flow.cleared()?,
        })
    }

    /// The ceremony of `(options, ceremony)` kept, and what the browser
    /// is handed.
    async fn asked<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        (options, ceremony): (String, Ceremony),
    ) -> Result<Asked, SignInRefusal>
    where
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let kept = ceremony.to_json();
        let members = vec![(CEREMONY, New::Raw(&kept))];
        let cookie = self.flow.begin(kv, random, clock, members, None).await?;
        Ok(Asked { options, cookie })
    }

    /// The ceremony the browser's `headers` name, taken.
    async fn taken<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Ceremony, SignInRefusal>
    where
        K: Kv + ?Sized,
        C: Clock + ?Sized,
    {
        let taken = self.flow.take(kv, clock, headers).await?;
        let record = Record::read(taken.expose()).ok_or(SignInRefusal::NoFlow)?;
        let kept = record.raw(CEREMONY).ok_or(SignInRefusal::NoFlow)?;
        Ceremony::from_json(kept.as_bytes()).map_err(|_| SignInRefusal::NoFlow)
    }
}

/// The refusal of a ceremony `lunarlight-webauthn` would not begin.
fn begun(reason: Kind) -> SignInRefusal {
    match reason {
        Kind::Random => SignInRefusal::Unrandom,
        _ => SignInRefusal::Setting {
            what: "passkey ceremony's user or list",
        },
    }
}

/// The refusal of a browser's answer `lunarlight-webauthn` refused.
fn refused(error: &lunarlight_webauthn::Error) -> SignInRefusal {
    SignInRefusal::Passkey {
        reason: error.reason(),
    }
}

/// A ceremony begun: the options the browser is handed, and the cookie
/// that names the ceremony.
///
/// Its `Debug` shows neither: the options hold the challenge and the
/// user's names.
#[derive(Clone)]
pub struct Asked {
    options: String,
    cookie: SetCookie,
}

impl Asked {
    /// The options, as JSON the browser's
    /// `PublicKeyCredential.parseCreationOptionsFromJSON()` or
    /// `parseRequestOptionsFromJSON()` reads.
    #[must_use]
    pub fn options(&self) -> &str {
        &self.options
    }

    /// The cookie that names the ceremony.
    #[must_use]
    pub const fn cookie(&self) -> &SetCookie {
        &self.cookie
    }
}

impl fmt::Debug for Asked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Asked").finish_non_exhaustive()
    }
}

/// A passkey registered: what `lunarlight-webauthn` checked, with the
/// record to keep, and the cookie that takes the ceremony's name away from
/// the browser.
#[derive(Debug, Clone)]
pub struct PasskeyRegistered {
    registered: Registered,
    cleared: SetCookie,
}

impl PasskeyRegistered {
    /// What was registered, and the passkey's record.
    #[must_use]
    pub const fn registered(&self) -> &Registered {
        &self.registered
    }

    /// The record to keep with the user's account.
    #[must_use]
    pub fn into_record(self) -> CredentialRecord {
        self.registered.into_record()
    }

    /// The cookie that takes the ceremony's name away from the browser.
    #[must_use]
    pub const fn cleared(&self) -> &SetCookie {
        &self.cleared
    }
}

/// A sign-in by passkey that holds: the record brought up to date, and the
/// cookie that takes the ceremony's name away from the browser. Whose the
/// passkey is, is its record's [`user`](CredentialRecord::user), and the
/// application begins their session with
/// [`Sessions::start`](crate::Sessions::start), or, where an account may
/// have a second factor, with
/// [`SecondFactor::begin_with_passkey`](crate::SecondFactor::begin_with_passkey).
#[derive(Debug, Clone)]
pub struct PasskeySignedIn {
    authenticated: Authenticated,
    cleared: SetCookie,
}

impl PasskeySignedIn {
    /// What was checked, and the record brought up to date.
    #[must_use]
    pub const fn authenticated(&self) -> &Authenticated {
        &self.authenticated
    }

    /// The record brought up to date, to keep in the old one's place.
    #[must_use]
    pub fn into_record(self) -> CredentialRecord {
        self.authenticated.into_record()
    }

    /// The cookie that takes the ceremony's name away from the browser.
    #[must_use]
    pub const fn cleared(&self) -> &SetCookie {
        &self.cleared
    }
}

#[cfg(test)]
mod tests;
