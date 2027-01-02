//! A chain of certificates checked to the caller's roots, as the module
//! says, and the signature of one certificate by the key above it.

use jiff::Timestamp;

use super::constraints::constrained;
use super::{BasicConstraints, Certificate, ChainError, MOST_CHAIN, RevocationList, Signed};
use crate::algorithm::{Algorithm, KeyKind};
use crate::error::CryptoError;
use crate::port::Verifier;
use crate::public::PublicKey;

/// What an authority's key signs: a certificate's or a revocation list's
/// signed part, and the signature over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Sealed {
    /// What the signature's algorithm is named.
    pub(super) with: Signed,
    /// The signed part, as it is written.
    pub(super) bytes: Vec<u8>,
    /// The signature, as it is written.
    pub(super) signature: Vec<u8>,
}

impl Sealed {
    /// Whether `key` signed it, as `verifier` checks it, under an
    /// algorithm among `accepted`: [`ChainError::UnacceptedAlgorithm`]
    /// where it is signed under another, [`ChainError::UnsupportedAlgorithm`]
    /// where the verifier does not check the one it is, and
    /// [`ChainError::Unsigned`] where the signature is not the key's or the
    /// verifier refuses the key.
    async fn by(
        &self,
        key: &PublicKey,
        verifier: &impl Verifier,
        accepted: &[Algorithm],
    ) -> Result<(), ChainError> {
        let algorithm = self
            .with
            .algorithm(key.kind())
            .filter(|algorithm| accepted.contains(algorithm))
            .ok_or(ChainError::UnacceptedAlgorithm)?;
        // X.509 writes an ECDSA signature as DER, and the ports take `r`
        // and `s` at the length of the curve.
        let signature = match key.kind() {
            KeyKind::Ec(curve) => curve.signature_from_der(&self.signature),
            _ => Some(self.signature.clone()),
        };
        let signature = signature.ok_or(ChainError::Unsigned)?;
        match verifier
            .verify(algorithm, key.into(), &self.bytes, &signature)
            .await
        {
            Ok(true) => Ok(()),
            Err(CryptoError::Unsupported { .. }) => Err(ChainError::UnsupportedAlgorithm),
            _ => Err(ChainError::Unsigned),
        }
    }
}

/// Which certificates' dates a chain is held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dated {
    Every,
    ButTheKeys,
}

/// How a chain is checked: to which roots, at what moment, under which
/// algorithms, whether the key's own certificate and the root are held to
/// their dates, and against which revocation lists.
#[derive(Debug, Clone, Copy)]
pub struct Check<'a> {
    roots: &'a [Certificate],
    now: Timestamp,
    accepted: &'a [Algorithm],
    dated: Dated,
    roots_dated: bool,
    ends: bool,
    lists: Option<&'a [RevocationList]>,
}

/// The algorithms a chain is checked under unless the caller says
/// otherwise: every one a certificate is signed under, but RSA over SHA-1,
/// whose collisions are made to order.
pub const ACCEPTED: [Algorithm; 11] = [
    Algorithm::RsaPkcs1Sha256,
    Algorithm::RsaPkcs1Sha384,
    Algorithm::RsaPkcs1Sha512,
    Algorithm::EcdsaP256Sha256,
    Algorithm::EcdsaP256Sha384,
    Algorithm::EcdsaP384Sha256,
    Algorithm::EcdsaP384Sha384,
    Algorithm::Ed25519,
    Algorithm::MlDsa44,
    Algorithm::MlDsa65,
    Algorithm::MlDsa87,
];

impl<'a> Check<'a> {
    /// A check to `roots` at `now`, under [`ACCEPTED`], with every
    /// certificate held to its dates, the root that ends the chain too.
    ///
    /// RFC 5280 leaves a root's dates to whoever trusts it. They are read
    /// here, since a root that was retired by letting it expire would
    /// otherwise keep vouching for as long as a list of roots is not
    /// changed by hand, and expiry is the one retirement that comes by
    /// itself.
    #[must_use]
    pub const fn new(roots: &'a [Certificate], now: Timestamp) -> Self {
        Self {
            roots,
            now,
            accepted: &ACCEPTED,
            dated: Dated::Every,
            roots_dated: true,
            ends: true,
            lists: None,
        }
    }

