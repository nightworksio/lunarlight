//! A signature of a key of Sigstore's, checked through the port.

use lunarlight_crypto::{Algorithm, Curve, Hash, KeyKind, PublicKey, Verifier};

use crate::error::{Error, Kind};

/// The algorithm a key of `kind` signs under over `hash`, where it is one
/// checked here. An Ed25519 key hashes what it signs itself, whatever
/// `hash` is.
pub(crate) const fn algorithm(kind: KeyKind, hash: Hash) -> Option<Algorithm> {
    Some(match (kind, hash) {
        (KeyKind::Ec(Curve::P256), Hash::Sha256) => Algorithm::EcdsaP256Sha256,
        (KeyKind::Ec(Curve::P256), Hash::Sha384) => Algorithm::EcdsaP256Sha384,
        (KeyKind::Ec(Curve::P384), Hash::Sha256) => Algorithm::EcdsaP384Sha256,
        (KeyKind::Ec(Curve::P384), Hash::Sha384) => Algorithm::EcdsaP384Sha384,
        (KeyKind::Rsa, Hash::Sha256) => Algorithm::RsaPkcs1Sha256,
        (KeyKind::Rsa, Hash::Sha384) => Algorithm::RsaPkcs1Sha384,
        (KeyKind::Rsa, Hash::Sha512) => Algorithm::RsaPkcs1Sha512,
        (KeyKind::Ed25519, _) => Algorithm::Ed25519,
        _ => return None,
    })
}

/// The hash a key of `kind` signs over where nothing else is said: the one
/// Sigstore's algorithm registry gives each, SHA-384 for P-384 and SHA-256
/// for the rest.
pub(crate) const fn hash_for(kind: KeyKind) -> Hash {
    match kind {
        KeyKind::Ec(Curve::P384) => Hash::Sha384,
        _ => Hash::Sha256,
    }
}

/// Whether `signature` is `key`'s of `message`, over `hash`.
///
/// Every signature of Sigstore's writes an ECDSA one as DER, and the port
/// takes `r` and `s` at the length of the curve; one that is not DER does
/// not hold.
pub(crate) async fn holds<V: Verifier + ?Sized>(
    verifier: &V,
    key: &PublicKey,
    hash: Hash,
    message: &[u8],
    signature: &[u8],
) -> Result<bool, Error> {
    let algorithm = algorithm(key.kind(), hash).ok_or(Error::new(Kind::Unverifiable))?;
    let fixed = if let KeyKind::Ec(curve) = key.kind() {
        curve.signature_from_der(signature)
    } else {
        Some(signature.to_vec())
    };
    let Some(fixed) = fixed else {
        return Ok(false);
    };
    verifier
        .verify(algorithm, key.into(), message, &fixed)
        .await
        .map_err(Error::unverifiable)
}

#[cfg(test)]
mod tests;
