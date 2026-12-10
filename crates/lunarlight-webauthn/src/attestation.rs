//! The attestation object, and the formats its statement is checked in.
//!
//! A statement is read whole, as its format writes it: each member of the
//! type its format gives, none its format does not name, and a chain of
//! 1 to [`MOST_CHAIN`] certificates where it has one. Each format then
//! makes its own checks, in one order across the formats, so that every
//! implementation names the same refusal: the certificates are read, the
//! attestation's own certificate is held to what its format requires, the
//! authenticator's model it names is the authenticator data's, the
//! algorithm fits, what the format describes is of this key and this
//! ceremony, the signature holds, and last the chain is checked to the
//! relying party's roots for the format, at the moment of the ceremony.

use jiff::Timestamp;
use lunarlight_cbor::{Document, Item, Limits};
use lunarlight_crypto::der::{self, Tag};
use lunarlight_crypto::x509::{Certificate, ChainError, Check, MOST_CHAIN};
use lunarlight_crypto::{Algorithm, CoseKey, Digest, KeyKind, PublicKey, Verifier};

use crate::error::{Error, Kind};
use crate::party::{Format, Keystore, Unrooted};
use crate::record::Attestation;

mod android;
mod apple;
mod packed;
mod tpm;
mod u2f;

/// The extension a certificate names its authenticator's model in
/// (`id-fido-gen-ce-aaguid`).
const AAGUID: &str = "1.3.6.1.4.1.45724.1.1.4";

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

/// What a statement is checked against: the ceremony's data, and the
/// passkey the authenticator data attests.
pub(crate) struct Signed<'a> {
    /// The authenticator data, as it is written.
    pub(crate) auth_data: &'a [u8],
    /// The SHA-256 of the client data.
    pub(crate) client_hash: &'a [u8],
    /// The SHA-256 of the relying party's id the authenticator data names.
    pub(crate) rp_id_hash: &'a [u8],
    /// The passkey's id.
    pub(crate) id: &'a [u8],
    /// The AAGUID of the authenticator's model.
    pub(crate) aaguid: &'a [u8; 16],
    /// The passkey's key.
    pub(crate) key: &'a CoseKey,
    /// The COSE number the passkey's key names its algorithm by.
    pub(crate) algorithm: i64,
}

impl Signed<'_> {
    /// What every format but `fido-u2f` signs or names: the authenticator
    /// data, then the SHA-256 of the client data.
    fn message(&self) -> Vec<u8> {
        [self.auth_data, self.client_hash].concat()
    }
}

/// What a chain is checked to, and what is taken of an attestation: the
/// roots the relying party gives for the format, whether a chain that
/// reaches none is taken, where an Android key may be kept, and the moment
/// of the ceremony.
pub(crate) struct Trust<'a> {
    pub(crate) roots: &'a [Certificate],
    pub(crate) unrooted: Unrooted,
    pub(crate) keystore: Keystore,
    pub(crate) now: Timestamp,
}

/// A statement's members, each read where it is written and is of its
/// type.
#[derive(Debug, Default)]
struct Statement<'d> {
    alg: Option<i128>,
    sig: Option<&'d [u8]>,
    x5c: Option<X5c<'d>>,
    ver: Option<&'d str>,
    cert_info: Option<&'d [u8]>,
    pub_area: Option<&'d [u8]>,
}

impl<'d> Statement<'d> {
    /// The members of `item`, a map, where each is one of `names` and of
    /// its type: `alg` an integer, `ver` a text, `x5c` 1 to [`MOST_CHAIN`]
    /// certificates' bytes, and the rest bytes.
    fn read(item: &Item<'d>, names: &[&str]) -> Result<Self, Error> {
        let members = item.map().ok_or(Kind::AttestationStatement)?;
        let mut statement = Self::default();
        for (name, value) in members {
            let name = name.text().filter(|name| names.contains(name));
            let read = match name.ok_or(Kind::AttestationStatement)? {
                "alg" => value
                    .integer()
                    .map(|alg| statement.alg = Some(alg.to_i128())),
                "sig" => value.bytes().map(|sig| statement.sig = Some(sig)),
                "x5c" => chain(&value).map(|x5c| statement.x5c = Some(x5c)),
                "ver" => value.text().map(|ver| statement.ver = Some(ver)),
                "certInfo" => value.bytes().map(|info| statement.cert_info = Some(info)),
                _ => value.bytes().map(|area| statement.pub_area = Some(area)),
            };
            read.ok_or(Kind::AttestationStatement)?;
        }
        Ok(statement)
    }
}

/// The certificates' bytes an `x5c` holds: the attestation's own, then
/// those of the authorities above it, [`MOST_CHAIN`] at most in all.
#[derive(Debug)]
struct X5c<'d> {
    own: &'d [u8],
    above: Vec<&'d [u8]>,
}

/// The `x5c` `item` is: a list of 1 to [`MOST_CHAIN`] certificates'
/// bytes.
fn chain<'d>(item: &Item<'d>) -> Option<X5c<'d>> {
    let mut items = item.array()?;
    if items.len() > MOST_CHAIN {
        return None;
    }
    let own = items.next()?.bytes()?;
    let above = items
        .map(|certificate| certificate.bytes())
        .collect::<Option<_>>()?;
    Some(X5c { own, above })
}

