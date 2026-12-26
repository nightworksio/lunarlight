//! A second factor: a sign-in confirmed by a code of an authenticator app,
//! or by a recovery code.
//!
//! The codes are TOTP's (RFC 6238), worked out by `lunarlight-token`. What
//! is here is what they need of the store: that a code is taken once, that
//! wrong ones are counted by account, that the secret is sealed at rest,
//! and the half sign-in a person is in while they look at their phone.
//!
//! A half sign-in is no session. It has a cookie and a record of its own,
//! says whose password held, and is answered by a code and nothing
//! else; the session is begun once the code holds, under an id drawn then.
//! It is ended by its time, by a code that holds, and by whatever ends its
//! subject's sessions, a password reset among them.
//!
//! What is expected of it is NIST SP 800-63B (revision 4) and OWASP's
//! Multifactor Authentication Cheat Sheet: a code is accepted once (NIST,
//! section 3.1.4.2); a hundred wrong ones in a row turn the app off for the
//! account (section 3.2.2); a kept code of 112 bits or more is hashed and
//! needs no salt (section 3.1.2.2); and a change to what proves an account
//! asks for a sign-in of just before (OWASP's ASVS 5.0, 7.5.1).

use std::fmt;
use std::time::Duration;

use http::{HeaderMap, Response};
use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_crypto::{Sealer, Sealing, SharedKey};
use lunarlight_http::SetCookie;
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::{Kv, Limit, Rate};
use lunarlight_token::{TOTP_SECRET_BYTES, Totp};

use crate::contacts::{Contacts, reached, tell};
use crate::cookie;
use crate::flow::{Flow, Held};
use crate::kept::{self, CONTENDED, Place, Record, TRIES};
use crate::limited::{self, by_subject};
use crate::notice::Notice;
use crate::outbox::Outbox;
#[cfg(feature = "passkey")]
use crate::passkey::PasskeySignedIn;
use crate::refused::{SignInRefusal, stored};
use crate::session::{Session, Sessions, Started};

mod factor;
mod recovery;

use factor::{Factor, Pending};
use recovery::Recovery;
pub use recovery::{RECOVERY_BYTES, RECOVERY_CODES, RecoveryCodes};

/// The cookie that names a half sign-in in the browser unless the
/// application names another.
pub const FACTOR_COOKIE: &str = "__Host-second-factor";

/// How long a half sign-in stands unless the application says: long enough
/// to find a phone, and short enough that a password typed and walked away
/// from is soon of no use.
pub const HALF_LASTS: Duration = Duration::from_mins(5);

/// How long the secret an enrolment showed waits for its first code.
pub const ENROL_LASTS: Duration = Duration::from_mins(10);

/// How long ago, at most, a person signed in who changes their second
/// factor, unless the application says.
pub const FRESH: Duration = Duration::from_mins(10);

/// The most wrong codes of an app in a row before its codes are taken no
/// more, as NIST SP 800-63B (section 3.2.2) bounds them. A recovery code
/// that holds counts them from none again.
pub const MOST_WRONG: u32 = 100;

/// The fewest bytes of the key a secret is sealed under: 256 bits, as many
/// as the cipher's.
pub const FEWEST_SEALING_BYTES: usize = 32;

/// What a secret is sealed for: a key the application seals other values
/// under opens none of them as this, nor this as one of them.
const PURPOSE: &str = "lunarlight-signin.second-factor.v1";

/// What setting the refusal of a key that seals nothing names.
const SEALING: &str = "second factor's sealing key";

/// What setting the refusal of an issuer no app lists names.
const ISSUER: &str = "second factor's issuer";

/// What setting the refusal of an account's name no app lists names.
const ACCOUNT: &str = "second factor's account name";

/// What setting the refusal of a record that cannot be read names.
const KEPT: &str = "account's kept second factor";

/// The member of a half sign-in's record that holds whose it is.
const SUBJECT: &str = "subject";

/// The member of a half sign-in's record that holds the number its subject's
/// sessions were begun under as it was.
const EPOCH: &str = "epoch";

