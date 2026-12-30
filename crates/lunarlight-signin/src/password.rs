//! Sign-in by an address and a password: an account made, a password
//! checked, changed and reset, and an address verified.
//!
//! Each is a component's work, wired together here. A password is hashed
//! and checked by `crypto`'s `password`, at the cost it names unless the
//! application names another; a guess is held to a limit of `store`'s for
//! each address and each client; a session is begun by [`Sessions`]; and a
//! link's token is `token`'s, kept in the store as its SHA-256 alone.
//!
//! An address's guesses are counted before its password is checked, so
//! whoever guesses at one address keeps its holder out for as long as they
//! guess. Counting the failures alone would cost the hashing of a password
//! for every throttled try, which is the very work a limit is there to
//! spare. The way round a lockout aimed at one person is a way in that no
//! guess at a password touches: a passkey, or a second factor whose code
//! is counted by its account.
//!
//! What an answer says is held to what its asker may know. A sign-in
//! refused says the same whether no account is kept by the address, the
//! account has no password, or the password is another, and costs the
//! same hashing. An account asked for, and a reset asked for, each answer
//! the same whether the address has an account or not, and ask the store
//! for the same: a token is drawn and kept for either, and the one kept
//! for nobody opens nothing. What differs is sent to the address, which
//! only its holder reads.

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
use lunarlight_store::{Current, Kv, Limit, Rate};
use lunarlight_token::Hash;

use crate::account::{Account, Accounts, NewHash, named, unkept};
use crate::contacts::Contact;
use crate::kept::Record;
use crate::kind;
use crate::limited::{self, by_address, by_subject};
use crate::link::Link;
use crate::notice::Notice;
use crate::outbox::Outbox;
use crate::proven::Proven;
use crate::refused::SignInRefusal;
use crate::session::{Session, Sessions, Started};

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

/// The member of a link's record that holds the address it is sent to,
/// which a verification's verifies.
const ADDRESS: &str = "address";

