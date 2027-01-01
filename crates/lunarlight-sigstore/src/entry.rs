//! A transparency log's entry: that the log holds it, and that it is of the
//! signature it comes with.
//!
//! An entry is held to the log in two ways. A Rekor v1 log promises to
//! include it, by a signed entry timestamp: its signature over the entry,
//! its index and the moment, which is then a time the signature was made
//! by. And a log proves that it did, by the hashes that lead from the entry
//! to the root of a checkpoint it signed. A Rekor v2 log promises nothing
//! and says no time, so its bundle carries a timestamp of an authority's.
//! A promise is not taken for a proof: only a bundle of the first version,
//! and what cosign keeps beside an image, come without one.

use jiff::Timestamp;
use lunarlight_crypto::x509::Certificate;
use lunarlight_crypto::{Hash, Verifier, pem};
use lunarlight_encoding::{decode_base64, decode_hex, encode_base64, encode_hex};
use lunarlight_json::Integers;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::bundle::{Content, MOST_BUNDLE_BYTES};
use crate::checkpoint::{MOST_PROOF_HASHES, checkpoint, proven};
use crate::counted::EntryKind;
use crate::error::{Error, Kind};
use crate::read::{self, Int, bytes, hash_named, hash_of};
use crate::root::{Log, TrustedRoot};
use crate::signed::holds;

/// An entry of a transparency log's, as a bundle carries it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The number the log gave it among all its trees' entries.
    pub(crate) index: u64,
    /// What names the log.
    pub(crate) log: Vec<u8>,
    /// The kind and the version the bundle says it is of.
    pub(crate) named: Option<(String, String)>,
    /// When the log says it took it, in seconds since 1970.
    pub(crate) at: u64,
    pub(crate) promise: Option<Vec<u8>>,
    pub(crate) proof: Option<Proof>,
    /// Whether the promise is enough where there is no proof.
    pub(crate) unproven: bool,
    /// The entry itself, as the log hashed it.
    pub(crate) body: Vec<u8>,
}

/// The proof that a log includes an entry.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Proof {
    /// The entry's number in its own tree.
    index: u64,
    size: u64,
    root: Vec<u8>,
    hashes: Vec<[u8; 32]>,
    checkpoint: String,
}

/// An entry as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WrittenEntry {
    log_index: Option<Int>,
    log_id: WrittenLogId,
    kind_version: WrittenKind,
    integrated_time: Option<Int>,
    inclusion_promise: Option<WrittenPromise>,
    inclusion_proof: Option<WrittenProof>,
    canonicalized_body: String,
}

/// What names a log, as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenLogId {
    key_id: String,
}

/// What an entry is of, as JSON writes it.
#[derive(Debug, Deserialize)]
struct WrittenKind {
    kind: String,
    version: String,
}

/// A promise as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenPromise {
    signed_entry_timestamp: String,
}

/// A proof as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenProof {
    log_index: Option<Int>,
    root_hash: String,
    tree_size: Option<Int>,
    #[serde(default)]
    hashes: Vec<String>,
    checkpoint: Option<WrittenCheckpoint>,
}

/// A checkpoint as JSON writes it.
#[derive(Debug, Deserialize)]
struct WrittenCheckpoint {
    #[serde(default)]
    envelope: String,
}

impl Entry {
    /// The entry `written` writes, which may come without a proof where
    /// `unproven`.
    pub(crate) fn of(written: WrittenEntry, unproven: bool) -> Option<Self> {
        let promise = match written.inclusion_promise {
            None => None,
            Some(promise) => Some(bytes(&promise.signed_entry_timestamp)?),
        };
        let proof = match written.inclusion_proof {
            None => None,
            Some(proof) => Some(Proof::of(proof)?),
        };
        Some(Self {
            index: Int::of(written.log_index.as_ref())?,
            log: bytes(&written.log_id.key_id)?,
            named: Some((written.kind_version.kind, written.kind_version.version)),
            at: Int::of(written.integrated_time.as_ref())?,
            promise,
            proof,
            unproven,
            body: bytes(&written.canonicalized_body)?,
        })
    }

