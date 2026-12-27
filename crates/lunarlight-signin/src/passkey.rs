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
use lunarlight_store::{Current, Kv};
use lunarlight_webauthn::{
    Authenticated, AuthenticationResponse, Ceremony, CredentialRecord, Kind, Registered,
    RegistrationResponse, RelyingParty, User,
};

use crate::contacts::{Contacts, reached, tell};
use crate::flow::Flow;
use crate::kept::Record;
use crate::kind;
use crate::notice::Notice;
use crate::outbox::Outbox;
use crate::proven::{Proven, Proving};
use crate::refused::SignInRefusal;
use crate::session::{FRESH, Session, Sessions};

/// The cookie that names a passkey ceremony in the browser unless the
/// application names another.
pub const PASSKEY_COOKIE: &str = "__Host-passkey";

/// The member of a ceremony's record that holds the ceremony.
const CEREMONY: &str = "ceremony";

/// The member of a ceremony's record that holds whose account a passkey is
/// added to: none for a sign-up's, and for a sign-in's.
const SUBJECT: &str = "subject";

/// What setting the refusal of a user whose handle is another than the one of
/// the passkeys the account has names.
const HANDLE: &str = "added passkey's user, who is not the one of the account's others";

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
    fresh: Duration,
}

impl Passkeys {
    /// The passkeys of `party`.
    #[must_use]
    pub fn new(party: RelyingParty) -> Self {
        Self {
            party,
            flow: Flow::new(PASSKEY_COOKIE, kind::PASSKEY),
            fresh: FRESH,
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

    /// A passkey added within `fresh` of the person's sign-in, in place of
    /// [`FRESH`].
    #[must_use]
    pub const fn fresh(mut self, fresh: Duration) -> Self {
        self.fresh = fresh;
        self
    }

    /// The relying party.
    #[must_use]
    pub const fn party(&self) -> &RelyingParty {
        &self.party
    }

    /// The registration of the first passkey of `user` begun, at the time
    /// `clock` reads, for a person who signs up and whose account has no
    /// other way in: its challenge drawn from `random`, the ceremony kept in
    /// `kv`, and the options the browser is handed.
    ///
    /// An account that has a way in already is added one by
    /// [`begin_adding`](Self::begin_adding), which asks who adds it.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where the user is not one
    /// `lunarlight-webauthn` takes, [`SignInRefusal::Unrandom`] where nothing
    /// could be drawn, and [`SignInRefusal::Store`] where the store did not
    /// answer.
    pub async fn begin_sign_up<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        user: &User<'_>,
    ) -> Result<Asked, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.registering(kv, random, clock, user, (&[], None)).await
    }