/// What the record of a token kept for nobody holds in place of a
/// subject, an address and a mark. No account's address is empty, nor is
/// the mark of its password, so the token opens nothing.
const NOBODY: &str = "";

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
/// password is, how many guesses and mails an address is let and how many
/// tries a client, how long a link lasts, and where in the store its
/// records are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passwords {
    making: Making,
    fewest: usize,
    most: usize,
    guesses: Limit,
    mails: Limit,
    clients: Limit,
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
    /// one more every ten minutes; each client ten tries at once and one
    /// more a minute, guesses and mails together, as a client is let links
    /// by [`MagicLinks`](crate::MagicLinks). A reset's link lasts [`RESET_LASTS`]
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
            clients: Limit::new(
                "password-client",
                Rate::every(Duration::from_mins(1)).burst(10),
            ),
            reset: Link::new(kind::RESET, RESET_LASTS),
            verify: Link::new(kind::VERIFY, VERIFY_LASTS),
            limits: limited::below(crate::PREFIX),
            verified: false,
        }
    }

    /// Passwords hashed as `making` says: a [`Hashing`], which is held to
    /// `crypto`'s floor of cost, or one made with
    /// [`Hashing::below_floor`] for a test.
    ///
    /// A password kept under another way of hashing still checks, and is
    /// hashed again this way as its holder next signs in. Until then a wrong
    /// password tried for that account costs what the old way costs, and one
    /// tried for nobody what this way does: the times tell the two apart, so
    /// an application that changes its hashing has the accounts that do not
    /// come back set a new password.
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
        self.guesses = limited::rated(&self.guesses, rate);
        self
    }

    /// Each address held to `rate` in the mails asked for it: an account
    /// asked for, a reset and a verification.
    #[must_use]
    pub fn mails(mut self, rate: Rate) -> Self {
        self.mails = limited::rated(&self.mails, rate);
        self
    }

    /// Each client held to `rate` in what it tries, whichever addresses it
    /// names: a password guessed at, an account asked for and a reset
    /// asked for, counted together.
    #[must_use]
    pub fn clients(mut self, rate: Rate) -> Self {
        self.clients = limited::rated(&self.clients, rate);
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
    /// proves its password is refused [`SignInRefusal::Unverified`].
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
            limits: limited::below(prefix),
            ..self
        }
    }

    /// An account asked for by `address`, with `password`, from the client
    /// `client` names, its address or the network it is in, where the host
    /// names one.
    ///
    /// Where no account signs in by the address, one is made, its address
    /// not verified, and [`Notice::Verify`] is put in `outbox` for it.
    /// Where one does, nothing is made and what is put there is
    /// [`Notice::Taken`]. Either is sent once this is answered.
    /// The answer is the same, the password is hashed, and a token is
    /// kept, either way: so whoever asks learns nothing of the address, and
    /// nobody is signed in by asking.
    ///
    /// A new account has no language until the application keeps one with it,
    /// so its notice is in the one `outbox` was told of by
    /// [`Outbox::read_in`]. Keep that of a person who is signed in, and not of
    /// whoever asks here: they may be anybody.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Address`] and [`SignInRefusal::PasswordShort`] or
    /// [`SignInRefusal::PasswordLong`] where either is not one that is
    /// taken; [`SignInRefusal::Throttled`] past the address's mails or the
    /// client's tries;
    /// [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where either
    /// did not answer; [`SignInRefusal::Unrandom`] where nothing could be
    /// drawn; and [`SignInRefusal::Setting`] where no hash is made as the
    /// application says.
    pub async fn register<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        outbox: &Outbox,
        address: &str,
        password: &Secret<String>,
        client: Option<&str>,
    ) -> Result<(), SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let name = named(address).ok_or(SignInRefusal::Address)?;
        self.fits(password)?;
        self.held_with(ports, &self.mails, &name, client).await?;
        let hash = self.made(ports.random, password)?;
        // Asked for either way, and before anything is made: whoever has the
        // address is told in their own language, not in that of who asked.
        let holder = ports.accounts.find(&name).await.map_err(unkept)?;
        let added = ports.accounts.add(&name, &hash.written()).await;
        let notice = if let Some(subject) = added.map_err(unkept)? {
            self.verifying(ports, &subject, name.into()).await?
        } else {
            // Kept for nobody, and let go of, so that the store is asked
            // for as much as for a new address.
            self.verifying(ports, NOBODY, NOBODY.into()).await?;
            let to = holder.map_or_else(|| name.into(), Account::contact);
            Notice::Taken { to }
        };
        outbox.put(notice);
        Ok(())
    }

    /// The account that signs in by `address` signed in with `password`,
    /// from the client `client` names, as [`prove`](Self::prove) takes it:
    /// a session begun for its subject under a new id, and the session
    /// the request's `headers` carried ended, as [`Sessions::start`]
    /// does.
    ///
    /// It is for an application whose accounts have no second factor, and
    /// refuses an account that has one. An application whose accounts may
    /// have one asks for the password alone, with [`prove`](Self::prove),
    /// and hands what it answers to
    /// [`SecondFactor::begin`](crate::SecondFactor::begin).
    ///
    /// # Errors
    ///
    /// As [`prove`](Self::prove) and [`Sessions::start`] say.
    pub async fn sign_in<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sessions: &Sessions,
        headers: &HeaderMap,
        address: &str,
        password: &Secret<String>,
        client: Option<&str>,
    ) -> Result<Started, SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let proven = self
            .prove(ports, sessions, address, password, client)
            .await?;
        sessions
            .start(ports.kv, ports.random, ports.clock, headers, &proven)
            .await
    }

    /// Whoever signs in by `address`, where `password` is their password,
    /// tried from the client `client` names, its address or the network it
    /// is in, where the host names one: nobody is signed in by it, and no
    /// session is begun.
    ///
    /// The account is read, then the number of its sessions in `sessions`, and
    /// then the account again, whose password is the one that is judged. So a
    /// password reset after that has moved the number on, and ends whatever
    /// session is begun for what is answered here.
    ///
    /// The password tried is counted against the address and the client
    /// before it is checked, right or wrong, so a client that tries one
    /// password at many addresses is held as one that tries many at one,
    /// and a client past its limit is counted against no address. A
    /// request whose host names no client is held to its address alone.
    /// An address with no account, and an account with no password, cost
    /// the hashing of a password all the same, so the time says no more
    /// than the answer.
    ///
    /// Whoever guesses at one address keeps its holder out while they
    /// guess, as the module's documentation says: a passkey, or a second
    /// factor, is the way in that no guess holds up.
    ///
    /// A password that checks against a hash made another way than
    /// [`hashing`](Self::hashing) says is hashed again and kept. A hash
    /// that could not be kept does not undo the sign-in.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Credentials`] where the two sign nobody in;
    /// [`SignInRefusal::Throttled`] past the address's guesses or the
    /// client's tries;
    /// [`SignInRefusal::Unverified`] as [`verified_only`](Self::verified_only)
    /// says; [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where
    /// either did not answer; and [`SignInRefusal::Setting`] where the
    /// account's kept hash is none `crypto` reads, or what is kept of its
    /// sessions cannot be read.
    pub async fn prove<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sessions: &Sessions,
        address: &str,
        password: &Secret<String>,
        client: Option<&str>,
    ) -> Result<Proven, SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let name = named(address).ok_or(SignInRefusal::Credentials)?;
        self.held_with(ports, &self.guesses, &name, client).await?;
        let found = ports.accounts.find(&name).await.map_err(unkept)?;
        // For an address with no account as much is asked, by the address.
        let subject = found.map_or_else(|| name.clone(), |account| account.subject);
        let proving = sessions.proving(ports.kv, &subject).await?;
        let found = ports.accounts.find(&name).await.map_err(unkept)?;
        let found = found.filter(|account| account.subject == subject);
        let (account, kept) = self.proven(ports.random, found, password)?;
        if self.verified && !account.verified {
            return Err(SignInRefusal::Unverified);
        }
        if kept.hashing() != self.making.hashing()
            && let Ok(hash) = PasswordHash::make(self.making, password, &ports.random)
        {
            // The password just checked, so its holder is signed in
            // whether its new hash was kept or not: one that was not is
            // made again at the next sign-in. It is kept over the hash that
            // was checked alone, so never over a password reset meanwhile.
            let _ = written_over(ports.accounts, &account, &hash).await;
        }
        Ok(proving.held())
    }

    /// The password of the account `session` is of, changed from
    /// `current` to `new`, and every other session of the account ended,
    /// as [`Sessions::end_others`] ends them: whoever changed it stays
    /// signed in, under a new id, in the browser they changed it in and
    /// nowhere else, and a copy of its cookie taken before is of no use.
    ///
    /// The sessions are ended once the password is kept, so a refusal of
    /// their ending leaves the password the new one: where the store did
    /// not answer, changing it again ends them, after signing in again where
    /// `session` was ended by then. Where `session` was ended since it was
    /// found, alone or with the account's others, each begun after is ended
    /// as well: it may be one of the old password.
    ///
    /// [`Notice::PasswordChanged`] is put in `outbox` for the account's
    /// address once the password is kept, for a holder who did not change
    /// it.
    ///
    /// The password tried is counted against the account, as a sign-in's
    /// is against its address: a session somebody else holds does not let
    /// them guess at it.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::PasswordShort`] or [`SignInRefusal::PasswordLong`]
    /// where `new` is not one that is taken;
    /// [`SignInRefusal::Throttled`] past the account's guesses;
    /// [`SignInRefusal::Credentials`] where `current` is not the account's
    /// password, one reset while it was judged among them, or the account is
    /// gone; [`SignInRefusal::NoSession`] where `session` was ended since it
    /// was found;
    /// and otherwise as [`register`](Self::register) says.
    pub async fn change<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        outbox: &Outbox,
        sessions: &Sessions,
        session: &Session,
        current: &Secret<String>,
        new: &Secret<String>,
    ) -> Result<Started, SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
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
        if !written_over(ports.accounts, &account, &hash).await? {
            return Err(SignInRefusal::Credentials);
        }
        outbox.put(Notice::PasswordChanged {
            to: account.contact(),
        });
        let begun = sessions
            .end_others(ports.kv, ports.random, ports.clock, session)
            .await;
        if matches!(begun, Err(SignInRefusal::NoSession)) {
            sessions.end_all(ports.kv, ports.clock, subject).await?;
        }
        begun
    }

    /// A reset asked for by `address`, from the client `client` names, as
    /// [`register`](Self::register) takes it: where an account signs in by it,
    /// a token is kept and [`Notice::Reset`] is put in `outbox`, to be sent
    /// to the address once this is answered. The answer is the same where
    /// none does, and where the notice could not be sent.
    ///
    /// The token is kept as its SHA-256, with the account's subject, a mark
    /// of the password it has and the address it is sent to, for
    /// [`RESET_LASTS`] unless the application says. One is drawn and kept for an address with no
    /// account too, naming nobody, and let go of: so neither the time an
    /// answer takes nor a store that does not answer tells the two apart.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Address`] where the address is none;
    /// [`SignInRefusal::Throttled`] past the address's mails or the
    /// client's tries;
    /// [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where either
    /// did not answer; and [`SignInRefusal::Unrandom`] where no token could
    /// be drawn.
    pub async fn forgot<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        outbox: &Outbox,
        address: &str,
        client: Option<&str>,
    ) -> Result<(), SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let name = named(address).ok_or(SignInRefusal::Address)?;
        self.held_with(ports, &self.mails, &name, client).await?;
        let found = ports.accounts.find(&name).await.map_err(unkept)?;
        let (subject, mark) = found.as_ref().map_or_else(
            || (NOBODY, NOBODY.to_owned()),
            |account| (account.subject.as_str(), marked(account.hash.as_ref())),
        );
        let sent_to = found.as_ref().map_or(NOBODY, Account::address);
        let members = vec![
            (SUBJECT, New::String(subject)),
            (MARK, New::String(&mark)),
            (ADDRESS, New::String(sent_to)),
        ];
        let issued = self
            .reset
            .issue(ports.kv, ports.random, ports.clock, members);
        let token = issued.await?;
        if let Some(account) = found {
            outbox.put(Notice::Reset {
                token,
                lasts: self.reset.lasts(),
                to: account.contact(),
            });
        }
        Ok(())
    }

    /// The password of the account a reset's `token` was made for, set to
    /// `new`.
    ///
    /// The token is taken as it is read, so it sets one password, and of
    /// requests that carry it at once one is answered. One made before
    /// the account's password last changed opens nothing: a reset that
    /// was used, or a password changed since, ends every link asked for
    /// before it, one that is being followed as well. Nor does one sent to an
    /// address the account no longer signs in by: whoever reads that mailbox
    /// may be somebody else. Nobody is signed in by it.
    ///
    /// [`Notice::PasswordChanged`] is put in `outbox` for the account's
    /// address once the password is kept.
    ///
    /// Every session of the account is ended, as [`Sessions::end_all`]
    /// ends them: before the password is kept, so that whoever held one
    /// is out whatever comes after, and once it is kept, so that one
    /// begun under the old password between the two is out as well. Accounts
    /// that did not answer may have kept it, so they are ended then too.
    ///
    /// A token that set no password for a reason that is not its own,
    /// accounts or a store that did not answer among them, is put back as
    /// it was taken, to be followed again until its time is up. So a link
    /// sets one password at most, and none is spent on an outage.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::PasswordShort`] or [`SignInRefusal::PasswordLong`]
    /// where `new` is not one that is taken, the token left as it was;
    /// [`SignInRefusal::NoToken`] where the token opens nothing, and
    /// [`SignInRefusal::TokenExpired`] where its time is up; and otherwise
    /// as [`register`](Self::register) says. Where the sessions could not
    /// be ended once the password was kept, the password is the new one
    /// and the refusal says what did not answer.
    pub async fn reset<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        outbox: &Outbox,
        sessions: &Sessions,
        token: &str,
        new: &Secret<String>,
    ) -> Result<(), SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.fits(new)?;
        let opened = self.reset.take(ports.kv, ports.clock, token).await?;
        match self.set(ports, sessions, opened.expose(), new).await {
            Ok(account) => {
                let subject = account.subject.clone();
                outbox.put(Notice::PasswordChanged {
                    to: account.contact(),
                });
                sessions.end_all(ports.kv, ports.clock, &subject).await
            }
            // The token's own: it opens nothing, now or ever.
            Err(SignInRefusal::NoToken) => Err(SignInRefusal::NoToken),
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
    /// `new` once the account's sessions are ended, and the account as it was
    /// found. Nothing is kept where it refuses, unless the accounts kept it and
    /// their answer was lost.
    async fn set<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        sessions: &Sessions,
        taken: &str,
        new: &Secret<String>,
    ) -> Result<Account, SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let (subject, mark) = pair(taken, SUBJECT, MARK).ok_or(SignInRefusal::NoToken)?;
        let (_, sent_to) = pair(taken, SUBJECT, ADDRESS).ok_or(SignInRefusal::NoToken)?;
        let found = ports.accounts.of(&subject).await.map_err(unkept)?;
        let account = found.ok_or(SignInRefusal::NoToken)?;
        if marked(account.hash.as_ref()) != mark || account.address != sent_to {
            return Err(SignInRefusal::NoToken);
        }
        let hash = self.made(ports.random, new)?;
        sessions
            .end_all(ports.kv, ports.clock, &account.subject)
            .await?;
        match written_over(ports.accounts, &account, &hash).await {
            Ok(true) => Ok(account),
            Ok(false) => Err(SignInRefusal::NoToken),
            Err(refused) => {
                // Kept or not, what is answered is that nobody knows: a
                // session begun beside this is of the old password.
                let ended = sessions.end_all(ports.kv, ports.clock, &account.subject);
                let _ = ended.await;
                Err(refused)
            }
        }
    }

    /// The link that verifies its address, put in `outbox` again for the
    /// account of `subject`, as its holder asks while signed in. Nothing is
    /// sent to an account whose address is verified, or to none, and the
    /// store is asked for nothing. That tells an asker about their own
    /// account and no other: `subject` is a session's, and never what a
    /// request names.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Throttled`] past the address's mails;
    /// [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where either
    /// did not answer; and [`SignInRefusal::Unrandom`] where no token could
    /// be drawn.
    pub async fn verification<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        outbox: &Outbox,
        subject: &str,
    ) -> Result<(), SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let Some(account) = ports.accounts.of(subject).await.map_err(unkept)? else {
            return Ok(());
        };
        if account.verified {
            return Ok(());
        }
        let address = by_address(&account.address);
        self.held(ports, &self.mails, &address).await?;
        let notice = self
            .verifying(ports, &account.subject.clone(), account.contact())
            .await?;
        outbox.put(notice);
        Ok(())
    }

    /// The address a verification's `token` was made for, kept as
    /// verified, where `password` is the account's: the subject of its
    /// account.
    ///
    /// Anybody may ask for an account by another person's address, with a
    /// password of their own. That person is sent the link, and by following
    /// it alone would hand their address to a stranger who signs in. So the
    /// link says that its reader has the mailbox, and the password that they
    /// are who asked for the account. Whoever asked just chose it, and whoever
    /// forgot it since resets it and follows the link after.
    ///
    /// An account with no password is verified by the link alone, as no
    /// stranger holds one to it.
    ///
    /// The password tried is counted against the account, as
    /// [`change`](Self::change) counts one. The token is taken as it is read,
    /// and put back where a wrong password, a limit, accounts or a store
    /// refused it, to be followed again until its time is up. One made for an
    /// address the account no longer signs in by opens nothing.
    ///
    /// Nobody is signed in by it. The page that has the password at hand may
    /// hand it to [`prove`](Self::prove) next.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoToken`] where the token opens nothing, and
    /// [`SignInRefusal::TokenExpired`] where its time is up;
    /// [`SignInRefusal::Credentials`] where the password is not the
    /// account's; [`SignInRefusal::Throttled`] past the account's guesses;
    /// [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where either
    /// did not answer; and [`SignInRefusal::Setting`] where the account's kept
    /// hash is none `crypto` reads.
    pub async fn verify<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        token: &str,
        password: &Secret<String>,
    ) -> Result<String, SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let opened = self.verify.take(ports.kv, ports.clock, token).await?;
        match self.vouched(ports, opened.expose(), password).await {
            Ok(subject) => Ok(subject),
            // The token's own: it opens nothing, now or ever.
            Err(SignInRefusal::NoToken) => Err(SignInRefusal::NoToken),
            Err(refused) => {
                // Whether it went back or not, what is answered is why the
                // address is not verified.
                let back = self.verify.put_back(ports.kv, token, opened.expose());
                let _ = back.await;
                Err(refused)
            }
        }
    }

    /// The address of the account a verification's record `taken` names, kept
    /// as verified where `password` is the account's or it has none: the
    /// account's subject.
    async fn vouched<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        taken: &str,
        password: &Secret<String>,
    ) -> Result<String, SignInRefusal>
    where
        A: Accounts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let (subject, address) = pair(taken, SUBJECT, ADDRESS).ok_or(SignInRefusal::NoToken)?;
        let found = ports.accounts.of(&subject).await.map_err(unkept)?;
        let account = found.ok_or(SignInRefusal::NoToken)?;
        if account.address != address {
            return Err(SignInRefusal::NoToken);
        }
        if account.has_password() {
            self.held(ports, &self.guesses, &by_subject(&subject))
                .await?;
            self.proven(ports.random, Some(account), password)?;
        }
        let verified = ports.accounts.verify(&subject).await;
        verified.map_err(unkept)?;
        Ok(subject)
    }

    /// A token that verifies the address of `to` for the account of
    /// `subject`, kept, and the notice that carries it. Whoever never gets it asks for
    /// it again.
    async fn verifying<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        subject: &str,
        to: Contact,
    ) -> Result<Notice, SignInRefusal>
    where
        A: ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let members = vec![
            (SUBJECT, New::String(subject)),
            (ADDRESS, New::String(to.address())),
        ];
        let issued = self
            .verify
            .issue(ports.kv, ports.random, ports.clock, members);
        Ok(Notice::Verify {
            token: issued.await?,
            lasts: self.verify.lasts(),
            to,
        })
    }

    /// `subject` counted once against `limit`, in the store and by the
    /// clock of `ports`, as [`limited::held`] counts it.
    async fn held<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        limit: &Limit,
        subject: &str,
    ) -> Result<(), SignInRefusal>
    where
        A: ?Sized,
        K: Kv + Current + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        limited::held(ports.kv, ports.clock, &self.limits, &[(limit, subject)]).await
    }

    /// The address `name` counted once against `limit`, and the client
    /// `client` names once against the clients' limit, in the store and by
    /// the clock of `ports`, as [`limited::held`] counts a chain: a client
    /// past its limit uses up nothing of the address's.
    async fn held_with<A, K, R, C>(
        &self,
        ports: &PasswordPorts<'_, A, K, R, C>,
        limit: &Limit,
        name: &str,
        client: Option<&str>,
    ) -> Result<(), SignInRefusal>
    where
        A: ?Sized,
        K: Kv + Current + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        let address = by_address(name);
        let by_client = client.map(limited::by_client);
        let mut chain = vec![(limit, address.as_str())];
        if let Some(client) = &by_client {
            chain.push((&self.clients, client.as_str()));
        }
        limited::held(ports.kv, ports.clock, &self.limits, &chain).await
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
    ) -> Result<(Account, PasswordHash), SignInRefusal> {
        if password.expose().len() > self.most {
            return Err(SignInRefusal::Credentials);
        }
        let Some((account, written)) = found.and_then(with_hash) else {
            let _ = PasswordHash::make(self.making, password, &random);
            return Err(SignInRefusal::Credentials);
        };
        let kept = PasswordHash::read(written.expose())
            .map_err(|_| SignInRefusal::Setting { what: KEPT })?;
        if kept.verifies(password) {
            Ok((account, kept))
        } else {
            Err(SignInRefusal::Credentials)
        }
    }

    /// Whether `password` is one that is chosen here, by its length.
    fn fits(&self, password: &Secret<String>) -> Result<(), SignInRefusal> {
        let password = password.expose();
        if password.len() > self.most {
            return Err(SignInRefusal::PasswordLong);
        }
        if password.chars().count() < self.fewest {
            return Err(SignInRefusal::PasswordShort);
        }
        Ok(())
    }

    /// The hash of `password`, made as the application says with a salt
    /// drawn from `random`.
    fn made<R: Random + ?Sized>(
        &self,
        random: &R,
        password: &Secret<String>,
    ) -> Result<PasswordHash, SignInRefusal> {
        PasswordHash::make(self.making, password, &random).map_err(|error| match error {
            PasswordError::Unsalted => SignInRefusal::Unrandom,
            // bcrypt reads 72 bytes, whatever the application lets a
            // password be.
            PasswordError::TooLong => SignInRefusal::PasswordLong,
            _ => SignInRefusal::Setting { what: HASHING },
        })
    }
}

/// Whether `hash` was kept as the password of `account`, which it is where
/// the account has the hash still that it was read with.
async fn written_over<A: Accounts + ?Sized>(
    accounts: &A,
    account: &Account,
    hash: &PasswordHash,
) -> Result<bool, SignInRefusal> {
    let hash = hash.written();
    let kept = accounts.keep(&account.subject, NewHash::over(account, &hash));
    kept.await.map_err(unkept)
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

#[cfg(test)]
mod tests;
