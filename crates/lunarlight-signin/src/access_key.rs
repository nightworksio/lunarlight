//! Access keys people make: a credential a person names, limits by scopes
//! and an expiry, sees listed and revokes, for a script or a service that
//! acts for them.
//!
//! A key is a bearer credential (RFC 6750) that the store is asked about on
//! every request, so revoking one ends it at once. It is 160 random bits,
//! which nobody guesses, so what is kept of it is its SHA-256 and nothing
//! else needs to slow a guess down: a copy of the store opens nothing.
//!
//! It is written so that a leaked one is found: the application's own mark,
//! `_`, and [`KEY_DIGITS`] hex digits with [`KEY_CHECK_DIGITS`] more worked
//! out from them. A scanner of secrets knows the mark, and tells a key from
//! a text that looks like one by the check; so does the application, which
//! refuses a key mistyped or cut short without asking the store.
//!
//! Whoever makes a key hands on no more than they have: a [`Maker`] says
//! whose the key is and which scopes they hold, and a key asked for with
//! another is not made.

use std::fmt;
use std::time::Duration;

use http::HeaderMap;
use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_secret::{Secret, same};
use lunarlight_store::{Current, Kv};
use lunarlight_token::{HASH_PREFIX, Hash};

use crate::bearer::Bearers;
use crate::contacts::{Contacts, reached, tell};
use crate::drawn::drawn_hex;
use crate::kept::{self, Place, Record};
use crate::kind;
use crate::notice::Notice;
use crate::outbox::Outbox;
use crate::refused::{SignInRefusal, stored};
use crate::scope::{granted, is_scope};
use crate::session::{FRESH, Session, Sessions};

/// The random bytes of a key: 160 bits, past the 112 at which NIST SP
/// 800-63B (section 3.1.2.2) takes a plain hash of a kept secret for
/// enough.
const KEY_BYTES: usize = 20;

/// The hex digits a key's random bytes are written in.
pub const KEY_DIGITS: usize = 2 * KEY_BYTES;

/// The hex digits that check a key, after its random ones: the first of the
/// SHA-256 of all that stands before them. One text in some four billion
/// that is no key passes it.
pub const KEY_CHECK_DIGITS: usize = 8;

/// The fewest characters of the mark an application's keys begin with.
pub const FEWEST_MARK: usize = 2;

/// The most characters of the mark an application's keys begin with.
pub const MOST_MARK: usize = 16;

/// The most bytes of a key's name.
pub const MOST_KEY_NAME: usize = 100;

/// The most keys one person holds at a time unless the application says.
pub const MOST_KEYS: usize = 50;

/// The longest a key lasts unless the application says: a year and a day,
/// so that one made for a year can be.
pub const MOST_KEY_LASTS: Duration = Duration::from_hours(366 * 24);

/// How often, at most, a key's last use is written: a use is told to the
/// hour, and a key asked with a thousand times in it costs one write.
pub const KEY_TOUCH: Duration = Duration::from_hours(1);

/// What setting the refusal of a mark that is none names.
const MARK: &str = "access keys' mark";

/// Why an access key a request carries is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyFault {
    /// It is not written as a key of this application is, or its check does
    /// not hold: mistyped, cut short, or another credential.
    Mistyped,
    /// The store holds none such: never made here, or revoked.
    Unknown,
    /// Its time is up.
    Expired,
    /// It was made in a session that was ended with all its holder's, as by
    /// a password that was reset, or by a key that was.
    Ended,
}

impl KeyFault {
    /// Its name, in `snake_case`, for the application's log.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mistyped => "mistyped",
            Self::Unknown => "unknown",
            Self::Expired => "expired",
            Self::Ended => "ended",
        }
    }
}

/// The ports an access key is made through, as a handler holds them in its
/// context: where a person is told of it and what sends that, the store, the
/// source of random bytes, and the clock.
///
/// Its `Debug` shows none of them.
pub struct KeyPorts<'p, A: ?Sized, K: ?Sized, R: ?Sized, C: ?Sized> {
    /// Where the person of an account is reached.
    pub contacts: &'p A,
    /// Where what they are told waits until the request was answered.
    pub outbox: &'p Outbox,
    /// The store a key is kept in.
    pub kv: &'p K,
    /// Where a key is drawn from.
    pub random: &'p R,
    /// The time a key is made at.
    pub clock: &'p C,
}

