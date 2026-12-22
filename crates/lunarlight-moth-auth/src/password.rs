//! Sign-in by an address and a password: an account made, a password
//! checked, changed and reset, and an address verified.
//!
//! Each is a component's work, wired together here. A password is hashed
//! and checked by `crypto`'s `password`, at the cost it names unless the
//! application names another; a guess is held to a limit of `store`'s for
//! each address; a session is begun by [`Sessions`]; and a link's token is
//! `token`'s, kept in the store as its SHA-256 alone.
//!
//! What an answer says is held to what its asker may know. A sign-in
//! refused says the same whether no account is kept by the address, the
//! account has no password, or the password is another, and costs the
//! same hashing. An account asked for, and a reset asked for, each answer
//! the same whether the address has an account or not: what differs is
//! sent to the address, which only its holder reads.

use std::fmt;
use std::time::Duration;

use http::HeaderMap;
use lunarlight_clock::Clock;
use lunarlight_crypto::password::{
    FEWEST_PASSWORD_CHARS, Hashing, MOST_PASSWORD_BYTES, Making, PasswordError, PasswordHash,
};
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::{FailedKind, Kv, Limit, Limiter, Rate, RecordError};
use lunarlight_token::Hash;

use crate::kept::Record;
use crate::refused::{AuthRefusal, stored};
use crate::session::{Session, Sessions, Started};

mod account;
mod link;
mod notice;

pub use account::{Account, Accounts, DynAccounts, Unkept};
use link::Link;
pub use notice::{DynSender, Notice, Recorded, Sender, Unsent};

/// The most bytes of an address: the longest path a mail is sent to (RFC
/// 5321, section 4.5.3.1.3, less its brackets).
pub const MOST_ADDRESS: usize = 254;

/// How long a link that resets a password lasts, unless the application
/// says: long enough to find the mail, and short enough that a mailbox
/// read later opens nothing.
pub const RESET_LASTS: Duration = Duration::from_hours(1);

/// How long a link that verifies an address lasts, unless the
/// application says.
pub const VERIFY_LASTS: Duration = Duration::from_hours(24);

/// The member of a link's record that holds the account's subject.
const SUBJECT: &str = "subject";

/// The member of a reset's record that holds the mark of the password it
/// was asked for.
const MARK: &str = "mark";

/// The member of a verification's record that holds the address it
/// verifies.
const ADDRESS: &str = "address";

/// What setting the refusal of a hash that cannot be made names.
const HASHING: &str = "password's hashing";

/// What setting the refusal of a kept hash that cannot be read names.
const KEPT: &str = "account's kept password";

/// The ports a password's work is done through, as a handler holds them
/// in its context: the application's accounts, the store links and
/// limits are kept in, the source of salts and tokens, and the clock.
///
/// Its `Debug` shows none of them.
pub struct PasswordPorts<'p, A: ?Sized, K: ?Sized, R: ?Sized, C: ?Sized> {
    /// The application's accounts.
    pub accounts: &'p A,
    /// The store a link's record, a limit's count and a session are kept
    /// in.
    pub kv: &'p K,
    /// Where a salt, a token and a session's id are drawn from.
    pub random: &'p R,
    /// The time a limit is judged by, and a link and a session end at.
    pub clock: &'p C,
}

impl<A: ?Sized, K: ?Sized, R: ?Sized, C: ?Sized> fmt::Debug for PasswordPorts<'_, A, K, R, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordPorts").finish_non_exhaustive()
    }
}

/// How passwords are kept and checked: how a hash is made, how long a
/// password is, how many guesses and mails an address is let, how long a
/// link lasts, and where in the store its records are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passwords {
    making: Making,
    fewest: usize,
    most: usize,
    guesses: Limit,
    mails: Limit,
    reset: Link,
    verify: Link,
    limits: Vec<String>,
    verified: bool,
}

impl Default for Passwords {
    fn default() -> Self {
        Self::new()
    }
}

