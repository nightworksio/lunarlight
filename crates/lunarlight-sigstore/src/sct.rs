//! Certificate transparency (RFC 6962): a certificate's own proof that a
//! log was handed it, so that one an authority was made to issue cannot
//! stay unseen.
//!
//! Fulcio hands the log a certificate before it is signed, and writes the
//! log's signed timestamp into the one it issues. What the log signed is
//! rebuilt here (section 3.2): the certificate's signed part with that one
//! extension taken out, and the SHA-256 of the key that issued it.

use jiff::Timestamp;
use lunarlight_bytes::Reader as Bytes;
use lunarlight_crypto::der::{self, Reader, Tag};
use lunarlight_crypto::x509::Certificate;
use lunarlight_crypto::{Digest, Hash, Verifier};

use crate::error::{Error, Kind};
use crate::root::TrustedRoot;
use crate::signed::holds;

/// The extension the signed timestamps are written in.
const LIST: &str = "1.3.6.1.4.1.11129.2.4.2";

/// The same, as the content of its object identifier.
const LIST_OID: [u8; 10] = [0x2b, 0x06, 0x01, 0x04, 0x01, 0xd6, 0x79, 0x02, 0x04, 0x02];

/// The number TLS 1.2 gives ECDSA, and RSA, among signature algorithms, and
/// SHA-256 among hashes (RFC 5246, section 7.4.1.4.1), which RFC 6962 has a
/// log sign with.
const ECDSA: u8 = 3;
const RSA: u8 = 1;
const SHA256: u8 = 4;

/// A signed certificate timestamp, read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp<'a> {
    log: &'a [u8],
    /// Milliseconds since 1970.
    at: u64,
    extensions: &'a [u8],
    signature: &'a [u8],
}

impl<'a> Stamp<'a> {
    /// The timestamp `written` holds, of version 1, signed over SHA-256, or
    /// nothing within where it is of another.
    fn read(written: &'a [u8]) -> Option<Self> {
        let mut reader = Bytes::new(written);
        if reader.byte().ok()? != 0 {
            return None;
        }
        let log = reader.take(32).ok()?;
        let at = reader.u64().ok()?;
        let extensions = reader.counted_u16().ok()?;
        let hash = reader.byte().ok()?;
        let algorithm = reader.byte().ok()?;
        let signature = reader.counted_u16().ok()?;
        reader.end().ok()?;
        (hash == SHA256 && matches!(algorithm, ECDSA | RSA)).then_some(Self {
            log,
            at,
            extensions,
            signature,
        })
    }

    /// What the log signed: this version and kind of signature, the time,
    /// the kind of entry an unfinished certificate is, the SHA-256 of its
    /// issuer's key, the certificate and the extensions.
    fn signed(&self, issuer: &Digest, unfinished: &[u8]) -> Option<Vec<u8>> {
        let length = u32::try_from(unfinished.len()).ok()?.to_be_bytes();
        // The length is written in three bytes, so its first must be 0.
        let [0, length @ ..] = length else {
            return None;
        };
        let extensions = u16::try_from(self.extensions.len()).ok()?;
        Some(
            [
                &[0, 0][..],
                &self.at.to_be_bytes(),
                &[0, 1],
                issuer.as_bytes(),
                &length,
                unfinished,
                &extensions.to_be_bytes(),
                self.extensions,
            ]
            .concat(),
        )
    }

    /// When it was made.
    fn moment(&self) -> Option<Timestamp> {
        Timestamp::from_millisecond(i64::try_from(self.at).ok()?).ok()
    }
}

/// The timestamps `certificate` carries, each as it is written.
fn stamps(certificate: &Certificate) -> Option<Vec<&[u8]>> {
    let held = der::whole(certificate.extension(LIST)?.value(), Tag::OCTET_STRING)?;
    let mut whole = Bytes::new(held);
    let mut listed = Bytes::new(whole.counted_u16().ok()?);
    whole.end().ok()?;
    let mut stamps = Vec::new();
    while !listed.left().is_empty() {
        stamps.push(listed.counted_u16().ok()?);
    }
    Some(stamps)
}

/// The part of `certificate` its issuer signed, without the extension of
/// its signed timestamps: what the log was handed.
fn unfinished(certificate: &Certificate) -> Option<Vec<u8>> {
    let whole = der::whole(certificate.der(), Tag::SEQUENCE)?;
    let mut fields = Reader::new(Reader::new(whole).element(Tag::SEQUENCE)?);
    let mut kept: Vec<Vec<u8>> = Vec::new();
    while !fields.is_empty() {
        let field = fields.any()?;
        if field.tag() != Tag::explicit(3) {
            kept.push(field.encoded().to_vec());
            continue;
        }
        let mut extensions = Reader::new(der::whole(field.content(), Tag::SEQUENCE)?);
        let mut others: Vec<&[u8]> = Vec::new();
        while !extensions.is_empty() {
            let extension = extensions.any()?;
            if Reader::new(extension.content()).element(Tag::OID)? != LIST_OID {
                others.push(extension.encoded());
            }
        }
        let others = der::write(Tag::SEQUENCE, &others);
        kept.push(der::write(Tag::explicit(3), &[&others]));
    }
    let kept: Vec<&[u8]> = kept.iter().map(Vec::as_slice).collect();
    Some(der::write(Tag::SEQUENCE, &kept))
}

/// That a certificate transparency log of `root`, trusted then, signed that
/// it was handed `certificate`, which `issuer` issued.
pub(crate) async fn listed<V: Verifier + ?Sized>(
    verifier: &V,
    root: &TrustedRoot,
    certificate: &Certificate,
    issuer: &Certificate,
) -> Result<(), Error> {
    let unlisted = || Error::new(Kind::Unlisted);
    let stamps = stamps(certificate).ok_or_else(unlisted)?;
    let unfinished = unfinished(certificate).ok_or_else(unlisted)?;
    let issuer = Digest::of(issuer.key().to_spki());
    let read = |stamp| {
        let stamp = Stamp::read(stamp)?;
        Some((stamp.signed(&issuer, &unfinished)?, stamp.moment()?, stamp))
    };
    for (signed, at, stamp) in stamps.into_iter().filter_map(read) {
        let logs = root.certificate_logs.iter();
        for log in logs.filter(|log| log.is(stamp.log) && log.trusted_at(at)) {
            if holds(verifier, &log.key, Hash::Sha256, &signed, stamp.signature).await? {
                return Ok(());
            }
        }
    }
    Err(unlisted())
}

#[cfg(test)]
mod tests;