impl<A: ?Sized, K: ?Sized, R: ?Sized, C: ?Sized> fmt::Debug for KeyPorts<'_, A, K, R, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyPorts").finish_non_exhaustive()
    }
}

/// Why an access key is not made as it was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unmade {
    /// Its name is empty, longer than [`MOST_KEY_NAME`] bytes, or holds a
    /// control character.
    Name,
    /// It would last less than a second, longer than a key does here, or
    /// longer than the key that makes it.
    Lasts,
    /// A scope asked for is none that OAuth writes.
    Scope,
    /// A scope asked for is one its maker does not have.
    Beyond,
    /// Its maker holds as many keys as one person does here.
    TooMany,
}

impl Unmade {
    /// Its name, in `snake_case`, for the application to say which it was.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Lasts => "lasts",
            Self::Scope => "scope",
            Self::Beyond => "beyond",
            Self::TooMany => "too_many",
        }
    }
}

/// `reason`, as a refusal.
const fn unmade(reason: Unmade) -> SignInRefusal {
    SignInRefusal::Unmade { reason }
}

/// `reason`, as a refusal.
const fn faulty(reason: KeyFault) -> SignInRefusal {
    SignInRefusal::AccessKey { reason }
}

/// How an application's access keys are written, how long they last, how
/// many a person holds, what ends them, and where they are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessKeys {
    mark: String,
    held: Option<Sessions>,
    longest: Duration,
    most: usize,
    fresh: Duration,
    keys: Place,
    owned: Place,
}

impl AccessKeys {
    /// Keys that begin with `mark` and `_`, such as `acme` for `acme_…`:
    /// [`FEWEST_MARK`] to [`MOST_MARK`] lower-case ASCII letters and digits,
    /// the first a letter, chosen so that no other application's keys begin
    /// so.
    ///
    /// A key ends with its holder's sessions, as `sessions` keeps them: it is
    /// of the session it was made in, and is refused once that one is ended
    /// with all the others. So whoever got into an account and made a key is
    /// out once its holder resets the password, a key asked for before the
    /// reset and made after it among them. `sessions` are the ones the
    /// application's sessions are kept by.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `mark` is none.
    pub fn new(mark: &str, sessions: Sessions) -> Result<Self, SignInRefusal> {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
        if !(FEWEST_MARK..=MOST_MARK).contains(&mark.len())
            || !mark.starts_with(|first: char| first.is_ascii_lowercase())
            || !mark.bytes().all(plain)
        {
            return Err(SignInRefusal::Setting { what: MARK });
        }
        Ok(Self {
            mark: mark.to_owned(),
            held: Some(sessions),
            longest: MOST_KEY_LASTS,
            most: MOST_KEYS,
            fresh: FRESH,
            keys: Place::new(crate::PREFIX, kind::KEY),
            owned: Place::new(crate::PREFIX, kind::KEY_OF),
        })
    }

    /// The same, a key taken until it expires or is revoked, whatever
    /// became of its holder's sessions.
    ///
    /// What it gives up is in its name: a key somebody else made in an
    /// account outlives the reset that put them out of it, until its holder
    /// finds it in their list. The application then shows that list, or
    /// revokes what is on it, where a password is reset.
    #[must_use]
    pub fn outliving_resets(self) -> Self {
        Self { held: None, ..self }
    }

    /// The same, no key lasting longer than `longest`.
    #[must_use]
    pub const fn longest(mut self, longest: Duration) -> Self {
        self.longest = longest;
        self
    }

    /// The same, nobody holding more than `most` keys at a time. One that
    /// opens nothing any more, as its time is up or its holder's sessions
    /// were ended, does not count.
    ///
    /// The limit is a soft one: keys are counted before one is made, so keys
    /// asked for in the same moment may pass it by as many as those are.
    #[must_use]
    pub const fn most(mut self, most: usize) -> Self {
        self.most = most;
        self
    }

    /// The same, a person making a key within `fresh` of their sign-in, in
    /// place of [`FRESH`].
    #[must_use]
    pub const fn fresh(mut self, fresh: Duration) -> Self {
        self.fresh = fresh;
        self
    }

    /// The same, kept below `prefix` in the store, beside what else the
    /// application keeps there.
    #[must_use]
    pub fn prefix(self, prefix: &str) -> Self {
        Self {
            keys: self.keys.below(prefix),
            owned: self.owned.below(prefix),
            ..self
        }
    }