/// The ports a second factor's work is done through, as a handler holds
/// them in its context: where a person is told of a change and what sends
/// it, the store, what seals the secret, the source of secrets and codes,
/// and the clock.
///
/// Its `Debug` shows none of them.
pub struct FactorPorts<'p, A: ?Sized, K: ?Sized, S: ?Sized, R: ?Sized, C: ?Sized> {
    /// Where the person of an account is reached.
    pub contacts: &'p A,
    /// Where what they are told waits until the request was answered.
    pub outbox: &'p Outbox,
    /// What a secret is sealed and opened through.
    pub sealer: &'p S,
    /// The store a factor, a half sign-in and a limit's count are kept in.
    pub kv: &'p K,
    /// Where a secret, a recovery code and an id are drawn from.
    pub random: &'p R,
    /// The time a code is worked out at, and a half sign-in ends at.
    pub clock: &'p C,
}

impl<A: ?Sized, K: ?Sized, S: ?Sized, R: ?Sized, C: ?Sized> fmt::Debug
    for FactorPorts<'_, A, K, S, R, C>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FactorPorts").finish_non_exhaustive()
    }
}

/// How an application's second factor is kept and asked for: the key its
/// secrets are sealed under, the name an app lists it by, how long a half
/// sign-in stands, how many codes an account is let try, and where in the
/// store its records are.
///
/// Its `Debug` shows neither the keys nor what is kept by them.
#[derive(Clone)]
pub struct SecondFactor {
    issuer: String,
    /// The sessions a sign-in begins, which say where a factor is kept.
    sessions: Sessions,
    /// The key secrets are sealed under.
    sealing: SharedKey,
    /// Those they were sealed under before.
    older: Vec<SharedKey>,
    fresh: Duration,
    codes: Limit,
    recoveries: Limit,
    limits: Vec<String>,
    pending: Place,
    half: Flow,
}

impl SecondFactor {
    /// The second factor of the application an authenticator app lists as
    /// `issuer`, each secret sealed under `key` and bound to its account:
    /// sealed for one account, it opens for no other.
    ///
    /// Each account is let five codes at once and one more every five
    /// minutes, whichever addresses they come from, and recovery codes
    /// alike, counted apart. A half sign-in stands [`HALF_LASTS`] in the
    /// cookie [`FACTOR_COOKIE`], and a change to the factor asks for a
    /// sign-in within [`FRESH`]. All of these are kept below
    /// [`PREFIX`](crate::PREFIX) in the store.
    ///
    /// `sessions` are the application's, set as they are where a request's
    /// is found. An account's factor is kept beside them, where
    /// [`Sessions::start`] looks for it, so that no sign-in passes it by.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `issuer` is not 1 to 128 bytes with
    /// no `:`, or `key` is shorter than [`FEWEST_SEALING_BYTES`].
    pub fn new(issuer: &str, key: SharedKey, sessions: Sessions) -> Result<Self, SignInRefusal> {
        // An app lists the issuer in the address it reads, which is asked
        // of a secret that is nobody's.
        Totp::new(Secret::new(vec![0; TOTP_SECRET_BYTES]))
            .and_then(|nobodys| nobodys.uri(issuer, ACCOUNT))
            .map_err(|_| SignInRefusal::Setting { what: ISSUER })?;
        let rate = Rate::every(Duration::from_mins(5)).burst(5);
        Ok(Self {
            issuer: issuer.to_owned(),
            sessions,
            sealing: strong(key)?,
            older: Vec::new(),
            fresh: FRESH,
            codes: Limit::new("second-factor-code", rate),
            recoveries: Limit::new("second-factor-recovery", rate),
            limits: limited::below(crate::PREFIX),
            pending: Place::new(crate::PREFIX, "second-factor-enrolment"),
            half: Flow::new(FACTOR_COOKIE, "half-sign-in").lasts(HALF_LASTS),
        })
    }

    /// The same, secrets sealed under `key` before opened too: for a key
    /// that was replaced. A secret is sealed under the new one as its
    /// holder next gives a code, and the old key is let go once nobody's is
    /// sealed under it.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `key` is shorter than
    /// [`FEWEST_SEALING_BYTES`].
    pub fn sealed_before(mut self, key: SharedKey) -> Result<Self, SignInRefusal> {
        self.older.push(strong(key)?);
        Ok(self)
    }

    /// The same, its half sign-ins named in the browser by the cookie
    /// `name`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `name` is not a token.
    pub fn cookie(self, name: &str) -> Result<Self, SignInRefusal> {
        Ok(Self {
            half: self.half.cookie(name)?,
            ..self
        })
    }