impl Passwords {
    /// Passwords hashed as [`Hashing::ARGON2ID`], of `crypto`'s
    /// [`FEWEST_PASSWORD_CHARS`] characters to [`MOST_PASSWORD_BYTES`]
    /// bytes, the bounds it names beside its hashing. Each address is let five
    /// guesses at once and one more a minute, and three mails at once and
    /// one more every ten minutes. A reset's link lasts [`RESET_LASTS`]
    /// and a verification's [`VERIFY_LASTS`], kept below
    /// [`PREFIX`](crate::PREFIX) in the store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            making: Making::from(Hashing::ARGON2ID),
            fewest: FEWEST_PASSWORD_CHARS,
            most: MOST_PASSWORD_BYTES,
            guesses: Limit::new(
                "password-guess",
                Rate::every(Duration::from_mins(1)).burst(5),
            ),
            mails: Limit::new(
                "password-mail",
                Rate::every(Duration::from_mins(10)).burst(3),
            ),
            reset: Link::new("password-reset", RESET_LASTS),
            verify: Link::new("address-verify", VERIFY_LASTS),
            limits: limits_below(crate::PREFIX),
            verified: false,
        }
    }

    /// Passwords hashed as `making` says: a [`Hashing`], which is held to
    /// `crypto`'s floor of cost, or one made with
    /// [`Hashing::below_floor`] for a test.
    ///
    /// A password kept under another way of hashing still checks, and is
    /// hashed again this way as its holder next signs in.
    #[must_use]
    pub fn hashing(mut self, making: impl Into<Making>) -> Self {
        self.making = making.into();
        self
    }

    /// Passwords of `fewest` characters at least and `most` bytes at most.
    #[must_use]
    pub const fn lengths(mut self, fewest: usize, most: usize) -> Self {
        self.fewest = fewest;
        self.most = most;
        self
    }

    /// Each address and each account held to `rate` in the passwords
    /// tried for it, right or wrong.
    #[must_use]
    pub fn guesses(mut self, rate: Rate) -> Self {
        self.guesses = Limit::new(self.guesses.name(), rate);
        self
    }

    /// Each address held to `rate` in the mails asked for it: an account
    /// asked for, a reset and a verification.
    #[must_use]
    pub fn mails(mut self, rate: Rate) -> Self {
        self.mails = Limit::new(self.mails.name(), rate);
        self
    }

    /// A reset's link lasting `lasts`.
    #[must_use]
    pub fn reset_lasts(self, lasts: Duration) -> Self {
        Self {
            reset: self.reset.lasting(lasts),
            ..self
        }
    }

    /// A verification's link lasting `lasts`.
    #[must_use]
    pub fn verify_lasts(self, lasts: Duration) -> Self {
        Self {
            verify: self.verify.lasting(lasts),
            ..self
        }
    }

    /// Only an account whose address is verified signed in: another that
    /// proves its password is refused [`AuthRefusal::Unverified`].
    #[must_use]
    pub const fn verified_only(mut self) -> Self {
        self.verified = true;
        self
    }

    /// Its links and its limits kept below `prefix` in the store, beside
    /// what else the application keeps there.
    #[must_use]
    pub fn prefix(self, prefix: &str) -> Self {
        Self {
            reset: self.reset.prefix(prefix),
            verify: self.verify.prefix(prefix),
            limits: limits_below(prefix),
            ..self
        }
    }

    /// An account asked for by `address`, with `password`.
    ///
    /// Where no account signs in by the address, one is made, its address
    /// not verified, and the address is sent [`Notice::Verify`]. Where one
    /// does, nothing is made and the address is sent [`Notice::Taken`].
    /// The answer is the same, and the password is hashed, either way: so
    /// whoever asks learns nothing of the address, and nobody is signed
    /// in by asking.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Address`] and [`AuthRefusal::PasswordShort`] or
    /// [`AuthRefusal::PasswordLong`] where either is not one that is
    /// taken; [`AuthRefusal::Throttled`] past the address's mails;
    /// [`AuthRefusal::Accounts`] and [`AuthRefusal::Store`] where either
    /// did not answer; [`AuthRefusal::Unrandom`] where nothing could be
    /// drawn; and [`AuthRefusal::Setting`] where no hash is made as the
    /// application says.
    pub async fn register<A, K, R, C, S>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sender: &S,
        address: &str,
        password: &Secret<String>,
    ) -> Result<(), AuthRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
        S: Sender + ?Sized,
    {
        let name = named(address).ok_or(AuthRefusal::Address)?;
        self.fits(password)?;
        self.held(ports, &self.mails, &by_address(&name)).await?;
        let hash = self.made(ports.random, password)?;
        let added = ports.accounts.add(&name, &hash.written()).await;
        if let Some(subject) = added.map_err(unkept)? {
            return self.verifying(ports, sender, &subject, &name).await;
        }
        // Whether it went is the sender's to log: the answer is the one a
        // new address gets.
        let _ = sender.send(Notice::Taken { address: name }).await;
        Ok(())
    }

    /// The account that signs in by `address` signed in with `password`:
    /// a session begun for its subject under a new id, and the session
    /// the request's `headers` carried ended, as [`Sessions::start`]
    /// does.
    ///
    /// The password tried is counted against the address before it is
    /// checked, right or wrong. An address with no account, and an
    /// account with no password, cost the hashing of a password all the
    /// same, so the time says no more than the answer.
    ///
    /// A password that checks against a hash made another way than
    /// [`hashing`](Self::hashing) says is hashed again and kept. A hash
    /// that could not be kept does not undo the sign-in.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Credentials`] where the two sign nobody in;
    /// [`AuthRefusal::Throttled`] past the address's guesses;
    /// [`AuthRefusal::Unverified`] as [`verified_only`](Self::verified_only)
    /// says; [`AuthRefusal::Accounts`] and [`AuthRefusal::Store`] where
    /// either did not answer; [`AuthRefusal::Unrandom`] where no id could
    /// be drawn; and [`AuthRefusal::Setting`] where the account's kept
    /// hash is none `crypto` reads.
    pub async fn sign_in<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sessions: &Sessions,
        headers: &HeaderMap,
        address: &str,
        password: &Secret<String>,
    ) -> Result<Started, AuthRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let name = named(address).ok_or(AuthRefusal::Credentials)?;
        self.held(ports, &self.guesses, &by_address(&name)).await?;
        let found = ports.accounts.find(&name).await.map_err(unkept)?;
        let (account, kept) = self.proven(ports.random, found, password)?;
        if self.verified && !account.verified {
            return Err(AuthRefusal::Unverified);
        }
        if kept.hashing() != self.making.hashing()
            && let Ok(hash) = PasswordHash::make(self.making, password, &ports.random)
        {
            // The password just checked, so its holder is signed in
            // whether its new hash was kept or not: one that was not is
            // made again at the next sign-in.
            let _ = ports.accounts.keep(&account.subject, &hash.written()).await;
        }
        sessions
            .start(
                ports.kv,
                ports.random,
                ports.clock,
                headers,
                &account.subject,
            )
            .await
    }

    /// The password of the account `session` is of, changed from
    /// `current` to `new`, and every other session of the account ended,
    /// as [`Sessions::end_others`] ends them: whoever changed it stays
    /// signed in, under a new id, in the browser they changed it in and
    /// nowhere else, and a copy of its cookie taken before is of no use.
    ///
    /// The sessions are ended once the password is kept, so a refusal of
    /// their ending leaves the password the new one: where the store did
    /// not answer, changing it again ends them.
    ///
    /// The password tried is counted against the account, as a sign-in's
    /// is against its address: a session somebody else holds does not let
    /// them guess at it.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::PasswordShort`] or [`AuthRefusal::PasswordLong`]
    /// where `new` is not one that is taken;
    /// [`AuthRefusal::Throttled`] past the account's guesses;
    /// [`AuthRefusal::Credentials`] where `current` is not the account's
    /// password, or the account is gone; [`AuthRefusal::NoSession`] where
    /// the account's sessions were all ended since `session` was found;
    /// and otherwise as [`register`](Self::register) says.
    pub async fn change<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sessions: &Sessions,
        session: &Session,
        current: &Secret<String>,
        new: &Secret<String>,
    ) -> Result<Started, AuthRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.fits(new)?;
        let subject = session.subject();
        self.held(ports, &self.guesses, &by_subject(subject))
            .await?;
        let found = ports.accounts.of(subject).await.map_err(unkept)?;
        let (account, _) = self.proven(ports.random, found, current)?;
        let hash = self.made(ports.random, new)?;
        let kept = ports.accounts.keep(&account.subject, &hash.written()).await;
        kept.map_err(unkept)?;
        sessions
            .end_others(ports.kv, ports.random, ports.clock, session)
            .await
    }

    /// A reset asked for by `address`: where an account signs in by it,
    /// a token is kept and the address is sent [`Notice::Reset`]. The
    /// answer is the same where none does, and where the notice could not
    /// be sent.
    ///
    /// The token is kept as its SHA-256, with the account's subject and a
    /// mark of the password it has, for [`RESET_LASTS`] unless the
    /// application says.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Address`] where the address is none;
    /// [`AuthRefusal::Throttled`] past the address's mails;
    /// [`AuthRefusal::Accounts`] and [`AuthRefusal::Store`] where either
    /// did not answer; and [`AuthRefusal::Unrandom`] where no token could
    /// be drawn.
    pub async fn forgot<A, K, R, C, S>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sender: &S,
        address: &str,
    ) -> Result<(), AuthRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
        S: Sender + ?Sized,
    {
        let name = named(address).ok_or(AuthRefusal::Address)?;
        self.held(ports, &self.mails, &by_address(&name)).await?;
        let Some(account) = ports.accounts.find(&name).await.map_err(unkept)? else {
            return Ok(());
        };
        let mark = marked(account.hash.as_ref());
        let members = vec![
            (SUBJECT, New::String(&account.subject)),
            (MARK, New::String(&mark)),
        ];
        let issued = self
            .reset
            .issue(ports.kv, ports.random, ports.clock, members);
        let token = issued.await?;
        let notice = Notice::Reset {
            token,
            lasts: self.reset.lasts(),
            address: account.address,
        };
        // Whether it went is the sender's to log: the answer is the one
        // an address with no account gets.
        let _ = sender.send(notice).await;
        Ok(())
    }

    /// The password of the account a reset's `token` was made for, set to
    /// `new`.
    ///
    /// The token is taken as it is read, so it sets one password, and of
    /// requests that carry it at once one is answered. One made before
    /// the account's password last changed opens nothing: a reset that
    /// was used, or a password changed since, ends every link asked for
    /// before it. Nobody is signed in by it.
    ///
    /// Every session of the account is ended, as [`Sessions::end_all`]
    /// ends them: before the password is kept, so that whoever held one
    /// is out whatever comes after, and once it is kept, so that one
    /// begun under the old password between the two is out as well.
    ///
    /// A token that set no password for a reason that is not its own,
    /// accounts or a store that did not answer among them, is put back as
    /// it was taken, to be followed again until its time is up. So a link
    /// sets one password at most, and none is spent on an outage.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::PasswordShort`] or [`AuthRefusal::PasswordLong`]
    /// where `new` is not one that is taken, the token left as it was;
    /// [`AuthRefusal::NoToken`] where the token opens nothing, and
    /// [`AuthRefusal::TokenExpired`] where its time is up; and otherwise
    /// as [`register`](Self::register) says. Where the sessions could not
    /// be ended once the password was kept, the password is the new one
    /// and the refusal says what did not answer.
    pub async fn reset<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sessions: &Sessions,
        token: &str,
        new: &Secret<String>,
    ) -> Result<(), AuthRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.fits(new)?;
        let opened = self.reset.take(ports.kv, ports.clock, token).await?;
        match self.set(ports, sessions, opened.expose(), new).await {
            Ok(subject) => sessions.end_all(ports.kv, ports.clock, &subject).await,
            // The token's own: it opens nothing, now or ever.
            Err(AuthRefusal::NoToken) => Err(AuthRefusal::NoToken),
            Err(refused) => {
                // Whether it went back or not, what is answered is why
                // no password was set.
                let back = self.reset.put_back(ports.kv, token, opened.expose());
                let _ = back.await;
                Err(refused)
            }
        }
    }

    /// The password of the account a reset's record `taken` names, set to
    /// `new` once the account's sessions are ended, and the account's
    /// subject. Nothing is kept where it refuses.
    async fn set<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sessions: &Sessions,
        taken: &str,
        new: &Secret<String>,
    ) -> Result<String, AuthRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let (subject, mark) = pair(taken, SUBJECT, MARK).ok_or(AuthRefusal::NoToken)?;
        let found = ports.accounts.of(&subject).await.map_err(unkept)?;
        let account = found.ok_or(AuthRefusal::NoToken)?;
        if marked(account.hash.as_ref()) != mark {
            return Err(AuthRefusal::NoToken);
        }
        let hash = self.made(ports.random, new)?;
        sessions
            .end_all(ports.kv, ports.clock, &account.subject)
            .await?;
        let kept = ports.accounts.keep(&account.subject, &hash.written()).await;
        kept.map_err(unkept)?;
        Ok(account.subject)
    }

    /// The link that verifies its address, sent again to the account of
    /// `subject`, as its holder asks while signed in. Nothing is sent to
    /// an account whose address is verified, or to none.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Throttled`] past the address's mails;
    /// [`AuthRefusal::Accounts`] and [`AuthRefusal::Store`] where either
    /// did not answer; and [`AuthRefusal::Unrandom`] where no token could
    /// be drawn.
    pub async fn verification<A, K, R, C, S>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sender: &S,
        subject: &str,
    ) -> Result<(), AuthRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
        S: Sender + ?Sized,
    {
        let Some(account) = ports.accounts.of(subject).await.map_err(unkept)? else {
            return Ok(());
        };
        if account.verified {
            return Ok(());
        }
        let address = by_address(&account.address);
        self.held(ports, &self.mails, &address).await?;
        self.verifying(ports, sender, &account.subject, &account.address)
            .await
    }

    /// The address a verification's `token` was made for, kept as
    /// verified: the subject of its account.
    ///
    /// The token is taken as it is read. One made for an address the
    /// account no longer signs in by opens nothing.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::NoToken`] where the token opens nothing, and
    /// [`AuthRefusal::TokenExpired`] where its time is up;
    /// [`AuthRefusal::Accounts`] and [`AuthRefusal::Store`] where either
    /// did not answer.
    pub async fn verify<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        token: &str,
    ) -> Result<String, AuthRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let opened = self.verify.take(ports.kv, ports.clock, token).await?;
        let (subject, address) =
            pair(opened.expose(), SUBJECT, ADDRESS).ok_or(AuthRefusal::NoToken)?;
        let found = ports.accounts.of(&subject).await.map_err(unkept)?;
        let account = found.ok_or(AuthRefusal::NoToken)?;
        if account.address != address {
            return Err(AuthRefusal::NoToken);
        }
        let verified = ports.accounts.verify(&account.subject).await;
        verified.map_err(unkept)?;
        Ok(account.subject)
    }

    /// A token that verifies `address` for the account of `subject`,
    /// kept, and the notice that carries it sent. Whether it went is the
    /// sender's to log: its holder asks for it again.
    async fn verifying<A, K, R, C, S>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sender: &S,
        subject: &str,
        address: &str,
    ) -> Result<(), AuthRefusal>
    where
        A: ?Sized,
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
        S: Sender + ?Sized,
    {
        let members = vec![
            (SUBJECT, New::String(subject)),
            (ADDRESS, New::String(address)),
        ];
        let issued = self
            .verify
            .issue(ports.kv, ports.random, ports.clock, members);
        let notice = Notice::Verify {
            token: issued.await?,
            lasts: self.verify.lasts(),
            address: address.to_owned(),
        };
        // Whether it went is the sender's to log.
        let _ = sender.send(notice).await;
        Ok(())
    }

    /// `subject` counted once against `limit`, in the store and by the
    /// clock of `ports`.
    ///
    /// A count the store could not keep lets nothing through: a limit
    /// that opens where its store is down is none to whoever can bring
    /// the store down.
    async fn held<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        limit: &Limit,
        subject: &str,
    ) -> Result<(), AuthRefusal>
    where
        A: ?Sized,
        K: Kv + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        let limiter = Limiter::new(ports.kv, ports.clock, self.limits.clone());
        match limiter.admit(&[(limit, subject)], 1).await {
            Ok(verdict) if verdict.admitted() => Ok(()),
            Ok(verdict) => Err(AuthRefusal::Throttled {
                wait: verdict.wait(),
            }),
            Err(RecordError::Store(error)) => Err(stored(&error)),
            // Every try lost to another request that counted first: those
            // are done within the second.
            Err(RecordError::Contended { .. }) => Err(AuthRefusal::Throttled {
                wait: Some(Duration::from_secs(1)),
            }),
            // What is kept at the limit's key is no count of it.
            Err(_) => Err(AuthRefusal::Store {
                failed: FailedKind::Refused,
            }),
        }
    }

    /// The account `found`, and its kept hash, where `password` is its
    /// password.
    ///
    /// Where there is no account, or it has no password, a hash is made
    /// of `password` all the same and let go: the refusal then takes as
    /// long as the one of a wrong password, so its time names no address
    /// that has an account. A password longer than is taken here is
    /// nobody's, and is not hashed at all, whoever it is tried for.
    fn proven<R: Random + ?Sized>(
        &self,
        random: &R,
        found: Option<Account>,
        password: &Secret<String>,
    ) -> Result<(Account, PasswordHash), AuthRefusal> {
        if password.expose().len() > self.most {
            return Err(AuthRefusal::Credentials);
        }
        let Some((account, written)) = found.and_then(with_hash) else {
            let _ = PasswordHash::make(self.making, password, &random);
            return Err(AuthRefusal::Credentials);
        };
        let kept = PasswordHash::read(written.expose())
            .map_err(|_| AuthRefusal::Setting { what: KEPT })?;
        if kept.verifies(password) {
            Ok((account, kept))
        } else {
            Err(AuthRefusal::Credentials)
        }
    }

    /// Whether `password` is one that is chosen here, by its length.
    fn fits(&self, password: &Secret<String>) -> Result<(), AuthRefusal> {
        let password = password.expose();
        if password.len() > self.most {
            return Err(AuthRefusal::PasswordLong);
        }
        if password.chars().count() < self.fewest {
            return Err(AuthRefusal::PasswordShort);
        }
        Ok(())
    }

    /// The hash of `password`, made as the application says with a salt
    /// drawn from `random`.
    fn made<R: Random + ?Sized>(
        &self,
        random: &R,
        password: &Secret<String>,
    ) -> Result<PasswordHash, AuthRefusal> {
        PasswordHash::make(self.making, password, &random).map_err(|error| match error {
            PasswordError::Unsalted => AuthRefusal::Unrandom,
            // bcrypt reads 72 bytes, whatever the application lets a
            // password be.
            PasswordError::TooLong => AuthRefusal::PasswordLong,
            _ => AuthRefusal::Setting { what: HASHING },
        })
    }
}