    /// The regular expression a key is found by, for a scanner of secrets
    /// and for what withholds them from a log. What it finds is a key where
    /// its last [`KEY_CHECK_DIGITS`] digits are the first of the SHA-256 of
    /// what stands before them.
    #[must_use]
    pub fn pattern(&self) -> String {
        let digits = KEY_DIGITS.saturating_add(KEY_CHECK_DIGITS);
        format!(r"\b{}_[0-9a-f]{{{digits}}}\b", self.mark)
    }

    /// A key made for `maker` as `asked` says, drawn from the random bytes of
    /// `ports` and kept in their store as its SHA-256: the one answer that
    /// holds the key itself, for its maker to see once.
    ///
    /// [`Notice::AccessKey`] is put in the outbox for the address the person
    /// is reached at, so whoever did not make it learns of it.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Unmade`] where it is not made as it was asked for,
    /// a scope its maker does not have among the reasons;
    /// [`SignInRefusal::NotFresh`] where the person who makes it signed in too
    /// long ago; [`SignInRefusal::Unrandom`] where nothing could be drawn; and
    /// [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where either
    /// did not answer.
    pub async fn make<A, K, R, C>(
        &self,
        ports: &KeyPorts<'_, A, K, R, C>,
        maker: &Maker,
        asked: &NewKey,
    ) -> Result<MadeKey, SignInRefusal>
    where
        A: Contacts + ?Sized,
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let kv = ports.kv;
        if let By::Session(session) = &maker.by {
            session.kept_at()?;
            session.signed_in_within(ports.clock, self.fresh)?;
        }
        let created = whole_second(ports.clock.now());
        let expires = created.saturating_add(whole_seconds(asked.lasts));
        self.fits(maker, asked).map_err(unmade)?;
        // A key that could make one lasting longer would have no end.
        if matches!(maker.by, By::Key { expires: until } if expires > until) {
            return Err(unmade(Unmade::Lasts));
        }
        let listed = self.list(kv, ports.clock, &maker.subject).await?;
        if listed.iter().filter(|key| key.stands()).count() >= self.most {
            return Err(unmade(Unmade::TooMany));
        }
        let secret = self.written(drawn_hex(ports.random, KEY_BYTES)?.expose());
        let hash = Hash::of(secret.expose());
        let entry = AccessKey {
            id: hash.hex(),
            subject: maker.subject.clone(),
            name: asked.name.clone(),
            scopes: asked.scopes.clone(),
            epoch: maker.epoch,
            created,
            expires,
            used: None,
        };
        let told = reached(ports.contacts, &entry.subject).await?;
        // A list is as long as a person may hold keys, so the oldest that
        // opens nothing goes for the new one.
        if listed.len() >= self.most
            && let Some(ended) = listed.iter().find(|key| !key.stands())
        {
            self.forget(kv, &entry.subject, ended.key()).await?;
        }
        // The key is kept before it is listed: one that could not be listed
        // is one nobody was shown.
        kept::put(kv, &self.keys.of_hash(&hash), entry.written()).await?;
        let listed = self.owned.of_each(&entry.subject, &hash);
        kept::put(kv, &listed, String::new()).await?;
        let name = entry.name.clone();
        tell(ports.outbox, told, |to| Notice::AccessKey { to, name });
        Ok(MadeKey { secret, entry })
    }

    /// The access key the request's `headers` carry in their
    /// `Authorization`, as RFC 6750 has a bearer credential carried, at the
    /// time `clock` reads.
    ///
    /// It is written as used now where that was last written
    /// [`KEY_TOUCH`] ago or more, so a request costs a write once in a
    /// while and a read of the key, and of its holder's sessions, each
    /// time. One that is not written as a key is costs nothing.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoBearer`] where they carry no bearer credential;
    /// [`SignInRefusal::Unread`] where their `Authorization` cannot be read;
    /// [`SignInRefusal::AccessKey`] where it is none that is taken, whose
    /// [`KeyFault`] says why to the log alone; [`SignInRefusal::Store`]
    /// where the store did not answer; and [`SignInRefusal::Setting`] where
    /// what is kept of the holder's sessions cannot be read.
    pub async fn check<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<AccessKey, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let presented = Bearers::presented(headers)?;
        if !self.is_written(presented.expose()) {
            return Err(faulty(KeyFault::Mistyped));
        }
        let hash = Hash::of(presented.expose());
        let place = self.keys.of_hash(&hash);
        let stamped = kept::read(kv, &place).await?;
        let stamped = stamped.ok_or(faulty(KeyFault::Unknown))?;
        let mut key = AccessKey::read(&hash, &stamped.value).ok_or(faulty(KeyFault::Unknown))?;
        let now = whole_second(clock.now());
        let under = self.under(kv, &key.subject).await?;
        if let Some(reason) = key.fault(now, under) {
            return Err(faulty(reason));
        }
        let touch = whole_seconds(KEY_TOUCH);
        if key
            .used
            .is_none_or(|used| now.saturating_sub(used) >= touch)
        {
            key.used = Some(now);
            // A write lost to a request that wrote first loses nothing:
            // that one wrote it as used as late, or revoked it.
            kept::written(kv, &place, &key.written(), Some(stamped.versionstamp)).await?;
        }
        Ok(key)
    }

    /// Every key of `subject`, the oldest first: what a person's list of them
    /// shows. None of them holds the key itself.
    ///
    /// Those that open nothing any more by the time `clock` reads are among
    /// them, each with its [`fault`](ListedKey::fault), so that a person whose
    /// script stopped after a reset sees why. They are listed until they are
    /// revoked, swept or gone for a new one.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Store`] where the store did not answer, and
    /// [`SignInRefusal::Setting`] where what is kept of the holder's sessions
    /// cannot be read.
    pub async fn list<K, C>(
        &self,
        kv: &K,
        clock: &C,
        subject: &str,
    ) -> Result<Vec<ListedKey>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let now = whole_second(clock.now());
        let listed = kv.keys(&self.owned.of_token(subject)).await;
        let listed = listed.map_err(|error| stored(&error))?;
        let mut keys = Vec::new();
        for place in listed {
            let Some(hash) = place.last().and_then(|id| identified(id)) else {
                continue;
            };
            match self.found(kv, subject, &hash).await? {
                Some(key) => keys.push(key),
                // A key is kept before it is listed, so one that is listed
                // and not kept was revoked and no more.
                None => kept::remove(kv, &place).await?,
            }
        }
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        keys.sort_by(|one, other| (one.created, &one.id).cmp(&(other.created, &other.id)));
        let under = self.under(kv, subject).await?;
        let listed = keys.into_iter().map(|key| ListedKey {
            fault: key.fault(now, under),
            key,
        });
        Ok(listed.collect())
    }

    /// The key of `subject` whose [`id`](AccessKey::id) is `id`, revoked:
    /// the next request that carries it is refused.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFound`] where `subject` has no such key, which
    /// says the same, for the same read of the store, of a key that is
    /// somebody else's; and [`SignInRefusal::Store`] where the store did
    /// not answer, the key then revoked or not.
    pub async fn revoke<K>(&self, kv: &K, subject: &str, id: &str) -> Result<(), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        const MISSING: SignInRefusal = SignInRefusal::NotFound { hidden: None };
        let hash = identified(id).ok_or(MISSING)?;
        let key = self.found(kv, subject, &hash).await?.ok_or(MISSING)?;
        self.forget(kv, subject, &key).await
    }

    /// `key` of `subject` removed, and its place in their list after it.
    async fn forget<K>(&self, kv: &K, subject: &str, key: &AccessKey) -> Result<(), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        let mut listed = self.owned.of_token(subject);
        listed.push(key.id.clone());
        kept::gone(kv, &self.keys.named(&key.id)).await?;
        kept::remove(kv, &listed).await
    }

    /// The number `subject`'s keys stand under; none where theirs outlive
    /// their sessions.
    async fn under<K>(&self, kv: &K, subject: &str) -> Result<Option<i64>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        match &self.held {
            Some(sessions) => sessions.under(kv, subject).await.map(Some),
            None => Ok(None),
        }
    }

    /// The key whose hash is `hash`, where it is kept and `subject`'s.
    async fn found<K>(
        &self,
        kv: &K,
        subject: &str,
        hash: &Hash,
    ) -> Result<Option<AccessKey>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        let stamped = kept::read(kv, &self.keys.of_hash(hash)).await?;
        let key = stamped.and_then(|stamped| AccessKey::read(hash, &stamped.value));
        Ok(key.filter(|key| key.subject == subject))
    }

    /// Whether `maker` may have a key made as `asked` says.
    fn fits(&self, maker: &Maker, asked: &NewKey) -> Result<(), Unmade> {
        let name = &asked.name;
        if name.is_empty() || name.len() > MOST_KEY_NAME || name.contains(char::is_control) {
            return Err(Unmade::Name);
        }
        if asked.lasts < Duration::from_secs(1) || asked.lasts > self.longest {
            return Err(Unmade::Lasts);
        }
        if !asked.scopes.iter().all(|scope| is_scope(scope)) {
            return Err(Unmade::Scope);
        }
        if !asked
            .scopes
            .iter()
            .all(|scope| maker.scopes.contains(scope))
        {
            return Err(Unmade::Beyond);
        }
        Ok(())
    }

    /// The key whose random digits are `random`, as it is written: the mark,
    /// `_`, the digits, and what checks them.
    fn written(&self, random: &str) -> Secret<String> {
        let checked = format!("{}_{random}", self.mark);
        let check = check(&checked);
        Secret::new(checked + &check)
    }

    /// Whether `presented` is written as a key of this application is: its
    /// mark, `_`, and as many characters as it has, which its check holds
    /// for.
    fn is_written(&self, presented: &str) -> bool {
        let digits = presented
            .strip_prefix(self.mark.as_str())
            .and_then(|rest| rest.strip_prefix('_'))
            .and_then(|digits| digits.split_at_checked(KEY_DIGITS));
        digits.is_some_and(|(random, checking)| {
            let checked = format!("{}_{random}", self.mark);
            same(check(&checked).as_bytes(), checking.as_bytes())
        })
    }
}

