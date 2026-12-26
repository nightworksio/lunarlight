//! A presented token checked, and what it claims once it holds.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, whole_second};
use lunarlight_crypto::Verifier;
use lunarlight_crypto::jws::Compact;

use crate::error::{Error, Kind};
use crate::format::{MOST_LIFE, MOST_TOKEN_BYTES, carried, purposed, said, typ};
use crate::hash::Hash;
use crate::keys::Keys;
use crate::mint::at;

/// How far the clock of whoever made a token may be from the reader's
/// before a token is refused for its time: a minute, which hosts that keep
/// their clocks set are well within, and which adds little to a token that
/// lasts minutes.
pub const LEEWAY: Duration = Duration::from_secs(60);

/// What a presented token has to be: for a purpose, within a leeway of
/// its times, and from an issuer and for an audience where they are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expect<'a> {
    purpose: &'a str,
    leeway: Duration,
    issuer: Option<&'a str>,
    audience: Option<&'a str>,
}

impl<'a> Expect<'a> {
    /// A token for `purpose`, its times read with [`LEEWAY`].
    #[must_use]
    pub const fn new(purpose: &'a str) -> Self {
        Self {
            purpose,
            leeway: LEEWAY,
            issuer: None,
            audience: None,
        }
    }

    /// The same, made by `issuer`: a token that says another did, or says
    /// nothing, is refused. Where none is named, who a token says made it is
    /// not asked, and [`Claims::issuer`] says it.
    #[must_use]
    pub const fn issuer(self, issuer: &'a str) -> Self {
        Self {
            issuer: Some(issuer),
            ..self
        }
    }

    /// The same, read as `audience`: a token for others, or one that does
    /// not say whom it is for, is refused. Where none is named, a token that
    /// says whom it is for is refused too, since it is not said to be the
    /// reader.
    #[must_use]
    pub const fn audience(self, audience: &'a str) -> Self {
        Self {
            audience: Some(audience),
            ..self
        }
    }

    /// The same, its times read with `leeway`, its whole seconds: a token
    /// issued up to that much after now is valid already, and one that
    /// expired up to that much before now is valid still. A leeway longer
    /// than [`MOST_LIFE`](crate::MOST_LIFE) counts as that: no clock is
    /// that far off, and every language then keeps a spent token until the
    /// same second.
    #[must_use]
    pub const fn leeway(self, leeway: Duration) -> Self {
        Self { leeway, ..self }
    }
}

/// What a token that holds claims.
#[derive(Clone, PartialEq, Eq)]
pub struct Claims {
    key_id: String,
    purpose: String,
    issued: Timestamp,
    expires: Timestamp,
    subject: Option<String>,
    issuer: Option<String>,
    spend: Spend,
}

impl Claims {
    /// The id of the key it was signed under.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// What it is for, which is what was expected.
    #[must_use]
    pub fn purpose(&self) -> &str {
        &self.purpose
    }

    /// When it was issued.
    #[must_use]
    pub const fn issued(&self) -> Timestamp {
        self.issued
    }

    /// When it expires, without the leeway.
    #[must_use]
    pub const fn expires(&self) -> Timestamp {
        self.expires
    }

    /// The subject it carries, where it carries one.
    #[must_use]
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// Who it says made it, where it says: the issuer that was expected,
    /// where one was.
    #[must_use]
    pub fn issuer(&self) -> Option<&str> {
        self.issuer.as_deref()
    }

    /// The hash of the token, by which its issuer finds what it kept of it.
    #[must_use]
    pub const fn hash(&self) -> &Hash {
        &self.spend.hash
    }

    /// What the caller's store is asked to spend it once.
    #[must_use]
    pub const fn spend(&self) -> &Spend {
        &self.spend
    }

    /// The claims, where `written` says that the caller's store took the
    /// [`Spend`] as the first to write it.
    ///
    /// # Errors
    ///
    /// [`Kind::AlreadyUsed`] where it did not: the token was spent before.
    pub fn once(self, written: bool) -> Result<Self, Error> {
        if written {
            Ok(self)
        } else {
            Err(Error::new(Kind::AlreadyUsed))
        }
    }
}

/// Every claim and the hash; the subject is the caller's id, no secret.
impl fmt::Debug for Claims {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Claims")
            .field("id", &self.key_id)
            .field("purpose", &self.purpose)
            .field("issued", &self.issued)
            .field("expires", &self.expires)
            .field("subject", &self.subject)
            .field("issuer", &self.issuer)
            .field("spend", &self.spend)
            .finish()
    }
}

