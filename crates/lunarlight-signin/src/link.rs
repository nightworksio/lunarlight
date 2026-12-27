//! A random token, and what it opens, kept until the token is presented.
//!
//! A link that resets a password or verifies an address, and a sign-in
//! or a ceremony that waits for a browser to come back, each hand out a
//! token of 256 random bits and nothing else. What it opens is kept in
//! the store under the token's SHA-256, so a copy of the store opens
//! nothing, and below the kind of thing it is, so a token made for one
//! kind finds nothing as another. Presenting the token takes the record:
//! of any number of requests that carry one token, one is answered.

use std::time::Duration;

use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::{Current, Kv};
use lunarlight_token::Token;

use crate::kept::{self, Place, Record};
use crate::refused::SignInRefusal;

/// The member of a record that holds the second it ends at.
const EXPIRES: &str = "expires";

/// One kind of token: where what its tokens open is kept, how long a
/// token lasts, and what one that opens nothing is refused as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Link {
    place: Place,
    lasts: Duration,
    /// What a token that nothing is kept by is refused as.
    missing: SignInRefusal,
    /// What a token whose time is up is refused as.
    expired: SignInRefusal,
}

impl Link {
    /// Tokens kept as `kind` below [`PREFIX`](crate::PREFIX), each lasting
    /// `lasts`, and refused as [`SignInRefusal::NoToken`] or
    /// [`SignInRefusal::TokenExpired`].
    pub(crate) fn new(kind: &'static str, lasts: Duration) -> Self {
        Self {
            place: Place::new(crate::PREFIX, kind),
            lasts,
            missing: SignInRefusal::NoToken,
            expired: SignInRefusal::TokenExpired,
        }
    }

    /// The same, a token that nothing is kept by refused as `missing`,
    /// and one whose time is up as `expired`: what carries the token
    /// names the refusal its holder reads.
    pub(crate) fn refusing(self, missing: SignInRefusal, expired: SignInRefusal) -> Self {
        Self {
            missing,
            expired,
            ..self
        }
    }

    /// The same, each lasting `lasts`.
    pub(crate) fn lasting(self, lasts: Duration) -> Self {
        Self { lasts, ..self }
    }

    /// The same, kept below `prefix`.
    pub(crate) fn prefix(self, prefix: &str) -> Self {
        Self {
            place: self.place.below(prefix),
            ..self
        }
    }

    /// How long a token lasts.
    pub(crate) const fn lasts(&self) -> Duration {
        self.lasts
    }

    /// Where what the token `presented` opens is kept.
    pub(crate) fn key(&self, presented: &str) -> Vec<String> {
        self.place.of_token(presented)
    }

    /// A token drawn from `random`, and `members` kept under its hash
    /// with the second it ends at.
    ///
    /// # Errors
    ///
    /// As [`issue_for`](Self::issue_for) says.
    #[cfg(feature = "password")]
    pub(crate) async fn issue<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        members: Vec<(&str, New<'_>)>,
    ) -> Result<Token, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let issued = self.issue_for(kv, random, clock, members, self.lasts);
        issued.await
    }

    /// A token as [`issue`](Self::issue) draws it, lasting `lasts` in
    /// place of what tokens of this kind last.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Unrandom`] where no token could be drawn, and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub(crate) async fn issue_for<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        members: Vec<(&str, New<'_>)>,
        lasts: Duration,
    ) -> Result<Token, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let token = Token::random(random).map_err(|_| SignInRefusal::Unrandom)?;
        let expires = whole_second(clock.now()).saturating_add(whole_seconds(lasts));
        let record = Self::ending(members, expires);
        kept::put(kv, &self.key(token.expose()), record).await?;
        Ok(token)
    }

    /// What the token `presented` opens, taken: its record, which is then
    /// no longer kept, whether its time is up or not.
    ///
    /// # Errors
    ///
    /// As [`take_at`](Self::take_at) says.
    #[cfg(feature = "password")]
    pub(crate) async fn take<K, C>(
        &self,
        kv: &K,
        clock: &C,
        presented: &str,
    ) -> Result<Secret<String>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        self.take_at(kv, clock, &self.key(presented)).await
    }

    /// What is kept at `key`, which [`key`](Self::key) named, taken as
    /// [`take`](Self::take) takes it.
    ///
    /// # Errors
    ///
    /// The refusal of a missing token where nothing of this kind is kept
    /// there, taken already among them; that of an expired one where its
    /// time is up; and [`SignInRefusal::Store`] where the store did not
    /// answer.
    #[cfg(any(feature = "oauth", feature = "passkey", feature = "password"))]
    pub(crate) async fn take_at<K, C>(
        &self,
        kv: &K,
        clock: &C,
        key: &[String],
    ) -> Result<Secret<String>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let taken = kept::take(kv, key).await?.ok_or_else(|| self.missing())?;
        let record = self.read(taken)?;
        self.standing(record.expose(), clock)?;
        Ok(record)
    }

    /// `record`, which the token `presented` was taken for, kept again
    /// as it was, the second it ends at with it: for a token that was
    /// taken and then opened nothing for a reason that is not its own.
    ///
    /// Between its taking and this nothing is kept by the token, so of
    /// requests that carry it one at a time is answered still.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Store`] where the store did not answer, and
    /// [`SignInRefusal::Unrandom`] where something is kept by the token
    /// already.
    #[cfg(feature = "password")]
    pub(crate) async fn put_back<K: Kv + Current + ?Sized>(
        &self,
        kv: &K,
        presented: &str,
        record: &str,
    ) -> Result<(), SignInRefusal> {
        kept::put(kv, &self.key(presented), record.to_owned()).await?;
        Ok(())
    }

    /// `kept`, the bytes a record was kept as, as its text.
    ///
    /// # Errors
    ///
    /// The refusal of a missing token where they are no text.
    pub(crate) fn read(&self, kept: Vec<u8>) -> Result<Secret<String>, SignInRefusal> {
        let text = String::from_utf8(kept).map_err(|_| self.missing())?;
        Ok(Secret::new(text))
    }

    /// Whether what `record` holds still stands at the time `clock`
    /// reads.
    ///
    /// # Errors
    ///
    /// The refusal of a missing token where the record holds no second
    /// it ends at, and that of an expired one from that second on.
    pub(crate) fn standing<C>(&self, record: &str, clock: &C) -> Result<(), SignInRefusal>
    where
        C: Clock + ?Sized,
    {
        let expires = Self::ends(record).ok_or_else(|| self.missing())?;
        if whole_second(clock.now()) >= expires {
            return Err(self.expired.clone());
        }
        Ok(())
    }

    /// The second `record` ends at, where it holds one.
    pub(crate) fn ends(record: &str) -> Option<i64> {
        Record::read(record)?.number(EXPIRES)
    }

    /// The record of `members` and the second `expires` they end at.
    pub(crate) fn ending(members: Vec<(&str, New<'_>)>, expires: i64) -> String {
        let expires = expires.to_string();
        let mut members: Vec<(&str, New<'_>)> = members;
        members.push((EXPIRES, New::Number(&expires)));
        New::Object(members).compact()
    }

    /// What a token that nothing is kept by is refused as.
    pub(crate) fn missing(&self) -> SignInRefusal {
        self.missing.clone()
    }
}
