//! `fido-u2f` (Web Authentication, section 8.6): a security key of the
//! FIDO U2F protocol signs what it registers, as U2F has it sign a
//! registration, with a key on P-256 its maker certified.

use lunarlight_crypto::{Algorithm, Curve, Hash, Material, Verifier};

use super::{Signed, Statement, Trust, certificates, rooted, signed_by};
use crate::error::{Error, Kind};
use crate::models::Named;
use crate::record::Attestation;

/// What U2F's registration starts what it signs with, a byte kept for
/// later versions.
const RESERVED: u8 = 0x00;

/// What the authenticator data of a security key of this protocol names as
/// its model, which it has no AAGUID for.
const NO_AAGUID: [u8; 16] = [0; 16];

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
    let Material::Ec {
        curve: Curve::P256,
        point: attesting,
    } = own.key().material()
    else {
        return Err(Kind::AttestationCertificate.into());
    };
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
    // The protocol has no AAGUID, so a model is found by the attesting key,
    // and its signature covers none: one the authenticator data names all the
    // same is the word of whoever handed it over, of a model nobody vouches
    // for, which would be kept beside an attestation that is.
    let identifier = Hash::Sha1.digest(attesting);
    let trust = Trust {
        models: trust
            .models
            .map(|(models, _)| (models, Named::Key(&identifier))),
        ..*trust
    };
    let attested = rooted(verifier, &trust, &chain, true).await?;
    if trust.models.is_some() && *signed.aaguid != NO_AAGUID {
        return Err(Kind::Model.into());
    }
    Ok(attested)
}