/// The digits that check `checked`, all of a key that stands before them.
fn check(checked: &str) -> String {
    Hash::of(checked)
        .hex()
        .chars()
        .take(KEY_CHECK_DIGITS)
        .collect()
}

/// The hash a key's `id` is of, where it is one.
fn identified(id: &str) -> Option<Hash> {
    Hash::read(&format!("{HASH_PREFIX}{id}")).ok()
}

/// Who makes an access key: whose it will be, and the scopes they have,
/// none of which but those a key is given.
///
/// The scopes are the application's to say, of the person's role say, and
/// are read as the key is made. One the person loses later stays the key's
/// until it is revoked, so an application whose people lose rights asks
/// its policy of a key's holder too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maker {
    subject: String,
    scopes: Vec<String>,
    /// The number of its subject's sessions it stands under.
    epoch: i64,
    by: By,
}

/// What a key is made by.
#[derive(Debug, Clone, PartialEq, Eq)]
enum By {
    /// A person, in the session they are signed in to.
    Session(Box<Session>),
    /// Another key, which no key it makes outlives.
    Key {
        /// The second its time is up at.
        expires: i64,
    },
}

impl Maker {
    /// The person signed in to `session`, who has `scopes`.
    ///
    /// They make a key within [`FRESH`] of their sign-in: a key outlives the
    /// session it is made in, so whoever took one is not to make it.
    #[must_use]
    pub fn signed_in<S: Into<String>>(
        session: &Session,
        scopes: impl IntoIterator<Item = S>,
    ) -> Self {
        Self {
            subject: session.subject().to_owned(),
            scopes: scopes.into_iter().map(Into::into).collect(),
            epoch: session.under(),
            by: By::Session(Box::new(session.clone())),
        }
    }
}