/// What a token used once asks of the caller's store: to write
/// [`hash`](Spend::hash) where nothing is written yet, in one step, and to
/// keep it until [`until`](Spend::until).
///
/// One step is a write the store refuses where the key is there, such as
/// the `Kv` port's `set_if` expecting none, or an insert a unique key
/// refuses. A read and then a write lets two claims that arrive together
/// both find nothing, and both succeed. Whether the write was the first is
/// handed to [`Claims::once`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spend {
    hash: Hash,
    until: Timestamp,
}

impl Spend {
    /// The key the store writes, `sha256:` and the hex of the token's
    /// SHA-256 as [`Hash`](struct@Hash) writes it, so the store holds nothing that opens
    /// anything.
    #[must_use]
    pub const fn hash(&self) -> &Hash {
        &self.hash
    }

    /// Until when the store keeps it: the token's expiry and the leeway it
    /// was read with. After then the token is refused as expired, whatever
    /// the store holds, so the record can go.
    #[must_use]
    pub const fn until(&self) -> Timestamp {
        self.until
    }
}

impl Keys {
    /// The claims of `presented`, where it is a token for what `expect`
    /// says, signed under one of these keys, checked through `verifier`, at
    /// the time `clock` reads.
    ///
    /// Its checks, in the order they are asked, are in the crate's
    /// documentation. A token used once is spent with its
    /// [`spend`](Claims::spend) and [`once`](Claims::once) after this.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPurpose`], [`Kind::BadIssuer`] and [`Kind::BadAudience`]
    /// where what is expected is nothing a token carries; then, of the
    /// token, [`Kind::Malformed`], [`Kind::UnknownKey`],
    /// [`Kind::WrongAlgorithm`], [`Kind::BadSignature`],
    /// [`Kind::WrongPurpose`], [`Kind::WrongIssuer`],
    /// [`Kind::WrongAudience`], [`Kind::NotYetValid`] and
    /// [`Kind::Expired`]; and [`Kind::Crypto`] where `verifier` could
    /// not check with the key.
    pub async fn read<V, C>(
        &self,
        verifier: &V,
        clock: &C,
        presented: &str,
        expect: &Expect<'_>,
    ) -> Result<Claims, Error>
    where
        V: Verifier + ?Sized,
        C: Clock + ?Sized,
    {
        if !purposed(expect.purpose) {
            return Err(Error::new(Kind::BadPurpose));
        }
        if !expect.issuer.is_none_or(carried) {
            return Err(Error::new(Kind::BadIssuer));
        }
        if !expect.audience.is_none_or(carried) {
            return Err(Error::new(Kind::BadAudience));
        }
        let token =
            Compact::read_within(presented, MOST_TOKEN_BYTES).map_err(|_| Kind::Malformed)?;
        // The id picks one of the keys held, and is no place to look for
        // another; and the key says the algorithm, which the header has only
        // to agree with.
        let key_id = token.key_id().ok_or(Kind::UnknownKey)?;
        let (algorithm, key, length) = self.reader(key_id).ok_or(Kind::UnknownKey)?;
        token
            .algorithm(&[algorithm])
            .map_err(|_| Kind::WrongAlgorithm)?;
        // A signature of another length is checked by no key of this kind,
        // and is refused as one that does not hold, without asking.
        let message = token.signing_input().as_bytes();
        let holds = token.signature().len() == length
            && verifier
                .verify(algorithm, key, message, token.signature())
                .await
                .map_err(Error::crypto)?;
        if !holds {
            return Err(Error::new(Kind::BadSignature));
        }
        // Nothing of the header or the claims is believed before this.
        if token.member("typ") != Some(typ(expect.purpose).as_str()) {
            return Err(Error::new(Kind::WrongPurpose));
        }
        let claims = token.unverified_claims().map_err(|_| Kind::Malformed)?;
        let said = said(&claims)?;
        if expect.issuer.is_some() && said.issuer.as_deref() != expect.issuer {
            return Err(Error::new(Kind::WrongIssuer));
        }
        if !said.is_for(expect.audience) {
            return Err(Error::new(Kind::WrongAudience));
        }
        let now = whole_second(clock.now());
        let leeway = i64::try_from(expect.leeway.min(MOST_LIFE).as_secs()).unwrap_or_default();
        if now.saturating_add(leeway) < said.begins {
            return Err(Error::new(Kind::NotYetValid));
        }
        // Both are far within an `i64`: eleven digits, and 400 days.
        let until = said.expires.saturating_add(leeway);
        if now >= until {
            return Err(Error::new(Kind::Expired));
        }
        Ok(Claims {
            key_id: key_id.to_owned(),
            purpose: expect.purpose.to_owned(),
            issued: at(said.issued),
            expires: at(said.expires),
            subject: said.subject,
            issuer: said.issuer,
            spend: Spend {
                hash: Hash::of(presented),
                until: at(until),
            },
        })
    }
}

#[cfg(test)]
mod tests;
