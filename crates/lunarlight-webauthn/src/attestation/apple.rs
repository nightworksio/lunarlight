//! `apple` (Web Authentication, section 8.8): Apple's anonymization
//! authority certifies the passkey's key, and the certificate names the
//! ceremony by a nonce, the SHA-256 of the authenticator data and of the
//! client data's hash. Nothing is signed beside the certificate: the nonce
//! is what binds it to this ceremony.

use lunarlight_crypto::Verifier;
use lunarlight_crypto::der::{self, Reader, Tag};

use super::{Signed, Statement, Trust, certificates, rooted, sha256};
use crate::error::{Error, Kind};
use crate::record::Attestation;

/// The extension the nonce is written in, in this format and in App
/// Attest's.
pub(crate) const NONCE: &str = "1.2.840.113635.100.8.2";

/// Checks an `apple` statement over `signed`, and its chain to `trust`.
pub(super) async fn checked<V: Verifier + ?Sized>(
    verifier: &V,
    statement: &Statement<'_>,
    signed: &Signed<'_>,
    trust: &Trust<'_>,
) -> Result<Attestation, Error> {
    let Some(x5c) = &statement.x5c else {
        return Err(Kind::AttestationStatement.into());
    };
    let (own, chain) = certificates(x5c)?;
    if own.key() != signed.key.key() {
        return Err(Kind::AttestedKey.into());
    }
    let named = own
        .extension(NONCE)
        .and_then(|extension| nonce(extension.value()));
    if named != Some(&sha256(&signed.message())[..]) {
        return Err(Kind::Nonce.into());
    }
    rooted(verifier, trust, &chain, true).await
}

/// The nonce the extension's `value` names: a `SEQUENCE` holding an
/// `OCTET STRING` written inside the tag `[1]`, and nothing else.
pub(crate) fn nonce(value: &[u8]) -> Option<&[u8]> {
    let mut fields = Reader::new(der::whole(value, Tag::SEQUENCE)?);
    let nonce = der::whole(fields.element(Tag::explicit(1))?, Tag::OCTET_STRING)?;
    fields.end()?;
    Some(nonce)
}

#[cfg(test)]
mod tests;
