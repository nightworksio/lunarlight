//! What cosign keeps beside an image: signatures and attestations, each a
//! layer of a manifest under the image's `sha256-<hex>.sig` or
//! `sha256-<hex>.att` tag, with what proves it in the layer's annotations.
//!
//! Where cosign keeps a bundle beside an image instead, as a referrer of
//! the artifact type [`BUNDLE_ARTIFACT`], the layer is the bundle and
//! [`Bundle::from_json`] reads it.

use std::collections::BTreeMap;

use lunarlight_encoding::{decode_base64, decode_hex};
use serde::Deserialize;

use crate::bundle::{Bundle, Content, MOST_BUNDLE_BYTES, WrittenEnvelope};
use crate::counted::BundleVersion;
use crate::entry::{Entry, certificate_of};
use crate::error::{Error, Kind};
use crate::read;
use crate::statement::Artifact;

/// The artifact type, and the layer's media type, of a bundle kept beside
/// an image as a referrer.
pub const BUNDLE_ARTIFACT: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";

/// The media type of a layer that holds what cosign signed of an image.
pub const SIMPLE_SIGNING: &str = "application/vnd.dev.cosign.simplesigning.v1+json";

/// The media type of a layer that holds an attestation, in its envelope.
pub const ENVELOPE: &str = "application/vnd.dsse.envelope.v1+json";

/// The annotation that holds the signature of a layer.
const SIGNATURE: &str = "dev.cosignproject.cosign/signature";

/// The annotation that holds the certificate it was made with, as PEM.
const CERTIFICATE: &str = "dev.sigstore.cosign/certificate";

/// The annotation that holds the log's entry, with its promise.
const ENTRY: &str = "dev.sigstore.cosign/bundle";

/// The annotation that holds an authority's timestamp.
const TIMESTAMP: &str = "dev.sigstore.cosign/rfc3161timestamp";

/// What cosign says it signs of an image.
const IMAGE_SIGNATURE: &str = "cosign container image signature";

/// The log's entry as cosign writes it.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WrittenEntry {
    signed_entry_timestamp: String,
    payload: WrittenPayload,
}

/// What the log's promise is over, as cosign writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenPayload {
    body: String,
    integrated_time: u64,
    log_index: u64,
    #[serde(rename = "logID")]
    log_id: String,
}

/// An authority's timestamp as cosign writes it.
#[derive(Deserialize)]
struct WrittenTimestamp {
    #[serde(rename = "SignedRFC3161Timestamp")]
    signed: String,
}

/// What cosign signs of an image, in the form called simple signing.
#[derive(Deserialize)]
struct WrittenSigned {
    critical: WrittenCritical,
}

/// The part of it a reader must understand. The name the image was signed
/// under stands beside these and is not held to anything, as cosign's
/// specification says.
#[derive(Deserialize)]
struct WrittenCritical {
    image: WrittenImage,
    #[serde(rename = "type")]
    kind: String,
}

/// The image it is of.
#[derive(Deserialize)]
struct WrittenImage {
    #[serde(rename = "docker-manifest-digest")]
    digest: String,
}

impl Bundle {
    /// The signature cosign keeps in the `annotations` of a layer of the
    /// media type [`SIMPLE_SIGNING`]: checked over the layer's bytes with
    /// [`Check::image`](crate::Check::image).
    ///
    /// # Errors
    ///
    /// [`Kind::NoCertificate`] where the layer was signed with a key,
    /// [`Kind::Certificate`] where the certificate cannot be read, and
    /// [`Kind::Bundle`] where there is no signature or an annotation is not
    /// what cosign writes.
    pub fn from_cosign_signature(annotations: &BTreeMap<String, String>) -> Result<Self, Error> {
        let signature = annotations.get(SIGNATURE).ok_or(Kind::Bundle)?;
        let content = Content::Message {
            digest: None,
            signature: decode_base64(signature).ok_or(Kind::Bundle)?,
        };
        annotated(annotations, content)
    }

    /// The attestation cosign keeps in `layer`, the bytes of a layer of the
    /// media type [`ENVELOPE`], with that layer's `annotations`: checked
    /// with [`Check::statement`](crate::Check::statement).
    ///
    /// # Errors
    ///
    /// As [`Bundle::from_cosign_signature`] says, and [`Kind::Bundle`]
    /// where the layer is not an envelope of one signature within
    /// [`MOST_BUNDLE_BYTES`].
    pub fn from_cosign_attestation(
        annotations: &BTreeMap<String, String>,
        layer: &[u8],
    ) -> Result<Self, Error> {
        let envelope: Option<WrittenEnvelope> = read::json(layer, MOST_BUNDLE_BYTES);
        let content = envelope.and_then(WrittenEnvelope::read);
        annotated(annotations, content.ok_or(Kind::Bundle)?)
    }
}

/// The bundle of `content` that a layer's `annotations` vouch for.
fn annotated(annotations: &BTreeMap<String, String>, content: Content) -> Result<Bundle, Error> {
    let certificate = annotations.get(CERTIFICATE).ok_or(Kind::NoCertificate)?;
    let certificate = certificate_of(certificate).ok_or(Kind::Certificate)?;
    let entries = match annotations.get(ENTRY) {
        None => Vec::new(),
        Some(written) => vec![entry(written).ok_or(Kind::Bundle)?],
    };
    let stamps = match annotations.get(TIMESTAMP) {
        None => Vec::new(),
        Some(written) => vec![timestamp(written).ok_or(Kind::Bundle)?],
    };
    Bundle::with(
        BundleVersion::Annotations,
        &certificate,
        content,
        entries,
        stamps,
    )
}

/// The log's entry `written` writes, which comes with a promise and never
/// with a proof.
fn entry(written: &str) -> Option<Entry> {
    let written: WrittenEntry = read::json(written.as_bytes(), MOST_BUNDLE_BYTES)?;
    Some(Entry {
        index: written.payload.log_index,
        log: decode_hex(&written.payload.log_id)?,
        named: None,
        at: written.payload.integrated_time,
        promise: Some(decode_base64(&written.signed_entry_timestamp)?),
        proof: None,
        unproven: true,
        body: decode_base64(&written.payload.body)?,
    })
}

/// The authority's answer `written` writes.
fn timestamp(written: &str) -> Option<Vec<u8>> {
    let written: WrittenTimestamp = read::json(written.as_bytes(), MOST_BUNDLE_BYTES)?;
    decode_base64(&written.signed)
}

/// That `payload`, which was signed, is cosign's word of `image`.
pub(crate) fn signs(payload: &[u8], image: &Artifact) -> Result<(), Error> {
    let signed: Option<WrittenSigned> = read::json(payload, MOST_BUNDLE_BYTES);
    let critical = signed.ok_or(Kind::Statement)?.critical;
    if critical.kind != IMAGE_SIGNATURE {
        return Err(Kind::Statement.into());
    }
    let (name, hex) = critical
        .image
        .digest
        .split_once(':')
        .ok_or(Kind::Statement)?;
    if image.is(&BTreeMap::from([(name.to_owned(), hex.to_owned())])) {
        Ok(())
    } else {
        Err(Kind::Artifact.into())
    }
}

#[cfg(test)]
mod tests;