    /// The same, a half sign-in standing `lasts`.
    #[must_use]
    pub fn lasts(self, lasts: Duration) -> Self {
        Self {
            half: self.half.lasts(lasts),
            ..self
        }
    }

    /// The same, a change to the factor asking for a sign-in within
    /// `fresh`.
    #[must_use]
    pub const fn fresh(mut self, fresh: Duration) -> Self {
        self.fresh = fresh;
        self
    }

    /// The same, each account held to `rate` in the codes tried for it,
    /// right or wrong, and in its recovery codes alike.
    #[must_use]
    pub fn guesses(mut self, rate: Rate) -> Self {
        self.codes = limited::rated(&self.codes, rate);
        self.recoveries = limited::rated(&self.recoveries, rate);
        self
    }

    /// The same, kept below `prefix` in the store, beside what else the
    /// application keeps there.
    #[must_use]
    pub fn prefix(self, prefix: &str) -> Self {
        Self {
            limits: limited::below(prefix),
            pending: self.pending.below(prefix),
            half: self.half.prefix(prefix),
            ..self
        }
    }

    /// What follows for `subject`, whose first factor just held: a session
    /// begun, as [`Sessions::start`] begins one, where the account has no
    /// second factor, and a half sign-in where it has one.
    ///
    /// The session the browser carried is left as it is until the second
    /// factor holds.
    ///
    /// # Errors
    ///
    /// As [`Sessions::start`] says, but of a second factor.
    pub async fn begin<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        headers: &HeaderMap,
        subject: &str,
    ) -> Result<SignInStep, SignInRefusal>
    where
        A: ?Sized,
        K: Kv + ?Sized,
        S: ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let (kv, random, clock) = (ports.kv, ports.random, ports.clock);
        if self.sessions.factor(kv, subject).await?.is_none() {
            let started = self.waive(ports, headers, subject).await?;
            return Ok(SignInStep::SignedIn(Box::new(started)));
        }
        let epoch = self.sessions.under(kv, subject).await?.to_string();
        let members = vec![
            (SUBJECT, New::String(subject)),
            (EPOCH, New::Number(&epoch)),
        ];
        let cookie = self.half.begin(kv, random, clock, members, None).await?;
        Ok(SignInStep::Half(HalfSignedIn { cookie }))
    }

    /// What follows for `subject`, whose passkey just signed them in as
    /// `signed_in` says: a session begun where the passkey's authenticator
    /// checked the person, by a fingerprint or a PIN, as that is two factors
    /// in one (NIST SP 800-63B, section 3.1.7), and what
    /// [`begin`](Self::begin) answers where it did not.
    ///
    /// `subject` is the account the application keeps the passkey's record
    /// with.
    ///
    /// # Errors
    ///
    /// As [`Sessions::start`] says, but of a second factor.
    #[cfg(feature = "passkey")]
    pub async fn begin_with_passkey<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        headers: &HeaderMap,
        subject: &str,
        signed_in: &PasskeySignedIn,
    ) -> Result<SignInStep, SignInRefusal>
    where
        A: ?Sized,
        K: Kv + ?Sized,
        S: ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        if !signed_in.authenticated().user_verified() {
            return self.begin(ports, headers, subject).await;
        }
        let started = self.waive(ports, headers, subject).await?;
        Ok(SignInStep::SignedIn(Box::new(started)))
    }

    /// `subject` signed in and asked for no code, whether they have a second
    /// factor or not: for a sign-in that was of two factors elsewhere, as at
    /// a company's sign-in server that asked for its own.
    ///
    /// It is the one way past the code, so an application writes it where
    /// it can say why. A provider that only checked a password is none:
    /// hand its person to [`begin`](Self::begin).
    ///
    /// # Errors
    ///
    /// As [`Sessions::start`] says, but of a second factor.
    pub async fn waive<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        headers: &HeaderMap,
        subject: &str,
    ) -> Result<Started, SignInRefusal>
    where
        A: ?Sized,
        K: Kv + ?Sized,
        S: ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.sessions
            .start_proven(ports.kv, ports.random, ports.clock, headers, subject)
            .await
    }

    /// Whom the half sign-in the request's `headers` name is of: for the
    /// page that asks for the code. It opens nothing else.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFlow`] where they name none that stands, one
    /// begun before its subject's sessions were last all ended among
    /// them; [`SignInRefusal::FlowExpired`] where its time is up; and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub async fn waiting<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<String, SignInRefusal>
    where
        K: Kv + ?Sized,
        C: Clock + ?Sized,
    {
        let (_, subject, _) = self.half_of(kv, clock, headers).await?;
        Ok(subject)
    }

    /// The half sign-in the request's `headers` name confirmed by `code`,
    /// of the person's authenticator app: a session begun under a new id,
    /// and the session the browser carried ended.
    ///
    /// The code is counted against the account before it is looked at, right
    /// or wrong. One that holds is taken: neither it nor one of an earlier
    /// step holds again, whoever carries it. A wrong one leaves the half
    /// sign-in as it was, to be tried again.
    ///
    /// # Errors
    ///
    /// As [`waiting`](Self::waiting) says; [`SignInRefusal::SecondFactor`]
    /// where the code does not hold, was taken, or is of a step before one
    /// that was; [`SignInRefusal::Throttled`] past the account's codes, and
    /// with no wait once [`MOST_WRONG`] in a row were wrong, after which a
    /// recovery code alone signs in; [`SignInRefusal::Unrandom`] where no id
    /// could be drawn; and [`SignInRefusal::Setting`] where the secret opens
    /// under no key.
    pub async fn answer<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        headers: &HeaderMap,
        code: &Secret<String>,
    ) -> Result<FactorHeld, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + ?Sized,
        S: Sealer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.finish(ports, headers, &Given::Code(code)).await
    }

    /// The half sign-in the request's `headers` name confirmed by one of
    /// the recovery codes the person kept, which is spent: as
    /// [`answer`](Self::answer) confirms one by a code.
    ///
    /// [`Notice::RecoveryUsed`] is put in the outbox for the person, who may
    /// not be the one who used it.
    ///
    /// The app stays the account's second factor. Whoever lost it turns it
    /// off, or enrols another, in the session this begins.
    ///
    /// # Errors
    ///
    /// As [`answer`](Self::answer) says, but that no number of wrong ones
    /// turns recovery codes off: each has 112 bits; and
    /// [`SignInRefusal::Accounts`] where the contacts did not answer, the
    /// code then not spent.
    pub async fn recover<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        headers: &HeaderMap,
        code: &Secret<String>,
    ) -> Result<FactorHeld, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + ?Sized,
        S: Sealer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.finish(ports, headers, &Given::Recovery(code)).await
    }

    /// An authenticator app enrolled for the account `session` is of, which
    /// the app lists as `account`, such as its address: a secret drawn and
    /// shown once, which is no second factor until
    /// [`confirm`](Self::confirm) is given a first code of it.
    ///
    /// One enrolled before stands until then, so a person moves to another
    /// phone without a moment with none. Enrolling again before the first
    /// code replaces the secret shown.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFresh`] where the person signed in too long ago;
    /// [`SignInRefusal::Setting`] where `account` is not 1 to 128 bytes with
    /// no `:`; [`SignInRefusal::Unrandom`] where nothing could be drawn or
    /// sealed; and [`SignInRefusal::Store`] where the store did not answer.
    pub async fn enrol<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        session: &Session,
        account: &str,
    ) -> Result<Enrolling, SignInRefusal>
    where
        A: ?Sized,
        K: Kv + ?Sized,
        S: Sealer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.just_signed_in(ports.clock, session)?;
        let subject = session.subject();
        let totp = Totp::draw(ports.random).map_err(|_| SignInRefusal::Unrandom)?;
        let uri = totp.uri(&self.issuer, account);
        let uri = uri.map_err(|_| SignInRefusal::Setting { what: ACCOUNT })?;
        let pending = Pending {
            sealed: self.sealed(ports.sealer, subject, &totp).await?,
            expires: whole_second(ports.clock.now()).saturating_add(whole_seconds(ENROL_LASTS)),
        };
        kept::put_over(
            ports.kv,
            &self.pending.of_token(subject),
            &pending.written(),
        )
        .await?;
        Ok(Enrolling {
            secret: totp.base32(),
            uri,
        })
    }

    /// The enrolment of the account `session` is of held by `code`, the
    /// first of the app that was shown its secret: from here on a sign-in to
    /// the account asks for one. The recovery codes are drawn, to be shown
    /// this once, and the session is begun again under a new id, as
    /// [`Sessions::rotate`] begins it.
    ///
    /// [`Notice::FactorOn`] is put in the outbox for the person.
    ///
    /// A wrong code leaves the enrolment as it was. It is not counted:
    /// whoever tries was just shown the secret, and guesses at nothing.
    ///
    /// The person's other sessions stand. An application offers to end them
    /// (OWASP's ASVS 5.0, 7.4.3) with [`Sessions::end_others`].
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFactor`] where no enrolment waits, or it was begun
    /// longer ago than [`ENROL_LASTS`]; [`SignInRefusal::SecondFactor`]
    /// where the code does not hold; [`SignInRefusal::Unrandom`] where
    /// nothing could be drawn; [`SignInRefusal::Setting`] where the secret
    /// opens under no key; and [`SignInRefusal::Accounts`] and
    /// [`SignInRefusal::Store`] where either did not answer.
    pub async fn confirm<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        session: &Session,
        code: &Secret<String>,
    ) -> Result<Enrolled, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + ?Sized,
        S: Sealer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let subject = session.subject();
        let key = self.pending.of_token(subject);
        let stamped = kept::read(ports.kv, &key).await?;
        let stamped = stamped.ok_or(SignInRefusal::NoFactor)?;
        let pending = Pending::read(&stamped.value).ok_or(SignInRefusal::NoFactor)?;
        if whole_second(ports.clock.now()) >= pending.expires {
            return Err(SignInRefusal::NoFactor);
        }
        let (totp, _) = self.opened(ports.sealer, subject, &pending.sealed).await?;
        let step = held_at(&totp, ports.clock, code, None)?.ok_or(SignInRefusal::SecondFactor)?;
        let (codes, recovery) = Recovery::drawn(ports.random)?;
        let told = reached(ports.contacts, subject).await?;
        // Taken before the factor is kept, so of two requests that carry
        // the first code one is shown recovery codes, and they are the ones
        // that hold.
        let taken = ports.kv.delete_if(&key, stamped.versionstamp).await;
        if !taken.map_err(|error| stored(&error))? {
            return Err(SignInRefusal::NoFactor);
        }
        let factor = Factor {
            sealed: pending.sealed,
            step,
            wrong: 0,
            recovery,
        };
        let place = self.sessions.factor_key(subject);
        kept::put_over(ports.kv, &place, &factor.written()).await?;
        tell(ports.outbox, told, |address| Notice::FactorOn { address });
        let started = self
            .sessions
            .rotate(ports.kv, ports.random, ports.clock, session)
            .await?;
        Ok(Enrolled { started, codes })
    }

    /// The second factor of the account `session` is of turned off, its
    /// recovery codes with it, and the session begun again under a new id.
    /// An account that has none is left as it is, and its person is told
    /// nothing; any other is sent [`Notice::FactorOff`].
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFresh`] where the person signed in too long ago;
    /// [`SignInRefusal::Store`] where the store did not answer, the factor
    /// then turned off or not; [`SignInRefusal::Accounts`] where the
    /// contacts did not answer, and it was not; and
    /// [`SignInRefusal::Unrandom`] where no id could be drawn.
    pub async fn turn_off<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        session: &Session,
    ) -> Result<Started, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + ?Sized,
        S: ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.just_signed_in(ports.clock, session)?;
        let subject = session.subject();
        if self.sessions.factor(ports.kv, subject).await?.is_some() {
            let told = reached(ports.contacts, subject).await?;
            kept::gone(ports.kv, &self.sessions.factor_key(subject)).await?;
            tell(ports.outbox, told, |address| Notice::FactorOff { address });
        }
        self.sessions
            .rotate(ports.kv, ports.random, ports.clock, session)
            .await
    }

    /// New recovery codes for the account `session` is of, to be shown this
    /// once: those it had open nothing any more, and the person is sent
    /// [`Notice::RecoveryCodes`].
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFresh`] where the person signed in too long ago;
    /// [`SignInRefusal::NoFactor`] where the account has no second factor;
    /// [`SignInRefusal::Unrandom`] where nothing could be drawn;
    /// [`SignInRefusal::Setting`] where what is kept cannot be read; and
    /// [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where either
    /// did not answer.
    pub async fn renew<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        session: &Session,
    ) -> Result<RecoveryCodes, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + ?Sized,
        S: ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.just_signed_in(ports.clock, session)?;
        let subject = session.subject();
        let key = self.sessions.factor_key(subject);
        let (codes, recovery) = Recovery::drawn(ports.random)?;
        let told = reached(ports.contacts, subject).await?;
        for _ in 0..TRIES {
            let stamped = kept::read(ports.kv, &key).await?;
            let stamped = stamped.ok_or(SignInRefusal::NoFactor)?;
            let factor = Factor {
                recovery: recovery.clone(),
                ..Factor::kept(&stamped.value)?
            };
            let stamp = Some(stamped.versionstamp);
            if kept::written(ports.kv, &key, &factor.written(), stamp).await? {
                tell(ports.outbox, told, |address| Notice::RecoveryCodes {
                    address,
                });
                return Ok(codes);
            }
        }
        Err(CONTENDED)
    }

    /// The second factor the account of `subject` has, or none: for the
    /// page a person sees to it on.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Store`] where the store did not answer, and
    /// [`SignInRefusal::Setting`] where what is kept cannot be read.
    pub async fn of<K>(&self, kv: &K, subject: &str) -> Result<Option<FactorKept>, SignInRefusal>
    where
        K: Kv + ?Sized,
    {
        let Some(stamped) = self.sessions.factor(kv, subject).await? else {
            return Ok(None);
        };
        let factor = Factor::kept(&stamped.value)?;
        Ok(Some(FactorKept {
            recovery_left: factor.recovery.left(),
            app_off: factor.wrong >= MOST_WRONG,
        }))
    }

    /// The half sign-in the request's `headers` name confirmed by `given`.
    async fn finish<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        headers: &HeaderMap,
        given: &Given<'_>,
    ) -> Result<FactorHeld, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + ?Sized,
        S: Sealer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let (kv, random, clock) = (ports.kv, ports.random, ports.clock);
        let (half, subject, epoch) = self.half_of(kv, clock, headers).await?;
        let limit = match given {
            Given::Code(_) => &self.codes,
            Given::Recovery(_) => &self.recoveries,
        };
        let counted = by_subject(&subject);
        limited::held(kv, clock, &self.limits, &[(limit, counted.as_str())]).await?;
        let told = match given {
            Given::Code(_) => None,
            Given::Recovery(_) => reached(ports.contacts, &subject).await?,
        };
        let recovery_left = self.spend(ports, &subject, given).await?;
        tell(ports.outbox, told, |address| Notice::RecoveryUsed {
            address,
        });
        Flow::end(kv, &half).await?;
        // Under the half sign-in's own number: a password reset while the
        // code was judged ends this session as it ends the half sign-in.
        let started = self
            .sessions
            .start_under(kv, random, clock, headers, (&subject, epoch))
            .await?;
        Ok(FactorHeld {
            started,
            cleared: self.half.cleared()?,
            recovery_left,
        })
    }

    /// `given` held to the factor of `subject` and spent, and how many
    /// recovery codes are left. What it changes, a step taken, a wrong code
    /// counted or a recovery code gone, is written over what it was judged
    /// by alone, and judged again where another request wrote first: so of
    /// two requests that carry one code, one is let in, and no wrong one
    /// goes uncounted.
    async fn spend<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        subject: &str,
        given: &Given<'_>,
    ) -> Result<usize, SignInRefusal>
    where
        A: ?Sized,
        K: Kv + ?Sized,
        S: Sealer + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        let key = self.sessions.factor_key(subject);
        for _ in 0..TRIES {
            let stamped = kept::read(ports.kv, &key).await?;
            // Turned off since the half sign-in was begun, which then says
            // no more than that a password held: the sign-in is begun again.
            let stamped = stamped.ok_or(SignInRefusal::NoFlow)?;
            let mut factor = Factor::kept(&stamped.value)?;
            let holds = match given {
                Given::Recovery(code) => factor.recovery.spend(code),
                Given::Code(code) => self.takes(ports, subject, &mut factor, code).await?,
            };
            factor.wrong = match (holds, given) {
                (true, _) => 0,
                (false, Given::Code(_)) => factor.wrong.saturating_add(1),
                (false, Given::Recovery(_)) => factor.wrong,
            };
            let stamp = Some(stamped.versionstamp);
            if kept::written(ports.kv, &key, &factor.written(), stamp).await? {
                return if holds {
                    Ok(factor.recovery.left())
                } else {
                    Err(SignInRefusal::SecondFactor)
                };
            }
        }
        Err(CONTENDED)
    }

    /// Whether `code` holds for `factor`, whose step it then is, its secret
    /// sealed under the key secrets are sealed under.
    async fn takes<A, K, S, R, C>(
        &self,
        ports: &FactorPorts<'_, A, K, S, R, C>,
        subject: &str,
        factor: &mut Factor,
        code: &Secret<String>,
    ) -> Result<bool, SignInRefusal>
    where
        A: ?Sized,
        K: ?Sized,
        S: Sealer + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        if factor.wrong >= MOST_WRONG {
            return Err(SignInRefusal::Throttled { wait: None });
        }
        let (totp, older) = self.opened(ports.sealer, subject, &factor.sealed).await?;
        let Some(step) = held_at(&totp, ports.clock, code, Some(factor.step))? else {
            return Ok(false);
        };
        factor.step = step;
        if older {
            factor.sealed = self.sealed(ports.sealer, subject, &totp).await?;
        }
        Ok(true)
    }

    /// The half sign-in the request's `headers` name, held, whose it is,
    /// and the number its subject's sessions are begun under, which is the
    /// one it was begun under.
    async fn half_of<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<(Held, String, i64), SignInRefusal>
    where
        K: Kv + ?Sized,
        C: Clock + ?Sized,
    {
        let half = self.half.hold(kv, clock, headers).await?;
        let read = Record::read(half.record())
            .and_then(|record| Some((record.text(SUBJECT)?.to_owned(), record.number(EPOCH)?)));
        let (subject, epoch) = read.ok_or(SignInRefusal::NoFlow)?;
        // The password that held may be the one a reset has replaced.
        if self.sessions.under(kv, &subject).await? == epoch {
            Ok((half, subject, epoch))
        } else {
            Err(SignInRefusal::NoFlow)
        }
    }

    /// That whoever holds `session` signed in lately enough to change what
    /// their account is proven by.
    fn just_signed_in<C>(&self, clock: &C, session: &Session) -> Result<(), SignInRefusal>
    where
        C: Clock + ?Sized,
    {
        let since = whole_second(clock.now()).saturating_sub(session.created());
        if since < whole_seconds(self.fresh) {
            Ok(())
        } else {
            Err(SignInRefusal::NotFresh)
        }
    }

    /// The secret of `totp` sealed for `subject`.
    async fn sealed<S>(
        &self,
        sealer: &S,
        subject: &str,
        totp: &Totp,
    ) -> Result<Vec<u8>, SignInRefusal>
    where
        S: Sealer + ?Sized,
    {
        let sealing = Sealing::new(PURPOSE, subject.as_bytes());
        let secret = totp.base32();
        sealer
            .seal(&self.sealing, sealing, secret.expose().as_bytes())
            .await
            .map_err(|_| SignInRefusal::Unrandom)
    }

    /// The secret `kept` holds for `subject`, and whether it was sealed
    /// under a key replaced since.
    async fn opened<S>(
        &self,
        sealer: &S,
        subject: &str,
        kept: &[u8],
    ) -> Result<(Totp, bool), SignInRefusal>
    where
        S: Sealer + ?Sized,
    {
        let older = self.older.iter().map(|key| (key, true));
        for (key, older) in std::iter::once((&self.sealing, false)).chain(older) {
            let sealing = Sealing::new(PURPOSE, subject.as_bytes());
            if let Ok(opened) = sealer.open(key, sealing, kept).await {
                let secret = std::str::from_utf8(opened.expose()).ok();
                let totp = secret.and_then(|secret| Totp::from_base32(secret).ok());
                let totp = totp.ok_or(SignInRefusal::Setting { what: KEPT })?;
                return Ok((totp, older));
            }
        }
        Err(SignInRefusal::Setting { what: SEALING })
    }
}

