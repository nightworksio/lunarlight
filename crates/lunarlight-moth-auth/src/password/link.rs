//! The token of a link, and what it opens, kept until the link is
//! followed.
//!
//! A link that resets a password or verifies an address carries a token
//! of 256 random bits and nothing else. What it opens is kept in the
//! store under the token's SHA-256, so a copy of the store opens nothing,
//! and below the kind of link it is, so a token made for one kind finds
//! nothing as another. Following the link takes the record: of any
//! number of requests that carry one token, one is answered.

use std::time::Duration;

use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::Kv;
use lunarlight_token::Token;

use crate::kept::{self, Place, Record};
use crate::refused::AuthRefusal;

/// The member of a link's record that holds the second it ends at.
const EXPIRES: &str = "expires";

/// One kind of link: where what its tokens open is kept, and how long a
/// token lasts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Link {
    place: Place,
    lasts: Duration,
}

impl Link {
    /// Links kept as `kind` below [`PREFIX`](crate::PREFIX), each lasting
    /// `lasts`.
    pub(crate) fn new(kind: &'static str, lasts: Duration) -> Self {
        Self {
            place: Place::new(crate::PREFIX, kind),
            lasts,
        }
    }

    /// The same, each lasting `lasts`.
    pub(crate) const fn lasting(mut self, lasts: Duration) -> Self {
        self.lasts = lasts;
        self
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

    /// A token drawn from `random`, and `members` kept under its hash
    /// with the second it ends at.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Unrandom`] where no token could be drawn, and
    /// [`AuthRefusal::Store`] where the store did not answer.
    pub(crate) async fn issue<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        members: Vec<(&str, New<'_>)>,
    ) -> Result<Token, AuthRefusal>
    where
        K: Kv + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let token = Token::random(random).map_err(|_| AuthRefusal::Unrandom)?;
        let expires = whole_second(clock.now())
            .saturating_add(whole_seconds(self.lasts))
            .to_string();
        let mut members: Vec<(&str, New<'_>)> = members;
        members.push((EXPIRES, New::Number(&expires)));
        let record = New::Object(members).compact();
        kept::put(kv, &self.place.of_token(token.expose()), record).await?;
        Ok(token)
    }

    /// What the token `presented` opens, taken: its record, which is then
    /// no longer kept, whether its time is up or not.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::NoToken`] where nothing of this kind is kept by the
    /// token, taken already among them; [`AuthRefusal::TokenExpired`]
    /// where its time is up; and [`AuthRefusal::Store`] where the store
    /// did not answer.
    pub(crate) async fn take<K, C>(
        &self,
        kv: &K,
        clock: &C,
        presented: &str,
    ) -> Result<Secret<String>, AuthRefusal>
    where
        K: Kv + ?Sized,
        C: Clock + ?Sized,
    {
        let key = self.place.of_token(presented);
        let taken = kept::take(kv, &key).await?.ok_or(AuthRefusal::NoToken)?;
        let record: Secret<String> =
            Secret::new(String::from_utf8(taken).map_err(|_| AuthRefusal::NoToken)?);
        let expires = Record::read(record.expose())
            .and_then(|record| record.number(EXPIRES))
            .ok_or(AuthRefusal::NoToken)?;
        if whole_second(clock.now()) >= expires {
            return Err(AuthRefusal::TokenExpired);
        }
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
    /// [`AuthRefusal::Store`] where the store did not answer, and
    /// [`AuthRefusal::Unrandom`] where something is kept by the token
    /// already.
    pub(crate) async fn put_back<K: Kv + ?Sized>(
        &self,
        kv: &K,
        presented: &str,
        record: &str,
    ) -> Result<(), AuthRefusal> {
        let key = self.place.of_token(presented);
        kept::put(kv, &key, record.to_owned()).await?;
        Ok(())
    }
}
