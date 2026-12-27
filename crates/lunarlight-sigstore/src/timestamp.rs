//! A timestamp of an authority's over a signature (RFC 3161): what says
//! when something was signed where a log's entry does not, as none of a
//! Rekor v2 log's does.
//!
//! A bundle carries the authority's whole answer, a `TimeStampResp`, whose
//! token is a CMS `SignedData` (RFC 5652) over a `TSTInfo`: the digest of
//! what was stamped, and the moment. The token is held to one signer, of
//! the attributes RFC 5652 has it sign (section 5.4), whose certificate is
//! for timestamps alone (RFC 3161, section 2.3) and one an authority of the
//! trusted root vouches for at that moment.
//!
//! The signer is looked for among the certificates the trusted root and the
//! token hold, by the name or the key identifier the token gives. Nothing
//! is taken on that name's word: what it leads to must be vouched for, and
//! must have signed. Where the trusted root lists the certificate an
//! authority stamps with, it is that one and no other of the same issuer's.
//!
//! RFC 3161 has the signer sign the digest of its certificate too (section
//! 2.4.2), in the attribute of RFC 2634 or in that of RFC 5035. Where a
//! token holds either, or both, the certificate must be the one each names.
//! A token that holds neither is not refused for it: what stands in its
//! place is that the certificate's key made the signature, that it is for
//! timestamps alone, and that an authority of the root issued it. Two
//! certificates an authority issued for one key are then not told apart,
//! where the root lists neither.

use jiff::Timestamp;
use lunarlight_crypto::der::{self, Reader, Tag};
use lunarlight_crypto::x509::{Certificate, Extension};
use lunarlight_crypto::{Hash, Verifier};

use crate::error::{Error, Kind};
use crate::root::{Authority, TIME_STAMPING, TrustedRoot, for_purpose};
use crate::signed::holds;

/// The most certificates of a token read: a signer's chain is some three.
pub const MOST_TOKEN_CERTIFICATES: usize = 16;

/// `id-signedData`, `1.2.840.113549.1.7.2`.
const SIGNED_DATA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];

/// `id-ct-TSTInfo`, `1.2.840.113549.1.9.16.1.4`.
const TST_INFO: [u8; 11] = [
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x01, 0x04,
];

/// `id-contentType`, `1.2.840.113549.1.9.3`.
const CONTENT_TYPE: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x03];

/// `id-messageDigest`, `1.2.840.113549.1.9.4`.
const MESSAGE_DIGEST: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04];

/// `id-aa-signingCertificate`, `1.2.840.113549.1.9.16.2.12`, which names a
/// certificate by its SHA-1 (RFC 2634, section 5.4).
const SIGNING_CERTIFICATE: [u8; 11] = [
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x02, 0x0c,
];

/// `id-aa-signingCertificateV2`, `1.2.840.113549.1.9.16.2.47`, which says
/// the hash it names one by (RFC 5035, section 3).
const SIGNING_CERTIFICATE_V2: [u8; 11] = [
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x02, 0x2f,
];

/// The arc of the SHA-2 hashes, `2.16.840.1.101.3.4.2`, which the hash's
/// own number follows.
const SHA2: [u8; 8] = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02];

/// The extension of a certificate that names its key.
const KEY_IDENTIFIER: &str = "2.5.29.14";

/// The extension of a certificate that says what it is for.
const PURPOSES: &str = "2.5.29.37";

/// Whom a token names as its signer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signer<'a> {
    /// The certificate of this issuer, in DER, and this serial number.
    Issued { issuer: &'a [u8], serial: &'a [u8] },
    /// The certificate whose key this identifies.
    Key(&'a [u8]),
}

impl Signer<'_> {
    /// Whether `certificate` is the one named.
    fn is(&self, certificate: &Certificate) -> bool {
        match self {
            Self::Issued { issuer, serial } => {
                certificate.issuer().der() == *issuer
                    && !certificate.negative_serial()
                    && certificate.serial() == *serial
            }
            Self::Key(key) => certificate
                .extension(KEY_IDENTIFIER)
                .and_then(|held| der::whole(held.value(), Tag::OCTET_STRING))
                .is_some_and(|held| held == *key),
        }
    }
}