/// Checks the statement of `format`, written as `statement`, over
/// `signed`, its chain to what `trust` gives, and says what it vouched
/// for.
pub(crate) async fn checked<V: Verifier + ?Sized>(
    verifier: &V,
    format: Format,
    statement: &[u8],
    signed: &Signed<'_>,
    trust: &Trust<'_>,
) -> Result<Attestation, Error> {
    let document = Document::read(statement, Limits::new())
        .map_err(|_| Error::new(Kind::AttestationStatement))?;
    let root = document.root();
    match format {
        Format::None => {
            Statement::read(&root, &[])?;
            Ok(Attestation::None)
        }
        Format::Packed => {
            let statement = Statement::read(&root, &["alg", "sig", "x5c"])?;
            packed::checked(verifier, &statement, signed, trust).await
        }
        Format::Tpm => {
            let names = ["ver", "alg", "x5c", "sig", "certInfo", "pubArea"];
            let statement = Statement::read(&root, &names)?;
            tpm::checked(verifier, &statement, signed, trust).await
        }
        Format::AndroidKey => {
            let statement = Statement::read(&root, &["alg", "sig", "x5c"])?;
            android::checked(verifier, &statement, signed, trust).await
        }
        Format::FidoU2f => {
            let statement = Statement::read(&root, &["sig", "x5c"])?;
            u2f::checked(verifier, &statement, signed, trust).await
        }
        Format::Apple => {
            let statement = Statement::read(&root, &["x5c"])?;
            apple::checked(verifier, &statement, signed, trust).await
        }
    }
}

/// The certificates of an `x5c`, read: the attestation's own, and the
/// whole chain, that one first.
fn certificates(x5c: &X5c<'_>) -> Result<(Certificate, Vec<Certificate>), Error> {
    let own = Certificate::read(x5c.own).map_err(Error::certificate)?;
    let mut chain = vec![own.clone()];
    for der in &x5c.above {
        chain.push(Certificate::read(der).map_err(Error::certificate)?);
    }
    Ok((own, chain))
}

/// Whether the AAGUID `own` names, where it names one, is `aaguid`: an
/// `OCTET STRING` of 16 bytes inside the extension's own.
fn same_model(own: &Certificate, aaguid: &[u8; 16]) -> Result<(), Error> {
    match own.extension(AAGUID) {
        Some(extension) if der::whole(extension.value(), Tag::OCTET_STRING) != Some(aaguid) => {
            Err(Kind::Aaguid.into())
        }
        _ => Ok(()),
    }
}

/// Whether an AAGUID extension `own` carries is one a reader that does not
/// understand it may pass over, as Web Authentication requires.
fn aaguid_not_critical(own: &Certificate) -> bool {
    own.extension(AAGUID)
        .is_none_or(|extension| !extension.critical())
}

/// The algorithm the COSE number `alg` names, where it signs with a key of
/// `key`'s kind: RSA over SHA-1 only where `sha1` says a TPM's attestation
/// may be signed with it.
fn signing_algorithm(alg: i128, key: &PublicKey, sha1: bool) -> Result<Algorithm, Error> {
    i64::try_from(alg)
        .ok()
        .and_then(Algorithm::from_cose)
        .filter(|algorithm| algorithm.fits(key.kind()))
        .filter(|algorithm| sha1 || *algorithm != Algorithm::RsaPkcs1Sha1)
        .ok_or_else(|| Error::new(Kind::AttestationAlgorithm))
}

/// Checks the attestation's signature `signature` of `message` by `key`
/// under `algorithm`.
async fn signed_by<V: Verifier + ?Sized>(
    verifier: &V,
    algorithm: Algorithm,
    key: &PublicKey,
    message: &[u8],
    signature: &[u8],
) -> Result<(), Error> {
    if holds(verifier, algorithm, key, message, signature).await? {
        Ok(())
    } else {
        Err(Kind::AttestationSignature.into())
    }
}

/// What `chain` vouches for, checked to `trust`'s roots, with the dates of
/// the attestation's own certificate set aside where `dated` is false:
/// [`Attestation::Certified`] where it reaches one of them, and
/// [`Attestation::Uncertified`] where it reaches none and the relying party
/// allows that.
async fn rooted<V: Verifier + ?Sized>(
    verifier: &V,
    trust: &Trust<'_>,
    chain: &[Certificate],
    dated: bool,
) -> Result<Attestation, Error> {
    let check = Check::new(trust.roots, trust.now);
    let check = if dated {
        check
    } else {
        check.ignoring_the_keys_dates()
    };
    match check.verify(&verifier, chain).await {
        Ok(()) => Ok(Attestation::Certified),
        Err(ChainError::NoRoot) if trust.unrooted == Unrooted::Allowed => {
            Ok(Attestation::Uncertified)
        }
        Err(ChainError::NoRoot) => Err(Kind::NoRoot.into()),
        Err(error) => Err(Error::chain(error)),
    }
}

/// The SHA-256 of `bytes`.
fn sha256(bytes: &[u8]) -> [u8; 32] {
    *Digest::of(bytes).as_bytes()
}

/// Whether `signature` is `key`'s of `message`, under `algorithm`.
///
/// Web Authentication writes an ECDSA signature as DER, and the ports take
/// `r` and `s` at the length of the curve, so it is converted here; one
/// that is not DER does not hold.
pub(crate) async fn holds<V: Verifier + ?Sized>(
    verifier: &V,
    algorithm: Algorithm,
    key: &PublicKey,
    message: &[u8],
    signature: &[u8],
) -> Result<bool, Error> {
    let signature = match key.kind() {
        KeyKind::Ec(curve) => match curve.signature_from_der(signature) {
            Some(fixed) => fixed,
            None => return Ok(false),
        },
        _ => signature.to_vec(),
    };
    verifier
        .verify(algorithm, key.into(), message, &signature)
        .await
        .map_err(Error::unverifiable)
}

#[cfg(test)]
mod tests;
