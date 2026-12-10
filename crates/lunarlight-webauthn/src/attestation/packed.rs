//! `packed` (Web Authentication, section 8.2): signed by the passkey
//! itself, or by a key the attestation's own certificate is for.

use lunarlight_crypto::Verifier;
use lunarlight_crypto::x509::Certificate;

use super::{
    Signed, Statement, Trust, aaguid_not_critical, certificates, holds, rooted, same_model,
    signed_by, signing_algorithm,
};
use crate::error::{Error, Kind};
use crate::record::Attestation;

/// The unit a packed attestation's certificate must name (section 8.2.1).
const UNIT: &str = "Authenticator Attestation";

/// The attributes of a name, by their object identifiers.
const COUNTRY: &str = "2.5.4.6";
const ORGANISATION: &str = "2.5.4.10";
const UNIT_NAME: &str = "2.5.4.11";
const COMMON_NAME: &str = "2.5.4.3";

/// Checks a `packed` statement over `signed`, and its chain to `trust`.
pub(super) async fn checked<V: Verifier + ?Sized>(
    verifier: &V,
    statement: &Statement<'_>,
    signed: &Signed<'_>,
    trust: &Trust<'_>,
) -> Result<Attestation, Error> {
    let (Some(alg), Some(signature)) = (statement.alg, statement.sig) else {
        return Err(Kind::AttestationStatement.into());
    };
    let message = signed.message();
    let Some(x5c) = &statement.x5c else {
        // Self-attestation: the passkey signed the statement itself, under
        // its own algorithm.
        if alg != i128::from(signed.algorithm) {
            return Err(Kind::AttestationAlgorithm.into());
        }
        let (algorithm, key) = (signed.key.algorithm(), signed.key.key());
        if holds(verifier, algorithm, key, &message, signature).await? {
            return Ok(Attestation::SelfSigned);
        }
        return Err(Kind::AttestationSignature.into());
    };
    let (own, chain) = certificates(x5c)?;
    if !fits(&own) {
        return Err(Kind::AttestationCertificate.into());
    }
    same_model(&own, signed.aaguid)?;
    let algorithm = signing_algorithm(alg, own.key(), false)?;
    signed_by(verifier, algorithm, own.key(), &message, signature).await?;
    rooted(verifier, trust, &chain, true).await
}

/// Whether `own` is a certificate section 8.2.1 lets a packed attestation
/// be made with: for a subject that names its country, its vendor, the
/// unit `Authenticator Attestation` and itself, no authority by its basic
/// constraints, which only a certificate of version 3 has, and naming its
/// model, where it does, in an extension that is not critical.
fn fits(own: &Certificate) -> bool {
    let subject = own.subject();
    subject.text(COUNTRY).is_some()
        && subject.text(ORGANISATION).is_some()
        && subject.text(UNIT_NAME) == Some(UNIT)
        && subject.text(COMMON_NAME).is_some()
        && own
            .basic_constraints()
            .is_some_and(|constraints| !constraints.authority())
        && aaguid_not_critical(own)
}