/// A token, read.
#[derive(Debug)]
struct Token<'a> {
    certificates: Vec<Certificate>,
    signer: Signer<'a>,
    /// What it signed of its certificate: its digest, by each attribute that
    /// has one.
    named: Vec<(Hash, &'a [u8])>,
    /// The hash the signer digests and signs over.
    hash: Hash,
    /// The attributes it signed, as they are signed.
    attributes: Vec<u8>,
    signature: &'a [u8],
    stamped: Stamped<'a>,
}

/// What a token says: that these bytes were this digest's at this moment.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamped<'a> {
    hash: Hash,
    digest: &'a [u8],
    at: Timestamp,
}

impl<'a> Token<'a> {
    /// The token the `TimeStampResp` `response` grants.
    fn read(response: &'a [u8]) -> Option<Self> {
        let mut response = Reader::new(der::whole(response, Tag::SEQUENCE)?);
        // 0 is granted, and 1 granted with modifications.
        let mut status = Reader::new(response.element(Tag::SEQUENCE)?);
        if !matches!(status.element(Tag::INTEGER)?, [0 | 1]) {
            return None;
        }
        let mut token = Reader::new(response.element(Tag::SEQUENCE)?);
        response.end()?;
        if token.element(Tag::OID)? != SIGNED_DATA {
            return None;
        }
        let held = der::whole(token.element(Tag::explicit(0))?, Tag::SEQUENCE)?;
        token.end()?;
        Self::signed(held)
    }

    /// The token the content `held` of a `SignedData` is.
    fn signed(held: &'a [u8]) -> Option<Self> {
        let mut data = Reader::new(held);
        data.unsigned()?;
        data.element(Tag::SET)?;
        let mut content = Reader::new(data.element(Tag::SEQUENCE)?);
        if content.element(Tag::OID)? != TST_INFO {
            return None;
        }
        let info = der::whole(content.element(Tag::explicit(0))?, Tag::OCTET_STRING)?;
        content.end()?;
        let certificates = data
            .optional(Tag::explicit(0))
            .map_or_else(|| Some(Vec::new()), certificates)?;
        data.optional(Tag::explicit(1));
        // Exactly one signer (RFC 3161, section 2.4.2).
        let mut signers = Reader::new(data.element(Tag::SET)?);
        data.end()?;
        let mut signer = Reader::new(signers.element(Tag::SEQUENCE)?);
        signers.end()?;

        signer.unsigned()?;
        let named = if signer.peek() == Some(Tag::SEQUENCE) {
            let mut named = Reader::new(signer.element(Tag::SEQUENCE)?);
            let issuer = named.any()?.encoded();
            let serial = named.unsigned()?;
            named.end()?;
            Signer::Issued { issuer, serial }
        } else {
            Signer::Key(signer.element(Tag::implicit(0))?)
        };
        let hash = hash(signer.element(Tag::SEQUENCE)?)?;
        let attributes = signer.element(Tag::explicit(0))?;
        if attribute(attributes, &CONTENT_TYPE)? != der::write(Tag::OID, &[&TST_INFO])
            || attribute(attributes, &MESSAGE_DIGEST)?
                != der::write(Tag::OCTET_STRING, &[&hash.digest(info)])
        {
            return None;
        }
        signer.element(Tag::SEQUENCE)?;
        let signature = signer.element(Tag::OCTET_STRING)?;
        signer.optional(Tag::explicit(1));
        signer.end()?;
        Some(Self {
            certificates,
            signer: named,
            named: signing_certificates(attributes)?,
            hash,
            // They are signed as the `SET` they are, not under the tag they
            // are written with (RFC 5652, section 5.4).
            attributes: der::write(Tag::SET, &[attributes]),
            signature,
            stamped: Stamped::read(info)?,
        })
    }
}

