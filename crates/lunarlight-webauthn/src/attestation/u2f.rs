//! `fido-u2f` (Web Authentication, section 8.6): a security key of the
//! FIDO U2F protocol signs what it registers, as U2F has it sign a
//! registration, with a key on P-256 its maker certified.

use lunarlight_crypto::{Algorithm, Curve, KeyKind, Material, Verifier};

use super::{Signed, Statement, Trust, certificates, rooted, signed_by};
use crate::error::{Error, Kind};
use crate::record::Attestation;

/// What U2F's registration starts what it signs with, a byte kept for
/// later versions.
const RESERVED: u8 = 0x00;

/// Checks a `fido-u2f` statement over `signed`, and its chain to `trust`.
pub(super) async fn checked<V: Verifier + ?Sized>(
    verifier: &V,
    statement: &Statement<'_>,
    signed: &Signed<'_>,
    trust: &Trust<'_>,
) -> Result<Attestation, Error> {
    let (Some(x5c), Some(signature)) = (&statement.x5c, statement.sig) else {
        return Err(Kind::AttestationStatement.into());
    };
    // U2F hands over the attestation's certificate alone.
    if !x5c.above.is_empty() {
        return Err(Kind::AttestationStatement.into());
    }
    let (own, chain) = certificates(x5c)?;
    if own.key().kind() != KeyKind::Ec(Curve::P256) {
        return Err(Kind::AttestationCertificate.into());
    }
    // U2F registers only a key of ECDSA on P-256, which it writes as its
    // point. A passkey's key on P-256 is read for ECDSA over SHA-256 alone,
    // so its curve is enough to tell.
    let Material::Ec {
        curve: Curve::P256,
        point,
    } = signed.key.key().material()
    else {
        return Err(Kind::AttestationAlgorithm.into());
    };
    let message = [
        &[RESERVED][..],
        signed.rp_id_hash,
        signed.client_hash,
        signed.id,
        point,
    ]
    .concat();
    signed_by(
        verifier,
        Algorithm::EcdsaP256Sha256,
        own.key(),
        &message,
        signature,
    )
    .await?;
    rooted(verifier, trust, &chain, true).await
}