/// The holder of a key that makes another: with the scopes of that key and
/// no others, whatever its holder has, and until that key's time is up at
/// most, ended with the holder's sessions as that key is. Revoking a key
/// leaves those it made, which its holder's list shows.
impl From<&AccessKey> for Maker {
    fn from(key: &AccessKey) -> Self {
        Self {
            subject: key.subject.clone(),
            scopes: key.scopes.clone(),
            epoch: key.epoch,
            by: By::Key {
                expires: key.expires,
            },
        }
    }
}

/// An access key asked for: what its maker calls it, how long it lasts and
/// what it may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewKey {
    name: String,
    scopes: Vec<String>,
    lasts: Duration,
}

impl NewKey {
    /// A key its maker calls `name`, which lasts `lasts`, with no scope: it
    /// says whose it is, and opens no route that asks for one.
    #[must_use]
    pub fn new(name: impl Into<String>, lasts: Duration) -> Self {
        Self {
            name: name.into(),
            scopes: Vec::new(),
            lasts,
        }
    }

    /// The same, with one more scope. One it has already is given once.
    #[must_use]
    pub fn scope(mut self, scope: impl Into<String>) -> Self {
        let scope = scope.into();
        if !self.scopes.contains(&scope) {
            self.scopes.push(scope);
        }
        self
    }
}