impl fmt::Debug for SecondFactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecondFactor")
            .field("issuer", &self.issuer)
            .finish_non_exhaustive()
    }
}

/// What a person gives in answer to a half sign-in.
enum Given<'g> {
    /// A code of their app.
    Code(&'g Secret<String>),
    /// One of their recovery codes.
    Recovery(&'g Secret<String>),
}

/// `key`, where it is long enough to seal under.
fn strong(key: SharedKey) -> Result<SharedKey, SignInRefusal> {
    if key.secret().expose().len() < FEWEST_SEALING_BYTES {
        return Err(SignInRefusal::Setting { what: SEALING });
    }
    Ok(key)
}

/// The step `code` holds at past `after`, typed as an app shows it: in one
/// piece, or in groups with a space between them.
fn held_at<C: Clock + ?Sized>(
    totp: &Totp,
    clock: &C,
    code: &Secret<String>,
    after: Option<u64>,
) -> Result<Option<u64>, SignInRefusal> {
    let typed: Secret<String> = Secret::new(code.expose().replace(' ', ""));
    totp.check(clock, typed.expose(), after)
        .map_err(|_| SignInRefusal::Setting { what: KEPT })
}

/// What follows a first factor that held.
#[derive(Debug, Clone)]
pub enum SignInStep {
    /// The account has no second factor, and its holder is signed in.
    SignedIn(Box<Started>),
    /// The account has one: its holder is asked for a code, and is not
    /// signed in.
    Half(HalfSignedIn),
}

impl SignInStep {
    /// `response`, setting the cookie of the session or of the half
    /// sign-in.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`], which no cookie this crate makes is.
    pub fn set<B>(&self, response: &mut Response<B>) -> Result<(), SignInRefusal> {
        match self {
            Self::SignedIn(started) => started.set(response),
            Self::Half(half) => cookie::set(response, &half.cookie, "flow's cookie"),
        }
    }
}

/// A half sign-in begun: its cookie, which opens no route that asks for a
/// session. Its `Debug` shows nothing of it.
#[derive(Clone)]
pub struct HalfSignedIn {
    cookie: SetCookie,
}

impl HalfSignedIn {
    /// The cookie that names it, which the answer to the first factor sets.
    #[must_use]
    pub const fn cookie(&self) -> &SetCookie {
        &self.cookie
    }
}

impl fmt::Debug for HalfSignedIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HalfSignedIn").finish_non_exhaustive()
    }
}

