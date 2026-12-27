//! The Sigstore bundle: a signature with all that is needed to check it, as
//! `dev.sigstore.bundle.v1.Bundle` writes it in JSON.

use std::fmt;

use lunarlight_crypto::Hash;
use lunarlight_crypto::x509::Certificate;
use serde::Deserialize;

use crate::entry::{Entry, WrittenEntry};
use crate::error::{Error, Kind};
use crate::read::{self, bytes, hash_of};
use crate::root::{WrittenCertificate, WrittenChain};

/// The most bytes of a bundle read, and of anything written within one: an
/// attestation that holds a bill of materials is some megabytes.
pub const MOST_BUNDLE_BYTES: usize = 16 * 1024 * 1024;

/// The most log entries, and the most timestamps, of a bundle read: each is
/// checked in turn, and one of each is what a signer writes.
pub const MOST_WITNESSES: usize = 16;

/// The payload type of an in-toto statement in an envelope.
pub(crate) const IN_TOTO: &str = "application/vnd.in-toto+json";

/// A version of the format, which says what a bundle must hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Version {
    /// An entry may come with a promise alone.
    First,
    /// Each entry comes with a proof.
    Second,
    /// And the certificate comes alone, without those above it.
    Third,
}

impl Version {
    /// The version the media type `media_type` names.
    fn of(media_type: &str) -> Option<Self> {
        match media_type {
            "application/vnd.dev.sigstore.bundle+json;version=0.1" => Some(Self::First),
            "application/vnd.dev.sigstore.bundle+json;version=0.2" => Some(Self::Second),
            "application/vnd.dev.sigstore.bundle+json;version=0.3"
            | "application/vnd.dev.sigstore.bundle.v0.3+json" => Some(Self::Third),
            _ => None,
        }
    }
}

/// What a bundle signs.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Content {
    /// Bytes that are kept elsewhere.
    Message {
        /// The digest the bundle says they have.
        digest: Option<(Hash, Vec<u8>)>,
        signature: Vec<u8>,
    },
    /// An envelope of DSSE's, which holds what it signs.
    Envelope {
        /// The type of the payload.
        kind: String,
        payload: Vec<u8>,
        signature: Vec<u8>,
    },
}

impl Content {
    /// The signature.
    pub(crate) fn signature(&self) -> &[u8] {
        match self {
            Self::Message { signature, .. } | Self::Envelope { signature, .. } => signature,
        }
    }
}

/// A signature made with a certificate of Sigstore's, with what proves when
/// it was made and that it is public: read, and not yet checked.
///
/// Nothing it says is true until [`Check`](crate::Check) says so, so nothing
/// it says can be asked of it.
#[derive(Clone, PartialEq, Eq)]
pub struct Bundle {
    pub(crate) certificate: Certificate,
    pub(crate) content: Content,
    pub(crate) entries: Vec<Entry>,
    pub(crate) stamps: Vec<Vec<u8>>,
}

