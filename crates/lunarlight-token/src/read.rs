//! A presented token checked, and what it claims once it holds.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;

use crate::error::{Error, Kind};
use crate::format::{self, MOST_LIFE, name, signed};
use crate::hash::Hash;
use crate::keys::Keys;
use crate::mint::at;

/// How far the clock of whoever made a token may be from the reader's
/// before a token is refused for its time: a minute, which hosts that keep
/// their clocks set are well within, and which adds little to a token that
/// lasts minutes.
pub const LEEWAY: Duration = Duration::from_secs(60);

/// What a presented token has to be: for a purpose, within a leeway of
/// its times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expect<'a> {
    purpose: &'a str,
    leeway: Duration,
}

impl<'a> Expect<'a> {
    /// A token for `purpose`, its times read with [`LEEWAY`].
    #[must_use]
    pub const fn new(purpose: &'a str) -> Self {
        Self {
            purpose,
            leeway: LEEWAY,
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
    /// [`Kind::BadPurpose`] where the purpose expected is no purpose a
    /// token carries; then, of the token, [`Kind::Malformed`],
    /// [`Kind::UnknownVersion`], [`Kind::UnknownKey`],
    /// [`Kind::BadSignature`], [`Kind::WrongPurpose`], [`Kind::NotYetValid`]
    /// and [`Kind::Expired`]; and [`Kind::Crypto`] where `verifier` could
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
        if !name(expect.purpose) {
            return Err(Error::new(Kind::BadPurpose));
        }
        let parts = format::read(presented)?;
        let (algorithm, key, length) = self.reader(parts.key_id).ok_or(Kind::UnknownKey)?;
        // A signature of another length is checked by no key of this kind,
        // and is refused as one that does not hold, without asking.
        let holds = parts.signature.len() == length
            && verifier
                .verify(algorithm, key, &signed(parts.signed), &parts.signature)
                .await
                .map_err(Error::crypto)?;
        if !holds {
            return Err(Error::new(Kind::BadSignature));
        }
        if parts.purpose != expect.purpose {
            return Err(Error::new(Kind::WrongPurpose));
        }
        let now = second(clock.now());
        let leeway = i64::try_from(expect.leeway.min(MOST_LIFE).as_secs()).unwrap_or_default();
        if now.saturating_add(leeway) < parts.issued {
            return Err(Error::new(Kind::NotYetValid));
        }
        // Both are far within an `i64`: eleven digits, and 400 days.
        let until = parts.expires.saturating_add(leeway);
        if now >= until {
            return Err(Error::new(Kind::Expired));
        }
        Ok(Claims {
            key_id: parts.key_id.to_owned(),
            purpose: parts.purpose.to_owned(),
            issued: at(parts.issued),
            expires: at(parts.expires),
            subject: parts.subject,
            spend: Spend {
                hash: Hash::of(presented),
                until: at(until),
            },
        })
    }
}

/// The whole second `now` is in, rounded down, as a token writes its times:
/// half a second before 1970 is in its last second, not its first.
pub(crate) fn second(now: Timestamp) -> i64 {
    let whole = now.as_second();
    if now.subsec_nanosecond() < 0 {
        whole.saturating_sub(1)
    } else {
        whole
    }
}

#[cfg(test)]
mod tests;