impl Token<'_> {
    /// Whether `certificate` is the one the token's signer signed that it
    /// is, where it signed that.
    fn names(&self, certificate: &Certificate) -> bool {
        self.named
            .iter()
            .all(|(hash, digest)| hash.digest(certificate.der()) == *digest)
    }
}

impl<'a> Stamped<'a> {
    /// What the DER `info` of a `TSTInfo` says.
    fn read(info: &'a [u8]) -> Option<Self> {
        let mut info = Reader::new(der::whole(info, Tag::SEQUENCE)?);
        if info.unsigned()? != [1] {
            return None;
        }
        info.element(Tag::OID)?;
        let mut imprint = Reader::new(info.element(Tag::SEQUENCE)?);
        let hash = hash(imprint.element(Tag::SEQUENCE)?)?;
        let digest = imprint.element(Tag::OCTET_STRING)?;
        imprint.end()?;
        info.element(Tag::INTEGER)?;
        let at = moment(info.element(Tag::GENERALIZED_TIME)?)?;
        // The accuracy, whether stamps are ordered, the nonce, and the
        // authority's name, none of which says more of when.
        info.optional(Tag::SEQUENCE);
        info.optional(Tag::BOOLEAN);
        info.optional(Tag::INTEGER);
        info.optional(Tag::explicit(0));
        if let Some(extensions) = info.optional(Tag::explicit(1)) {
            uncritical(extensions)?;
        }
        info.end()?;
        Some(Self { hash, digest, at })
    }
}

/// That none of `extensions` is critical, since none is understood here.
fn uncritical(extensions: &[u8]) -> Option<()> {
    let mut extensions = Reader::new(extensions);
    while !extensions.is_empty() {
        let mut extension = Reader::new(extensions.element(Tag::SEQUENCE)?);
        extension.element(Tag::OID)?;
        // Its criticality is written only where it is critical.
        extension.element(Tag::OCTET_STRING)?;
        extension.end()?;
    }
    Some(())
}

/// The certificates a token's `held` holds, those of a form or a kind not
/// read here passed over, where there are no more than
/// [`MOST_TOKEN_CERTIFICATES`].
fn certificates(held: &[u8]) -> Option<Vec<Certificate>> {
    let mut held = Reader::new(held);
    let mut all = Vec::new();
    for _ in 0..MOST_TOKEN_CERTIFICATES {
        if held.is_empty() {
            break;
        }
        all.extend(Certificate::read(held.any()?.encoded()).ok());
    }
    held.end()?;
    Some(all)
}

/// The hash the content `named` of an `AlgorithmIdentifier` names, one of
/// SHA-2's.
fn hash(named: &[u8]) -> Option<Hash> {
    match Reader::new(named).element(Tag::OID)?.strip_prefix(&SHA2)? {
        [1] => Some(Hash::Sha256),
        [2] => Some(Hash::Sha384),
        [3] => Some(Hash::Sha512),
        _ => None,
    }
}

/// The digest of the signer's certificate, and its hash, that each attribute
/// for it among `attributes` holds. One that cannot be read, or is there
/// twice, reads none of them, since what it says cannot be held to.
fn signing_certificates(attributes: &[u8]) -> Option<Vec<(Hash, &[u8])>> {
    let mut named = Vec::new();
    for (kind, says_its_hash) in [(SIGNING_CERTIFICATE, false), (SIGNING_CERTIFICATE_V2, true)] {
        let mut found = values(attributes, &kind)?.into_iter();
        let Some(value) = found.next() else {
            continue;
        };
        if found.next().is_some() {
            return None;
        }
        named.push(signing_certificate(value, says_its_hash)?);
    }
    Some(named)
}