    /// The registration of one more passkey begun for `user`, the person
    /// signed in to `session`, as [`begin_sign_up`](Self::begin_sign_up)
    /// begins a first one: asking for a passkey none of `excluded`, the ones
    /// they have, is on the same authenticator as.
    ///
    /// The ceremony is kept for the account `session` is of, and is finished in
    /// a session of that account alone. `user` is that account as well, its
    /// handle and its names read from what the application keeps of it and
    /// never from the request.
    ///
    /// An account has one handle, so a `user` of another than the passkeys of
    /// `excluded` have is refused. For an account that has no passkey yet
    /// there is none to hold it to, and nothing here knows which handle is
    /// whose: a wrong one opens nobody else's account, as the passkey is kept
    /// with the account of `session` and signs in to that one, but the browser
    /// lists it as the other's, and each passkey added after has to be of the
    /// same.
    ///
    /// It asks for the recent sign-in that [`finish_adding`](Self::finish_adding)
    /// does, so that nobody makes a passkey only to have it refused.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFresh`] where they signed in too long ago;
    /// [`SignInRefusal::Setting`] where `user` is not whom each of `excluded`
    /// was registered for; and as [`begin_sign_up`](Self::begin_sign_up) says,
    /// of the list too.
    pub async fn begin_adding<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        session: &Session,
        user: &User<'_>,
        excluded: &[CredentialRecord],
    ) -> Result<Asked, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        session.signed_in_within(clock, self.fresh)?;
        if excluded.iter().any(|held| held.user() != user.id()) {
            return Err(SignInRefusal::Setting { what: HANDLE });
        }
        let asked = (excluded, Some(session.subject()));
        self.registering(kv, random, clock, user, asked).await
    }

    /// The browser's answer, `response` as its `toJSON()` writes it, to the
    /// registration its `headers` name: the passkey's record, for the
    /// application to keep with the account of `subject`, which this sign-up
    /// makes.
    ///
    /// Nobody is asked to have signed in, as nobody could have. A passkey for
    /// an account that has any other way in is
    /// [`finish_adding`](Self::finish_adding)'s: by this, whoever took a
    /// session would keep the account by a passkey of theirs.
    ///
    /// [`Notice::Passkey`] is put in the outbox for the address the person is
    /// reached at, as a passkey opens the account to whoever has it. It is put
    /// there before the application keeps the record, so a person may be told
    /// of a passkey that then could not be kept, and is told of each one that
    /// was.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFlow`] and [`SignInRefusal::FlowExpired`] where the
    /// browser names no ceremony that stands, answered already and begun by
    /// [`begin_adding`](Self::begin_adding) among them;
    /// [`SignInRefusal::Passkey`] where the answer does not hold, or names a
    /// ceremony that signs in; and [`SignInRefusal::Accounts`] and
    /// [`SignInRefusal::Store`] where either did not answer.
    pub async fn finish_sign_up<A, K, V, C>(
        &self,
        ports: &PasskeyPorts<'_, A, K, V, C>,
        headers: &HeaderMap,
        subject: &str,
        response: &[u8],
    ) -> Result<PasskeyRegistered, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + Current + ?Sized,
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        self.registered(ports, headers, (subject, None), response)
            .await
    }

    /// The browser's answer to a registration, as
    /// [`finish_sign_up`](Self::finish_sign_up) reads it, for the account of
    /// the person signed in to `session`, who adds a passkey to it.
    ///
    /// They signed in within [`FRESH`], as whoever took a session is not to
    /// keep the account by a passkey of theirs. The sign-in is asked for here
    /// whatever began the ceremony, and one refused leaves the ceremony as
    /// it was.
    ///
    /// The ceremony is one [`begin_adding`](Self::begin_adding) began for the
    /// same account. So a passkey asked for in one account is added to no
    /// other, where somebody else signed in to the browser meanwhile, and nor
    /// is one of a sign-up's, whose user anybody names.
    ///
    /// `sessions` are the application's, which are asked once the answer held
    /// whether `session` stands still. So whoever is put out of an account by
    /// a reset adds no passkey by a request they sent before it. The
    /// application keeps the record at once.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFresh`] where they signed in too long ago;
    /// [`SignInRefusal::NoSession`] where `session` was ended since it was
    /// found; [`SignInRefusal::NoFlow`] where the ceremony is of another
    /// account or of a sign-up; and as [`finish_sign_up`](Self::finish_sign_up) says.
    pub async fn finish_adding<A, K, V, C>(
        &self,
        ports: &PasskeyPorts<'_, A, K, V, C>,
        sessions: &Sessions,
        headers: &HeaderMap,
        session: &Session,
        response: &[u8],
    ) -> Result<PasskeyRegistered, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + Current + ?Sized,
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        session.signed_in_within(ports.clock, self.fresh)?;
        let subject = session.subject();
        let adding = Some((sessions, session));
        self.registered(ports, headers, (subject, adding), response)
            .await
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
    /// As [`begin_sign_up`](Self::begin_sign_up) says, of the list.
    pub async fn begin_authentication<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        allowed: &[CredentialRecord],
    ) -> Result<Asked, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let begun = self
            .party
            .begin_authentication(random, clock.now(), allowed)
            .map_err(|error| begun(error.reason()))?;
        self.asked(kv, random, clock, begun.into_parts(), None)
            .await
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
    /// application to keep in its place, and who signed in.
    ///
    /// `proving` is the account the application keeps the record with, as
    /// [`Sessions::proving`](crate::Sessions::proving) answers it. The record
    /// is read after it, where the application takes passkeys away as it ends
    /// an account's sessions.
    ///
    /// # Errors
    ///
    /// As [`finish_sign_up`](Self::finish_sign_up) says, of a
    /// sign-in.
    pub async fn finish_authentication<K, V, C>(
        &self,
        kv: &K,
        verifier: &V,
        clock: &C,
        headers: &HeaderMap,
        response: &AuthenticationResponse,
        (proving, record): (Proving, &CredentialRecord),
    ) -> Result<PasskeySignedIn, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        let (ceremony, _) = self.taken(kv, clock, headers).await?;
        let authenticated = self
            .party
            .authenticate(verifier, &ceremony, response, record, clock.now())
            .await
            .map_err(|error| refused(&error))?;
        Ok(PasskeySignedIn {
            authenticated,
            proven: proving.held(),
            cleared: self.flow.cleared()?,
        })
    }

    /// A registration begun for `user`, on no authenticator that holds one
    /// of `excluded`, for the account of `adding` where one is added to.
    async fn registering<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        user: &User<'_>,
        (excluded, adding): (&[CredentialRecord], Option<&str>),
    ) -> Result<Asked, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let begun = self
            .party
            .begin_registration(random, clock.now(), user, excluded)
            .map_err(|error| begun(error.reason()))?;
        self.asked(kv, random, clock, begun.into_parts(), adding)
            .await
    }

    /// The registration the browser's `headers` name, answered by `response`
    /// for the account of `subject`, whose person is told of it: one that was
    /// begun for the account of the session `adding` names, which stands still
    /// once the answer held, or for none.
    async fn registered<A, K, V, C>(
        &self,
        ports: &PasskeyPorts<'_, A, K, V, C>,
        headers: &HeaderMap,
        (subject, adding): (&str, Option<(&Sessions, &Session)>),
        response: &[u8],
    ) -> Result<PasskeyRegistered, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + Current + ?Sized,
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        let told = reached(ports.contacts, subject).await?;
        let (ceremony, begun_for) = self.taken(ports.kv, ports.clock, headers).await?;
        if begun_for.as_deref() != adding.map(|(_, session)| session.subject()) {
            return Err(SignInRefusal::NoFlow);
        }
        let response =
            RegistrationResponse::from_json(response).map_err(|error| refused(&error))?;
        let registered = self
            .party
            .register(ports.verifier, &ceremony, &response, ports.clock.now())
            .await
            .map_err(|error| refused(&error))?;
        if let Some((sessions, session)) = adding {
            sessions.stands(ports.kv, session).await?;
        }
        let cleared = self.flow.cleared()?;
        tell(ports.outbox, told, |to| Notice::Passkey { to });
        Ok(PasskeyRegistered {
            registered,
            cleared,
        })
    }

    /// The ceremony of `(options, ceremony)` kept, with whose account a
    /// passkey is added to where one is, and what the browser is handed.
    async fn asked<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        (options, ceremony): (String, Ceremony),
        adding: Option<&str>,
    ) -> Result<Asked, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let kept = ceremony.to_json();
        let mut members = vec![(CEREMONY, New::Raw(&kept))];
        members.extend(adding.map(|subject| (SUBJECT, New::String(subject))));
        let cookie = self.flow.begin(kv, random, clock, members, None).await?;
        Ok(Asked { options, cookie })
    }

    /// The ceremony the browser's `headers` name, taken, and whose account a
    /// passkey is added to by it, where one is.
    async fn taken<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<(Ceremony, Option<String>), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let taken = self.flow.take(kv, clock, headers).await?;
        let record = Record::read(taken.expose()).ok_or(SignInRefusal::NoFlow)?;
        let kept = record.raw(CEREMONY).ok_or(SignInRefusal::NoFlow)?;
        let ceremony = Ceremony::from_json(kept.as_bytes()).map_err(|_| SignInRefusal::NoFlow)?;
        Ok((ceremony, record.text(SUBJECT).map(str::to_owned)))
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
/// passkey is, is the account the application kept its record with, which it
/// found by the record's id: the record's [`user`](CredentialRecord::user) is
/// the handle a registration was begun with, and says no more than that. The
/// application begins their session with
/// [`Sessions::start`](crate::Sessions::start), or, where an account may
/// have a second factor, with
/// [`SecondFactor::begin_with_passkey`](crate::SecondFactor::begin_with_passkey).
#[derive(Debug, Clone)]
pub struct PasskeySignedIn {
    authenticated: Authenticated,
    proven: Proven,
    cleared: SetCookie,
}

impl PasskeySignedIn {
    /// Who signed in, whom a session is begun for.
    #[must_use]
    pub const fn proven(&self) -> &Proven {
        &self.proven
    }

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