/// A sign-in whose second factor held.
#[derive(Debug, Clone)]
pub struct FactorHeld {
    started: Started,
    cleared: SetCookie,
    recovery_left: usize,
}

impl FactorHeld {
    /// The session begun.
    #[must_use]
    pub const fn started(&self) -> &Started {
        &self.started
    }

    /// The cookie that takes the half sign-in's name away from the browser.
    #[must_use]
    pub const fn cleared(&self) -> &SetCookie {
        &self.cleared
    }

    /// How many recovery codes the person has left: for the page to say
    /// after one was used, and to ask for new ones where few are.
    #[must_use]
    pub const fn recovery_left(&self) -> usize {
        self.recovery_left
    }

    /// `response`, setting the session's cookie and taking the half
    /// sign-in's away.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`], which no cookie this crate makes is.
    pub fn set<B>(&self, response: &mut Response<B>) -> Result<(), SignInRefusal> {
        self.started.set(response)?;
        cookie::set(response, &self.cleared, "flow's cookie")
    }
}

/// An authenticator app being enrolled: the secret, shown this once.
#[derive(Debug, Clone)]
pub struct Enrolling {
    secret: Secret<String>,
    uri: Secret<String>,
}

impl Enrolling {
    /// The secret in base32, for a person to type.
    #[must_use]
    pub const fn secret(&self) -> &Secret<String> {
        &self.secret
    }