impl Bundle {
    /// The bundle `json` writes, of version 0.1, 0.2 or 0.3, within
    /// [`MOST_BUNDLE_BYTES`].
    ///
    /// # Errors
    ///
    /// [`Kind::Bundle`] where it is longer, is not JSON of a bundle's shape,
    /// names a key of an object twice, signs nothing or more than one thing,
    /// or holds more than [`MOST_WITNESSES`] entries or timestamps;
    /// [`Kind::MediaType`] where it is of another media type;
    /// [`Kind::NoCertificate`] where it names a key; and
    /// [`Kind::Certificate`] where its certificate cannot be read.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        let written: Written = read::json(json, MOST_BUNDLE_BYTES).ok_or(Kind::Bundle)?;
        let version = Version::of(&written.media_type).ok_or(Kind::MediaType)?;
        let material = written.verification_material;
        let certificate = match (material.certificate, material.x509_certificate_chain) {
            (Some(certificate), None) => certificate,
            // The certificates above the first are for finding a way to an
            // authority, and the trusted root holds the way.
            (None, Some(chain)) if version != Version::Third => {
                chain.certificates.into_iter().next().ok_or(Kind::Bundle)?
            }
            (None, None) => return Err(Kind::NoCertificate.into()),
            _ => return Err(Kind::Bundle.into()),
        };
        let content = match (written.message_signature, written.dsse_envelope) {
            (Some(message), None) => message.read(),
            (None, Some(envelope)) => envelope.read(),
            _ => None,
        };
        let stamps = material.timestamp_verification_data.unwrap_or_default();
        let stamps = stamps.rfc3161_timestamps;
        if material.tlog_entries.len() > MOST_WITNESSES || stamps.len() > MOST_WITNESSES {
            return Err(Kind::Bundle.into());
        }
        let unproven = version == Version::First;
        let entries = material.tlog_entries.into_iter();
        let entries: Option<Vec<Entry>> = entries.map(|entry| Entry::of(entry, unproven)).collect();
        let stamps: Option<Vec<Vec<u8>>> = stamps
            .iter()
            .map(|stamp| bytes(&stamp.signed_timestamp))
            .collect();
        Self::with(
            &bytes(&certificate.raw_bytes).ok_or(Kind::Bundle)?,
            content.ok_or(Kind::Bundle)?,
            entries.ok_or(Kind::Bundle)?,
            stamps.ok_or(Kind::Bundle)?,
        )
    }

    /// The bundle of these parts, whose certificate is `certificate`, in
    /// DER.
    pub(crate) fn with(
        certificate: &[u8],
        content: Content,
        entries: Vec<Entry>,
        stamps: Vec<Vec<u8>>,
    ) -> Result<Self, Error> {
        Ok(Self {
            certificate: Certificate::read(certificate).map_err(|_| Kind::Certificate)?,
            content,
            entries,
            stamps,
        })
    }
}

/// Shows what form of content it signs and how much vouches for it: what it
/// holds is not yet checked, and may be megabytes.
impl fmt::Debug for Bundle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let content = match &self.content {
            Content::Message { .. } => "message",
            Content::Envelope { .. } => "envelope",
        };
        f.debug_struct("Bundle")
            .field("content", &content)
            .field("entries", &self.entries.len())
            .field("timestamps", &self.stamps.len())
            .finish_non_exhaustive()
    }
}

/// A bundle as JSON writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Written {
    media_type: String,
    verification_material: WrittenMaterial,
    message_signature: Option<WrittenMessage>,
    dsse_envelope: Option<WrittenEnvelope>,
}

/// What vouches for a signature, as JSON writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenMaterial {
    certificate: Option<WrittenCertificate>,
    x509_certificate_chain: Option<WrittenChain>,
    #[serde(default)]
    tlog_entries: Vec<WrittenEntry>,
    timestamp_verification_data: Option<WrittenStamps>,
}

/// Timestamps as JSON writes them.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenStamps {
    #[serde(default)]
    rfc3161_timestamps: Vec<WrittenStamp>,
}

/// A timestamp as JSON writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenStamp {
    signed_timestamp: String,
}

/// A signature over bytes kept elsewhere, as JSON writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenMessage {
    message_digest: Option<WrittenDigest>,
    signature: String,
}

/// A digest as JSON writes it.
#[derive(Deserialize)]
struct WrittenDigest {
    algorithm: String,
    digest: String,
}

impl WrittenMessage {
    /// What it signs.
    fn read(self) -> Option<Content> {
        let digest = match self.message_digest {
            None => None,
            Some(written) => Some((hash_of(&written.algorithm)?, bytes(&written.digest)?)),
        };
        Some(Content::Message {
            digest,
            signature: bytes(&self.signature)?,
        })
    }
}

/// An envelope as JSON writes it (DSSE's `envelope.md`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WrittenEnvelope {
    payload: String,
    payload_type: String,
    signatures: Vec<WrittenSignature>,
}

/// An envelope's signature as JSON writes it. The key's identifier beside
/// it is a hint nobody signed, and is not read.
#[derive(Deserialize)]
struct WrittenSignature {
    sig: String,
}

impl WrittenEnvelope {
    /// What it signs, where it holds the one signature a bundle's does.
    pub(crate) fn read(self) -> Option<Content> {
        let mut signatures = self.signatures.into_iter();
        let (Some(signature), None) = (signatures.next(), signatures.next()) else {
            return None;
        };
        Some(Content::Envelope {
            kind: self.payload_type,
            payload: bytes(&self.payload)?,
            signature: bytes(&signature.sig)?,
        })
    }
}

#[cfg(test)]
mod tests;