/// `address` as every address is named here: trimmed, and in lower case,
/// so that one mailbox written two ways is one address to an account and
/// to a limit. None where it is empty or longer than [`MOST_ADDRESS`].
fn named(address: &str) -> Option<String> {
    let name = address.trim().to_lowercase();
    (!name.is_empty() && name.len() <= MOST_ADDRESS).then_some(name)
}

/// What a limit counts the address `name` by: the SHA-256 of it, so a
/// limit's key holds no address, marked as an address, so that an account
/// whose subject reads as one is counted apart.
fn by_address(name: &str) -> String {
    Hash::of(&format!("address {name}")).hex()
}

/// What a limit counts the account of `subject` by, as [`by_address`]
/// counts an address.
fn by_subject(subject: &str) -> String {
    Hash::of(&format!("subject {subject}")).hex()
}

/// Where a store's limits are kept below `prefix`.
fn limits_below(prefix: &str) -> Vec<String> {
    vec![prefix.to_owned(), "limit".to_owned()]
}

/// `account` and its kept hash, where it has a password.
fn with_hash(account: Account) -> Option<(Account, Secret<String>)> {
    let hash = account.hash.clone()?;
    Some((account, hash))
}

/// The mark of the password an account has: the SHA-256 of its kept
/// hash, or of nothing where it has none. A reset keeps the mark of the
/// password it was asked for, and opens the account while it still has
/// that one.
///
/// The kept hash holds a salt of its own, so its mark tells a reader of
/// the store nothing of the password.
fn marked(hash: Option<&Secret<String>>) -> String {
    Hash::of(hash.map_or("", |hash| hash.expose().as_str())).hex()
}

/// The texts the record `written` holds as `first` and `second`, where it
/// holds both.
fn pair(written: &str, first: &str, second: &str) -> Option<(String, String)> {
    let record = Record::read(written)?;
    Some((
        record.text(first)?.to_owned(),
        record.text(second)?.to_owned(),
    ))
}

/// Accounts that did not answer, as a refusal.
const fn unkept(_: Unkept) -> AuthRefusal {
    AuthRefusal::Accounts
}

#[cfg(test)]
mod tests;