    /// The log of `root` that holds it, and the moment that log signed it
    /// took it at, where it did.
    pub(crate) async fn held<'r, V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        root: &'r TrustedRoot,
    ) -> Result<(&'r Log, Option<Timestamp>), Error> {
        let log = root.logs.iter().find(|log| log.is(&self.log));
        let log = log.ok_or(Error::new(Kind::Log))?;
        let at = match &self.promise {
            None => None,
            Some(promise) => Some(self.promised(verifier, log, promise).await?),
        };
        match &self.proof {
            Some(proof) => proof.leads(verifier, log, &self.body).await?,
            None if self.unproven && at.is_some() => {}
            None => return Err(Kind::NoProof.into()),
        }
        Ok((log, at))
    }

    /// The moment `promise` says the entry was taken at, where `log` signed
    /// it: over the canonical JSON (RFC 8785) of the entry, the moment, the
    /// log and the index.
    async fn promised<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        log: &Log,
        promise: &[u8],
    ) -> Result<Timestamp, Error> {
        let refused = || Error::new(Kind::Promise);
        let promised = json!({
            "body": encode_base64(&self.body),
            "integratedTime": self.at,
            "logID": encode_hex(&self.log),
            "logIndex": self.index,
        });
        let signed =
            lunarlight_json::canonical(&promised, Integers::Exact).map_err(|_| refused())?;
        if !holds(verifier, &log.key, log.hash, signed.as_bytes(), promise).await? {
            return Err(refused());
        }
        let at = i64::try_from(self.at).map_err(|_| refused())?;
        Timestamp::from_second(at).map_err(|_| refused())
    }

    /// The kind it is of, where it is of `content` as `certificate` signed
    /// it, `message` being the bytes the signature is over: nothing where a
    /// part of it is not that of `content`'s.
    pub(crate) fn of_signature(
        &self,
        content: &Content,
        certificate: &Certificate,
        message: &[u8],
    ) -> Option<EntryKind> {
        let body: Value = read::json(&self.body, MOST_BUNDLE_BYTES)?;
        let body = Body(&body);
        let (kind, version) = (body.text("/kind")?, body.text("/apiVersion")?);
        let named = self.named.as_ref();
        if named.is_some_and(|(own, at)| own != kind || at != version) {
            return None;
        }
        let told = match (kind, version, content) {
            ("hashedrekord", "0.0.1", Content::Message { .. }) => Told {
                kind: EntryKind::HashedRekordV1,
                hash: hash_named(body.text("/spec/data/hash/algorithm")?)?,
                digest: decode_hex(body.text("/spec/data/hash/value")?)?,
                over: message,
                signature: body.bytes("/spec/signature/content")?,
                certificate: body.pem("/spec/signature/publicKey/content")?,
            },
            ("hashedrekord", "0.0.2", _) => Told {
                kind: EntryKind::HashedRekordV2,
                hash: hash_of(body.text("/spec/hashedRekordV002/data/algorithm")?)?,
                digest: body.bytes("/spec/hashedRekordV002/data/digest")?,
                over: message,
                signature: body.bytes("/spec/hashedRekordV002/signature/content")?,
                certificate: body
                    .bytes("/spec/hashedRekordV002/signature/verifier/x509Certificate/rawBytes")?,
            },
            ("dsse", "0.0.1", Content::Envelope { payload, .. }) => {
                body.one("/spec/signatures")?;
                Told {
                    kind: EntryKind::Dsse,
                    hash: hash_named(body.text("/spec/payloadHash/algorithm")?)?,
                    digest: decode_hex(body.text("/spec/payloadHash/value")?)?,
                    over: payload,
                    signature: body.bytes("/spec/signatures/0/signature")?,
                    certificate: body.pem("/spec/signatures/0/verifier")?,
                }
            }
            ("intoto", "0.0.2", Content::Envelope { kind, payload, .. }) => {
                body.one("/spec/content/envelope/signatures")?;
                if body.text("/spec/content/envelope/payloadType")? != kind {
                    return None;
                }
                // The log wrote the envelope's base64 in base64 again.
                let signature = body.bytes("/spec/content/envelope/signatures/0/sig")?;
                Told {
                    kind: EntryKind::Intoto,
                    hash: hash_named(body.text("/spec/content/payloadHash/algorithm")?)?,
                    digest: decode_hex(body.text("/spec/content/payloadHash/value")?)?,
                    over: payload,
                    signature: bytes(std::str::from_utf8(&signature).ok()?)?,
                    certificate: body.pem("/spec/content/envelope/signatures/0/publicKey")?,
                }
            }
            _ => return None,
        };
        let same = told.hash.digest(told.over) == told.digest
            && told.signature == content.signature()
            && told.certificate == certificate.der();
        same.then_some(told.kind)
    }
}

