//! What was proven of a delivery.

use jiff::Timestamp;

use crate::refused::Refused;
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub(crate) scheme: String,
    pub(crate) proof: ProofKind,
    pub(crate) id: Option<String>,
    /// When the signed time stops being accepted.
    pub(crate) until: Option<Timestamp>,
}

impl Verified {
    /// The name of the scheme it was checked under: a vendor's of the
    /// catalogue, or one the caller described, or `openid` for a token
    /// checked as an `OpenID` token is, Pub/Sub's or one [`Rules`] hold.
    ///
    /// A reader that takes deliveries from one service alone asks it: a
    /// delivery whose proof was presented names no id, and nothing else
    /// tells one service's credential from another's.
    ///
    /// [`Rules`]: crate::openid::Rules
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
    pub async fn once(self, seen: &impl Seen, until: Timestamp) -> Result<Self, Refused> {
        let id = self.id.as_deref().ok_or(Refused::Unidentified)?;
        let until = self.until.map_or(until, |accepted| accepted.max(until));
        match seen.insert(id, until).await {
            Ok(true) => Ok(self),
            Ok(false) => Err(Refused::Replayed),
            Err(reason) => Err(Refused::Unkept { reason }),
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