    /// The same check under the algorithms `accepted` alone: RSA over
    /// SHA-1 among them, for a chain an old authenticator carries.
    #[must_use]
    pub const fn accepting(self, accepted: &'a [Algorithm]) -> Self {
        Self { accepted, ..self }
    }

    /// The same check, with the dates of the key's own certificate set
    /// aside, which the device that made the key wrote.
    #[must_use]
    pub const fn ignoring_the_keys_dates(self) -> Self {
        Self {
            dated: Dated::ButTheKeys,
            ..self
        }
    }

    /// The same check, with the dates of the roots set aside: for a caller
    /// that holds each root to dates of its own, as one that keeps when an
    /// authority was trusted does.
    #[must_use]
    pub const fn ignoring_the_roots_dates(self) -> Self {
        Self {
            roots_dated: false,
            ..self
        }
    }

    /// The same check, with the end of each certificate of the chain set
    /// aside, and the start of none: one that is past its dates vouches
    /// still, and one that is before them does not. The roots are held to
    /// theirs all the same.
    ///
    /// An end is how a key that nobody takes back stops vouching, so this
    /// is for an issuer that says its certificates hold past theirs, and
    /// for the chains it says so of: Google says it of the keys put into
    /// Android phones in the factory, which no one can replace. Such a
    /// chain wants a list of what was taken back beside it.
    #[must_use]
    pub const fn ignoring_expiry(self) -> Self {
        Self {
            ends: false,
            ..self
        }
    }

    /// The same check, with each certificate of the chain held to its
    /// issuer's revocation list among `lists` (RFC 5280, section 6.3): one
    /// the issuer signed, that answers at the moment of checking and marks
    /// critical nothing that is not read here.
    ///
    /// A certificate a list of its issuer's names is
    /// [`ChainError::Revoked`], and one no list answers for is
    /// [`ChainError::RevocationUnknown`], so a list that could not be
    /// fetched is never taken for one that names nothing. The root is asked
    /// about nowhere: it is trusted because the caller chose it.
    #[must_use]
    pub const fn against(self, lists: &'a [RevocationList]) -> Self {
        Self {
            lists: Some(lists),
            ..self
        }
    }