/// What an entry's body says it is of.
struct Told<'a> {
    kind: EntryKind,
    hash: Hash,
    digest: Vec<u8>,
    /// What the digest is to be of.
    over: &'a [u8],
    signature: Vec<u8>,
    certificate: Vec<u8>,
}

/// The body of an entry, asked for a member at a time by its JSON pointer.
struct Body<'a>(&'a Value);

impl<'a> Body<'a> {
    /// The text at `pointer`.
    fn text(&self, pointer: &str) -> Option<&'a str> {
        self.0.pointer(pointer)?.as_str()
    }

    /// The bytes written in base64 at `pointer`.
    fn bytes(&self, pointer: &str) -> Option<Vec<u8>> {
        decode_base64(self.text(pointer)?)
    }

    /// The DER of the certificate whose PEM is written in base64 at
    /// `pointer`.
    fn pem(&self, pointer: &str) -> Option<Vec<u8>> {
        certificate_of(std::str::from_utf8(&self.bytes(pointer)?).ok()?)
    }

    /// That the array at `pointer` holds one value.
    fn one(&self, pointer: &str) -> Option<()> {
        let held = self.0.pointer(pointer)?.as_array()?;
        (held.len() == 1).then_some(())
    }
}

/// The DER of the one certificate `text` writes as PEM.
pub(crate) fn certificate_of(text: &str) -> Option<Vec<u8>> {
    let block = pem::unarmour(text).ok()?;
    (block.label() == "CERTIFICATE").then(|| block.into_der())
}

impl Proof {
    /// The proof `written` writes.
    fn of(written: WrittenProof) -> Option<Self> {
        if written.hashes.len() > MOST_PROOF_HASHES {
            return None;
        }
        let hashes = written
            .hashes
            .iter()
            .map(|hash| bytes(hash)?.try_into().ok())
            .collect::<Option<Vec<[u8; 32]>>>()?;
        Some(Self {
            index: Int::of(written.log_index.as_ref())?,
            size: Int::of(written.tree_size.as_ref())?,
            root: bytes(&written.root_hash)?,
            hashes,
            checkpoint: written
                .checkpoint
                .map(|note| note.envelope)
                .unwrap_or_default(),
        })
    }

    /// That it leads from the entry `body` to the root of a checkpoint
    /// `log` signed, and says of the tree what that checkpoint does.
    async fn leads<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        log: &Log,
        body: &[u8],
    ) -> Result<(), Error> {
        let signed = checkpoint(verifier, &self.checkpoint, log).await?;
        let root = proven(body, self.index, signed.size, &self.hashes);
        if self.size == signed.size && self.root == signed.root && root == Some(signed.root) {
            Ok(())
        } else {
            Err(Kind::Proof.into())
        }
    }
}

#[cfg(test)]
mod tests;