/// The first certificate the `SigningCertificate` `value` names, which is
/// the signer's: those after it are of its chain, which is found without
/// them.
fn signing_certificate(value: &[u8], says_its_hash: bool) -> Option<(Hash, &[u8])> {
    let mut value = Reader::new(der::whole(value, Tag::SEQUENCE)?);
    let mut certificates = Reader::new(value.element(Tag::SEQUENCE)?);
    let mut first = Reader::new(certificates.element(Tag::SEQUENCE)?);
    let over = if !says_its_hash {
        Hash::Sha1
    } else if first.peek() == Some(Tag::SEQUENCE) {
        hash(first.element(Tag::SEQUENCE)?)?
    } else {
        Hash::Sha256
    };
    Some((over, first.element(Tag::OCTET_STRING)?))
}

/// The one value of the one attribute of the type `kind` among
/// `attributes`, in DER (RFC 5652, section 11).
fn attribute<'a>(attributes: &'a [u8], kind: &[u8]) -> Option<&'a [u8]> {
    let mut found = values(attributes, kind)?.into_iter();
    let first = found.next();
    first.filter(|_| found.next().is_none())
}

/// The value of each attribute of the type `kind` among `attributes`, each
/// of which has one.
fn values<'a>(attributes: &'a [u8], kind: &[u8]) -> Option<Vec<&'a [u8]>> {
    let mut attributes = Reader::new(attributes);
    let mut found = Vec::new();
    while !attributes.is_empty() {
        let mut attribute = Reader::new(attributes.element(Tag::SEQUENCE)?);
        if attribute.element(Tag::OID)? != kind {
            continue;
        }
        let mut values = Reader::new(attribute.element(Tag::SET)?);
        found.push(values.any()?.encoded());
        values.end()?;
    }
    Some(found)
}

/// The moment a `GeneralizedTime` writes, in UTC, with or without a
/// fraction of a second (RFC 3161, section 2.4.2).
fn moment(written: &[u8]) -> Option<Timestamp> {
    let written = std::str::from_utf8(written).ok()?.strip_suffix('Z')?;
    let (whole, fraction) = written.split_at_checked(14)?;
    if !whole.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let part = |from: usize, to: usize| whole.get(from..to);
    let (year, month, day) = (part(0, 4)?, part(4, 6)?, part(6, 8)?);
    let (hour, minute, second) = (part(8, 10)?, part(10, 12)?, part(12, 14)?);
    format!("{year}-{month}-{day}T{hour}:{minute}:{second}{fraction}Z")
        .parse()
        .ok()
}

/// When an authority of `root`, trusted then, stamped `signature`, as the
/// `TimeStampResp` `response` says.
pub(crate) async fn stamped<V: Verifier + ?Sized>(
    verifier: &V,
    root: &TrustedRoot,
    response: &[u8],
    signature: &[u8],
) -> Result<Timestamp, Error> {
    let refused = || Error::new(Kind::Timestamp);
    let token = Token::read(response).ok_or_else(refused)?;
    let stamped = &token.stamped;
    if stamped.hash.digest(signature) != stamped.digest {
        return Err(refused());
    }
    for authority in &root.timestampers {
        if signed(verifier, &token, authority).await? {
            return Ok(stamped.at);
        }
    }
    Err(refused())
}

/// Whether a certificate `authority` vouches for signed `token`.
async fn signed<V: Verifier + ?Sized>(
    verifier: &V,
    token: &Token<'_>,
    authority: &Authority,
) -> Result<bool, Error> {
    let at = [token.stamped.at];
    let known = authority.certificates.iter().chain(&token.certificates);
    for certificate in known.filter(|known| token.signer.is(known)) {
        let stamps = for_purpose(certificate, TIME_STAMPING)
            && certificate
                .extension(PURPOSES)
                .is_some_and(Extension::critical);
        if !stamps || !authority.stamps_with(certificate) || !token.names(certificate) {
            continue;
        }
        if authority.vouches(verifier, certificate, &at).await.is_err() {
            continue;
        }
        let key = certificate.key();
        if holds(
            verifier,
            key,
            token.hash,
            &token.attributes,
            token.signature,
        )
        .await?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests;