    /// The `otpauth://` address an app reads the secret from, for the page
    /// to draw as a QR code. It is drawn by the application or in the
    /// browser, and by no other service, which would hold the secret.
    #[must_use]
    pub const fn uri(&self) -> &Secret<String> {
        &self.uri
    }
}

/// An authenticator app enrolled.
#[derive(Debug, Clone)]
pub struct Enrolled {
    started: Started,
    codes: RecoveryCodes,
}

impl Enrolled {
    /// The session, begun again under a new id, whose cookie the answer
    /// sets.
    #[must_use]
    pub const fn started(&self) -> &Started {
        &self.started
    }

    /// The recovery codes, shown this once.
    #[must_use]
    pub const fn codes(&self) -> &RecoveryCodes {
        &self.codes
    }
}

/// The second factor an account has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactorKept {
    recovery_left: usize,
    app_off: bool,
}

impl FactorKept {
    /// How many recovery codes are left.
    #[must_use]
    pub const fn recovery_left(&self) -> usize {
        self.recovery_left
    }

    /// Whether the app's codes are taken no more, as [`MOST_WRONG`] in a
    /// row were wrong. Enrolling an app again, or a recovery code, turns
    /// them on.
    #[must_use]
    pub const fn app_off(&self) -> bool {
        self.app_off
    }
}

#[cfg(test)]
mod tests;
