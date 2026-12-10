//! The attestation object, and the formats its statement is checked in.

use lunarlight_cbor::{Document, Integer, Limits};
use lunarlight_crypto::{CoseKey, KeyKind, Verifier};

use crate::error::{Error, Kind};
use crate::party::Format;
use crate::record::Attestation;

/// The attestation object, read: its format's name, its statement as the
/// CBOR it is written in, and the authenticator data.
///
/// Each is copied out, as an item of a CBOR document lives no longer than
/// the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttestationObject {
    pub(crate) format: String,
    pub(crate) statement: Vec<u8>,
    pub(crate) auth_data: Vec<u8>,
}

impl AttestationObject {
    /// The attestation object `bytes` hold: a CBOR map of `fmt`, a text,
    /// `attStmt`, a map, and `authData`, bytes, each once and nothing else,
    /// read within `lunarlight-cbor`'s own limits, and nothing after it.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, Error> {
        let document = Document::read(bytes, Limits::new())
            .map_err(|_| Error::new(Kind::AttestationObject))?;
        let members = document.root().map().ok_or(Kind::AttestationObject)?;
        let (mut format, mut statement, mut auth_data) = (None, None, None);
        for (name, value) in members {
            match name.text() {
                Some("fmt") => format = value.text(),
                Some("attStmt") => statement = value.map().map(|_| value.raw()),
                Some("authData") => auth_data = value.bytes(),
                _ => return Err(Kind::AttestationObject.into()),
            }
        }
        match (format, statement, auth_data) {
            (Some(format), Some(statement), Some(auth_data)) => Ok(Self {
                format: format.to_owned(),
                statement: statement.to_vec(),
                auth_data: auth_data.to_vec(),
            }),
            _ => Err(Kind::AttestationObject.into()),
        }
    }
}

/// What a statement's signature is over, and with which key.
pub(crate) struct Signed<'a> {
    /// The authenticator data and the SHA-256 of the client data, one
    /// after the other.
    pub(crate) message: &'a [u8],
    /// The passkey's key.
    pub(crate) key: &'a CoseKey,
    /// The COSE number the passkey's key names its algorithm by.
    pub(crate) algorithm: i64,
}

/// Checks the statement of `format`, written as `statement`, over `signed`,
/// and says what it vouched for.
pub(crate) async fn checked<V: Verifier + ?Sized>(
    verifier: &V,
    format: Format,
    statement: &[u8],
    signed: &Signed<'_>,
) -> Result<Attestation, Error> {
    let document = Document::read(statement, Limits::new())
        .map_err(|_| Error::new(Kind::AttestationStatement))?;
    let members = document.root().map().ok_or(Kind::AttestationStatement)?;
    match format {
        Format::None => {
            if members.count() == 0 {
                Ok(Attestation::None)
            } else {
                Err(Kind::AttestationStatement.into())
            }
        }
        Format::Packed => {
            let (mut algorithm, mut signature, mut chain) = (None, None, false);
            for (name, value) in members {
                match name.text() {
                    Some("alg") => algorithm = value.integer().map(Integer::to_i128),
                    Some("sig") => signature = value.bytes(),
                    Some("x5c") => chain = true,
                    _ => return Err(Kind::AttestationStatement.into()),
                }
            }
            let (Some(algorithm), Some(signature)) = (algorithm, signature) else {
                return Err(Kind::AttestationStatement.into());
            };
            // A statement with a certificate is checked by its chain, to
            // roots the relying party gives, and none is given here.
            if chain {
                return Err(Kind::NoRoot.into());
            }
            // Self-attestation: the passkey signed the statement itself,
            // under its own algorithm.
            if algorithm != i128::from(signed.algorithm) {
                return Err(Kind::AttestationAlgorithm.into());
            }
            if holds(verifier, signed.key, signed.message, signature).await? {
                Ok(Attestation::SelfSigned)
            } else {
                Err(Kind::AttestationSignature.into())
            }
        }
    }
}

/// Whether `signature` is `key`'s of `message`, under the algorithm the
/// key is for.
///
/// Web Authentication writes an ECDSA signature as DER, and the ports take
/// `r` and `s` at the length of the curve, so it is converted here; one
/// that is not DER does not hold.
pub(crate) async fn holds<V: Verifier + ?Sized>(
    verifier: &V,
    key: &CoseKey,
    message: &[u8],
    signature: &[u8],
) -> Result<bool, Error> {
    let signature = match key.key().kind() {
        KeyKind::Ec(curve) => match curve.signature_from_der(signature) {
            Some(fixed) => fixed,
            None => return Ok(false),
        },
        _ => signature.to_vec(),
    };
    verifier
        .verify(key.algorithm(), key.key().into(), message, &signature)
        .await
        .map_err(Error::unverifiable)
}

#[cfg(test)]
mod tests;
