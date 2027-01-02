//! What was proven of a delivery.

use jiff::Timestamp;

use crate::refused::VerifyError;
use crate::seen::{Seen, SeenError};

/// What a vendor proved with a delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProofKind {
    /// The vendor signed the body: it wrote what the delivery says.
    Signed,
    /// A credential came with the delivery, and nothing signs its body.
    /// Anyone who has seen the credential can say anything with it, so what
    /// the body says is asked of the vendor before it is acted on.
    Presented,
}

impl ProofKind {
    /// Its name in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Signed => "signed",
            Self::Presented => "presented",
        }
    }
}

/// A delivery that is its vendor's.
///
/// It names the body it was checked with, by its SHA-256, and the key that
/// held, by its id: a reader holds it to the bytes it reads with
/// [`vouches_for`](Self::vouches_for), so that a `Verified` kept or handed
/// on vouches for no other body, and to its own key with
/// [`key`](Self::key), so that one of another app's key under the same
/// scheme vouches for nothing of this one's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub(crate) scheme: String,
    pub(crate) proof: ProofKind,
    pub(crate) id: Option<String>,
    /// When the signed time stops being accepted.
    pub(crate) until: Option<Timestamp>,
    /// The SHA-256 of the body it was checked with, in lower-case hex.
    /// Nothing for a token, which comes with no body it covers.
    pub(crate) digest: Option<String>,
    /// The id of the key that held, where the caller gave it one.
    pub(crate) key: Option<String>,
}

impl Verified {
    /// The name of the scheme it was checked under: a vendor's of the
    /// catalogue, or one the caller described, or `openid` for a token
    /// checked as an `OpenID` token is, Pub/Sub's or one the rules of
    /// `lunarlight-openid` hold.
    ///
    /// A reader that takes deliveries from one service alone asks it: a
    /// delivery whose proof was presented names no id, and nothing else
    /// tells one service's credential from another's.
    #[must_use]
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// What the vendor proved.
    #[must_use]
    pub const fn proof(&self) -> ProofKind {
        self.proof
    }

    /// Which delivery it is, with its vendor's name in front: the id the
    /// vendor signed, or else a digest of everything it signed. Nothing where
    /// nothing was signed.
    ///
    /// An id in a header that is not signed is never used, because a replay
    /// would simply carry another.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// When the time the vendor signed stops being accepted: the signed time
    /// and the scheme's tolerance after it. Nothing where no time is signed.
    ///
    /// A store that keeps deliveries elsewhere than through [`Seen`] keeps
    /// this one at least that long, as [`once`](Self::once) does: before
    /// then, a replay is refused only by being remembered.
    #[must_use]
    pub const fn until(&self) -> Option<Timestamp> {
        self.until
    }

    /// The SHA-256 of the body it was checked with, in lower-case hex,
    /// whether the vendor signed the body or presented a credential beside
    /// it. Nothing for a token checked as an `OpenID` token is, which comes
    /// with no body it covers.
    #[must_use]
    pub fn digest(&self) -> Option<&str> {
        self.digest.as_deref()
    }

    /// Whether `body` is the body it was checked with: a reader asks it of
    /// the bytes it reads, so that what it reads is what was checked.
    /// Nothing is vouched for where no body was checked.
    #[must_use]
    pub fn vouches_for(&self, body: &[u8]) -> bool {
        self.digest
            .as_deref()
            .is_some_and(|digest| digest == lunarlight_crypto::Digest::of(body).hex())
    }

    /// The id of the [`Key`](crate::Key) that held, as the caller gave it
    /// with [`Key::with_id`](crate::Key::with_id). Nothing where that key
    /// has none, and for a token, which is checked with a key set.
    ///
    /// An application that takes one vendor's deliveries for several of
    /// its accounts, two Slack apps say, gives each its key's id and asks
    /// it here: the scheme is the same for both, and nothing else tells
    /// one's delivery from the other's.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    /// The delivery, unless `seen` was told of it before.
    ///
    /// It is remembered until `until`, and never for less long than its
    /// signed time is accepted. For a vendor that signs no time, a captured
    /// delivery is refused for exactly as long as it is remembered.
    ///
    /// A delivery is remembered before it is handled. Where handling fails,
    /// [`release`](Self::release) forgets it, so the vendor's next attempt
    /// is accepted; until then, that attempt is refused where its signed id,
    /// or all it signs, is the same.
    ///
    /// # Errors
    ///
    /// Where the delivery was accepted before, where nothing says which
    /// delivery it is, and where the store does not answer: a delivery that
    /// may be a replay is not accepted.
    pub async fn once(self, seen: &impl Seen, until: Timestamp) -> Result<Self, VerifyError> {
        let id = self.id.as_deref().ok_or(VerifyError::Unidentified)?;
        let until = self.until.map_or(until, |accepted| accepted.max(until));
        match seen.insert(id, until).await {
            Ok(true) => Ok(self),
            Ok(false) => Err(VerifyError::Replayed),
            Err(reason) => Err(VerifyError::Unkept { reason }),
        }
    }

    /// Forgets the delivery in `seen`, which [`once`](Self::once)
    /// remembered, so that the vendor's next attempt is accepted: for a
    /// delivery whose handling failed before anything it did was kept. One
    /// released after that is handled twice.
    ///
    /// A delivery that names no id was never remembered, and nothing is
    /// asked of the store.
    ///
    /// # Errors
    ///
    /// Where the store does not answer. The delivery may still be
    /// remembered, and the vendor's next attempt refused as a replay.
    pub async fn release(&self, seen: &impl Seen) -> Result<(), SeenError> {
        match self.id.as_deref() {
            Some(id) => seen.release(id).await,
            None => Ok(()),
        }
    }
}

/// A token `lunarlight-openid` checked, as a delivery that was presented:
/// its id is the token's, and it is accepted until the token expires, so
/// that [`Verified::once`] takes a token once as it takes a delivery. It
/// covers no body and is checked with a key set, so it names neither a
/// digest nor a key.
#[cfg(feature = "id-token")]
impl From<&lunarlight_openid::IdToken> for Verified {
    fn from(token: &lunarlight_openid::IdToken) -> Self {
        Self {
            scheme: crate::openid::SCHEME.to_owned(),
            proof: ProofKind::Presented,
            id: Some(token.id().to_owned()),
            until: Some(token.until()),
            digest: None,
            key: None,
        }
    }
}

#[cfg(test)]
#[cfg(feature = "id-token")]
mod tests;