/// An access key just made: the key itself, which nothing shows again, and
/// what is kept of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeKey {
    secret: Secret<String>,
    entry: AccessKey,
}

impl MadeKey {
    /// The key, for its maker to see once and to keep.
    #[must_use]
    pub const fn secret(&self) -> &Secret<String> {
        &self.secret
    }

    /// What is kept of it, as a list shows it.
    #[must_use]
    pub const fn entry(&self) -> &AccessKey {
        &self.entry
    }
}

/// An access key in its holder's list, and whether it opens anything still.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedKey {
    key: AccessKey,
    fault: Option<KeyFault>,
}

impl ListedKey {
    /// The key: its name, its scopes and its times.
    #[must_use]
    pub const fn key(&self) -> &AccessKey {
        &self.key
    }

    /// Why a request that carries it is refused: [`KeyFault::Expired`] or
    /// [`KeyFault::Ended`]. None where it is taken.
    #[must_use]
    pub const fn fault(&self) -> Option<KeyFault> {
        self.fault
    }

    /// Whether a request that carries it is let in.
    #[must_use]
    pub const fn stands(&self) -> bool {
        self.fault.is_none()
    }
}

/// An access key as it is kept, which a list shows and a request that
/// carried it is answered by: everything of it but the key itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessKey {
    id: String,
    subject: String,
    name: String,
    scopes: Vec<String>,
    /// The number of its holder's sessions it was made under.
    epoch: i64,
    created: i64,
    expires: i64,
    used: Option<i64>,
}

impl AccessKey {
    /// Its id, which revokes it: the 64 hex digits of its SHA-256, no
    /// secret, and nothing a request could carry in its place.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whose it is: the application's id of whoever made it.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// What its maker called it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The scopes it was given.
    #[must_use]
    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    /// When it was made, in seconds since 1970.
    #[must_use]
    pub const fn created(&self) -> i64 {
        self.created
    }

    /// When its time is up, in seconds since 1970.
    #[must_use]
    pub const fn expires(&self) -> i64 {
        self.expires
    }

    /// When it was last written as used, in seconds since 1970, at most
    /// [`KEY_TOUCH`] before its last use; none where it never was used.
    #[must_use]
    pub const fn used(&self) -> Option<i64> {
        self.used
    }

    /// That it was given every one of `needs`: what a route asks of the key
    /// it is called with.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Scope`] where it lacks one.
    pub fn granted(&self, needs: &'static [&'static str]) -> Result<(), SignInRefusal> {
        granted(&self.scopes, needs)
    }

    /// Why it is not taken at the second `now`, where it is not: its holder's
    /// keys stand under the number `under`, or whatever number it is where
    /// there is none.
    fn fault(&self, now: i64, under: Option<i64>) -> Option<KeyFault> {
        if now >= self.expires {
            Some(KeyFault::Expired)
        } else if under.is_some_and(|under| under != self.epoch) {
            Some(KeyFault::Ended)
        } else {
            None
        }
    }

    /// The key whose hash is `hash` that `value` keeps, where it keeps one.
    fn read(hash: &Hash, value: &[u8]) -> Option<Self> {
        let record = Record::read(std::str::from_utf8(value).ok()?)?;
        let scopes = record.text("scopes")?.split_ascii_whitespace();
        Some(Self {
            id: hash.hex(),
            subject: record.text("subject")?.to_owned(),
            name: record.text("name")?.to_owned(),
            scopes: scopes.map(str::to_owned).collect(),
            epoch: record.number("epoch")?,
            created: record.number("created")?,
            expires: record.number("expires")?,
            used: record.number("used"),
        })
    }

    /// It, as the store keeps it.
    fn written(&self) -> String {
        let scopes = self.scopes.join(" ");
        let epoch = self.epoch.to_string();
        let (created, expires) = (self.created.to_string(), self.expires.to_string());
        let used = self.used.map(|used| used.to_string());
        let mut members = vec![
            ("subject", New::String(&self.subject)),
            ("name", New::String(&self.name)),
            ("scopes", New::String(&scopes)),
            ("epoch", New::Number(&epoch)),
            ("created", New::Number(&created)),
            ("expires", New::Number(&expires)),
        ];
        members.extend(used.as_deref().map(|used| ("used", New::Number(used))));
        New::Object(members).compact()
    }
}

#[cfg(test)]
mod tests;