    /// Whether `chain`, the key's own certificate first, vouches for its
    /// key, as `verifier` checks its signatures.
    ///
    /// # Errors
    ///
    /// The [`ChainError`] of the first rule of the module it breaks.
    pub fn verify<'s>(
        &'s self,
        verifier: &'s impl Verifier,
        chain: &'s [Certificate],
    ) -> impl Future<Output = Result<(), ChainError>> + Send + 's {
        self.verified(verifier, chain)
    }

    /// What [`Check::verify`] answers, as a future of a type nobody names,
    /// which `verify` promises is `Send`.
    async fn verified(
        &self,
        verifier: &impl Verifier,
        chain: &[Certificate],
    ) -> Result<(), ChainError> {
        let Some(last) = chain.last() else {
            return Err(ChainError::Empty);
        };
        if chain.len() > MOST_CHAIN {
            return Err(ChainError::TooLong);
        }
        if !chain.iter().all(Certificate::understood) {
            return Err(ChainError::CriticalExtension);
        }
        let mut dated = chain
            .iter()
            .enumerate()
            .filter(|(at, _)| self.dated == Dated::Every || *at > 0);
        if !dated.all(|(_, certificate)| self.within(certificate)) {
            return Err(ChainError::OutOfDate);
        }
        self.linked(verifier, chain).await?;
        let own = chain.len() == 1;
        let mut refused = ChainError::NoRoot;
        for root in self.roots {
            let itself = own && last.subject.der == root.subject.der && last.key == root.key;
            let named = last.issuer.der == root.subject.der && !itself;
            // A root of the issuer's name that did not sign it is no root of it.
            if named {
                let signed = last.sealed.by(&root.key, verifier, self.accepted).await;
                if let Err(unsigned) = signed {
                    // Nobody knows whether it did where its algorithm is not
                    // checked, which is no chain to another root.
                    if unsigned == ChainError::UnsupportedAlgorithm && refused == ChainError::NoRoot
                    {
                        refused = unsigned;
                    }
                    continue;
                }
                // Another issue of the root may hold where this one does not.
                match self.anchored(verifier, chain, root).await {
                    Ok(()) => return Ok(()),
                    Err(because) => refused = because,
                }
            }
        }
        Err(refused)
    }

    /// Whether each certificate of `chain` is issued and signed by the one
    /// after it, an authority whose path reaches that far.
    async fn linked(
        &self,
        verifier: &impl Verifier,
        chain: &[Certificate],
    ) -> Result<(), ChainError> {
        let links = chain.iter().zip(chain.iter().skip(1)).enumerate();
        for (below, (lower, upper)) in links {
            if lower.issuer.der != upper.subject.der {
                return Err(ChainError::Unlinked);
            }
            let constraints = upper.constraints.filter(|held| held.authority);
            let Some(constraints) = constraints.filter(|_| upper.may_sign_certificates()) else {
                return Err(ChainError::NotAnAuthority);
            };
            // `below` is how many authorities stand between this one and the
            // key's own certificate.
            let exceeded = |longest: u32| usize::try_from(longest).is_ok_and(|most| below > most);
            if constraints.longest.is_some_and(exceeded) {
                return Err(ChainError::PathTooLong);
            }
            lower.sealed.by(&upper.key, verifier, self.accepted).await?;
        }
        Ok(())
    }

    /// Whether `root`, which signed the last of `chain`, vouches for it: it
    /// holds at the moment of checking where the roots are held to their
    /// dates, allows a path as long and the names in it, and no list takes a
    /// certificate of the chain back.
    async fn anchored(
        &self,
        verifier: &impl Verifier,
        chain: &[Certificate],
        root: &Certificate,
    ) -> Result<(), ChainError> {
        if self.roots_dated && !root.holds_at(self.now) {
            return Err(ChainError::RootOutOfDate);
        }
        if !within_path(chain, root) {
            return Err(ChainError::PathTooLong);
        }
        constrained(chain, root)?;
        self.unrevoked(verifier, chain, root).await
    }

    /// Whether `certificate` holds at the moment of checking: from its first
    /// second, and to its last where the ends are held to.
    fn within(&self, certificate: &Certificate) -> bool {
        let second = self.now.as_second();
        certificate.not_before <= second && (!self.ends || certificate.holds_at(self.now))
    }

    /// Whether no certificate of `chain`, which `root` anchors, is taken
    /// back, as a list of its issuer's says of each: everything holds where
    /// the check is given no lists.
    async fn unrevoked(
        &self,
        verifier: &impl Verifier,
        chain: &[Certificate],
        root: &Certificate,
    ) -> Result<(), ChainError> {
        let Some(lists) = self.lists else {
            return Ok(());
        };
        let issuers = chain.iter().skip(1).chain(std::iter::once(root));
        for (held, issuer) in chain.iter().zip(issuers) {
            // An issue of the root itself is the root, which no list
            // answers for.
            if held.subject.der == root.subject.der && held.key == root.key {
                continue;
            }
            let mut answered = false;
            for list in lists {
                if !list.answers_for(issuer, self.now) {
                    continue;
                }
                if list
                    .sealed
                    .by(&issuer.key, verifier, self.accepted)
                    .await
                    .is_err()
                {
                    continue;
                }
                if list.names(held) {
                    return Err(ChainError::Revoked);
                }
                answered = true;
            }
            if !answered {
                return Err(ChainError::RevocationUnknown);
            }
        }
        Ok(())
    }
}

/// Whether no more authorities stand between `root` and the key's own
/// certificate, the first of `chain`, than the root allows, where it limits
/// them. One issued under its own name, as an issue of the root itself is,
/// does not count (RFC 5280, section 6.1.4).
fn within_path(chain: &[Certificate], root: &Certificate) -> bool {
    let longest = root.constraints.and_then(BasicConstraints::longest_path);
    let between = chain
        .iter()
        .skip(1)
        .filter(|held| held.issuer.der != held.subject.der)
        .count();
    longest.is_none_or(|longest| usize::try_from(longest).map_or(true, |most| between <= most))
}
