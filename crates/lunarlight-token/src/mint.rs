//! A token made for a purpose, to last a while.

use std::fmt;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use lunarlight_clock::{Clock, whole_second};
use lunarlight_crypto::Signer;
use lunarlight_rand::Random;

use crate::error::{Error, Kind};
use crate::format::{
    MOST_LIFE, MOST_SECOND, MOST_SUBJECT_BYTES, NONCE_BYTES, name, signed, unsigned,
};
use crate::hash::Hash;
use crate::keys::Signing;
use crate::token::Token;

/// What a token is made for: a purpose, how long it lasts, and a subject
/// where it carries one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mint<'a> {
    purpose: &'a str,
    lasts: Duration,
    subject: Option<&'a str>,
}

impl<'a> Mint<'a> {
    /// A token for `purpose` that lasts `lasts`, its whole seconds, from
    /// when it is made.
    ///
    /// A token opens what it is for to whoever holds it, so it lasts no
    /// longer than its holder needs: a magic link minutes, an invite days.
    #[must_use]
    pub const fn new(purpose: &'a str, lasts: Duration) -> Self {
        Self {
            purpose,
            lasts,
            subject: None,
        }
    }

    /// The same, carrying `subject`: who or what it is about, such as the
    /// id of an invite or an account. It can be read from the token by
    /// anyone who holds it, so it is an id and not a secret, and not more
    /// than [`MOST_SUBJECT_BYTES`].
    #[must_use]
    pub const fn subject(self, subject: &'a str) -> Self {
        Self {
            subject: Some(subject),
            ..self
        }
    }
}

/// A token that was made, with what its owner keeps of it.
#[derive(Clone, PartialEq, Eq)]
pub struct Minted {
    token: Token,
    hash: Hash,
    issued: Timestamp,
    expires: Timestamp,
}

impl Minted {
    /// The token, which goes to its holder and is kept by no one else.
    #[must_use]
    pub const fn token(&self) -> &Token {
        &self.token
    }

    /// What its issuer keeps in its place, where it keeps anything: a
    /// token found or revoked later is found by this.
    #[must_use]
    pub const fn hash(&self) -> &Hash {
        &self.hash
    }

    /// When it was issued, to the second.
    #[must_use]
    pub const fn issued(&self) -> Timestamp {
        self.issued
    }

    /// When it expires.
    #[must_use]
    pub const fn expires(&self) -> Timestamp {
        self.expires
    }

    /// The token alone.
    #[must_use]
    pub fn into_token(self) -> Token {
        self.token
    }
}

/// Its hash and its times, and the token's redaction.
impl fmt::Debug for Minted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Minted")
            .field("token", &self.token)
            .field("hash", &self.hash)
            .field("issued", &self.issued)
            .field("expires", &self.expires)
            .finish()
    }
}

impl Signing {
    /// A token as `mint` asks, signed with this key through `signer`,
    /// issued at the second `clock` reads, with its nonce drawn from
    /// `random`.
    ///
    /// # Errors
    ///
    /// In the order they are asked: [`Kind::BadPurpose`], [`Kind::BadLasts`]
    /// and [`Kind::BadSubject`] where `mint` is outside what a token
    /// carries, [`Kind::BadTime`] where the clock reads before 1970 or so
    /// late that the token would expire past
    /// [`MOST_SECOND`](crate::MOST_SECOND), [`Kind::Unrandom`] where
    /// `random` had no bytes to give, and [`Kind::Crypto`] where `signer`
    /// could not sign with the key.
    pub async fn mint<S, R, C>(
        &self,
        signer: &S,
        random: &R,
        clock: &C,
        mint: &Mint<'_>,
    ) -> Result<Minted, Error>
    where
        S: Signer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        if !name(mint.purpose) {
            return Err(Error::new(Kind::BadPurpose));
        }
        let lasts = mint.lasts.as_secs();
        if !(1..=MOST_LIFE.as_secs()).contains(&lasts) {
            return Err(Error::new(Kind::BadLasts));
        }
        if mint
            .subject
            .is_some_and(|subject| subject.is_empty() || subject.len() > MOST_SUBJECT_BYTES)
        {
            return Err(Error::new(Kind::BadSubject));
        }
        let issued = whole_second(clock.now());
        // `lasts` is at most `MOST_LIFE`, so it is an `i64`.
        let expires = i64::try_from(lasts)
            .ok()
            .and_then(|lasts| issued.checked_add(lasts))
            .filter(|expires| issued >= 0 && *expires <= MOST_SECOND)
            .ok_or(Error::new(Kind::BadTime))?;
        let mut nonce = [0; NONCE_BYTES];
        random.fill(&mut nonce).map_err(Error::random)?;
        let unsigned = unsigned(
            self.id(),
            mint.purpose,
            issued,
            expires,
            &nonce,
            mint.subject,
        );
        let (algorithm, key) = self.signer();
        let signature = signer
            .sign(algorithm, key, &signed(&unsigned))
            .await
            .map_err(Error::crypto)?;
        let token = Token::new(format!("{unsigned}.{}", URL_SAFE_NO_PAD.encode(&signature)));
        Ok(Minted {
            hash: token.hash(),
            token,
            issued: at(issued),
            expires: at(expires),
        })
    }
}

/// The instant `second` seconds after 1970, which every second a token is
/// written at is.
pub(crate) fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap_or(Timestamp::MAX)
}

#[cfg(test)]
mod tests;
