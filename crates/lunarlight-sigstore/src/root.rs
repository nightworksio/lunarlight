//! The trusted root: the authorities and the logs whose word is taken, and
//! for how long each of them was theirs to give.
//!
//! It is the JSON of `dev.sigstore.trustroot.v1.TrustedRoot` that Sigstore
//! publishes through its TUF repository, and a private instance beside its
//! own. TUF is not spoken here, and the root is handed in. A TUF client
//! keeps state: the last version of each role it saw, which is what stops a
//! rollback, on a disk that outlives the process, and keys that are rotated
//! by the root before them. A verifier that does no I/O has nowhere to keep
//! it, and one that fetched a root without it would take any root a stale
//! mirror hands out. So whoever runs this fetches the file with a TUF
//! client, as `cosign trusted-root create` and `gh attestation
//! trusted-root` do, or pins it with its own release.

use std::collections::BTreeSet;
use std::fmt;

use jiff::Timestamp;
use lunarlight_crypto::x509::{BasicConstraints, Certificate, ChainError, Check};
use lunarlight_crypto::{Curve, Hash, KeyKind, PublicKey, Verifier};
use serde::Deserialize;

use crate::error::{Error, Kind};
use crate::read::{self, Period, WrittenPeriod, bytes};

/// The most bytes of a trusted root's JSON read: Sigstore's own is some
/// seven kilobytes.
pub const MOST_ROOT_BYTES: usize = 1024 * 1024;

/// The most logs of a kind, and the most authorities of one, a trusted root
/// holds: each is asked of a signature in turn.
pub const MOST_TRUSTED: usize = 64;

/// The media types a trusted root is read of.
const MEDIA_TYPES: [&str; 3] = [
    "application/vnd.dev.sigstore.trustedroot+json;version=0.1",
    "application/vnd.dev.sigstore.trustedroot.v0.1+json",
    "application/vnd.dev.sigstore.trustedroot.v0.2+json",
];

/// The purpose of a certificate that signs timestamps.
pub(crate) const TIME_STAMPING: &str = "1.3.6.1.5.5.7.3.8";

/// The purpose of a certificate that signs code.
const CODE_SIGNING: &str = "1.3.6.1.5.5.7.3.3";

/// The authorities and the logs whose word is taken: the certificate
/// authorities that vouch for an identity, the certificate transparency
/// logs they hand each certificate to, the transparency logs signatures are
/// kept in, and the timestamp authorities.
///
/// A log or an authority whose key or certificates are not read here is
/// passed over, so what only it vouches for is refused.
#[derive(Clone, PartialEq, Eq)]
pub struct TrustedRoot {
    pub(crate) logs: Vec<Log>,
    pub(crate) certificate_logs: Vec<Log>,
    pub(crate) authorities: Vec<Authority>,
    pub(crate) timestampers: Vec<Authority>,
}

impl TrustedRoot {
    /// The trusted root `json` writes, within [`MOST_ROOT_BYTES`].
    ///
    /// # Errors
    ///
    /// [`Kind::TrustedRoot`] where it is longer, is not JSON of a trusted
    /// root's shape and one of its media types, names a key of an object
    /// twice, holds a period that says no start, lists more than
    /// [`MOST_TRUSTED`] of a kind, or names two logs of a kind by one id: an
    /// entry says whose it is by that id, so which log's word is taken
    /// would be told by their order alone.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        let written: WrittenRoot = read::json(json, MOST_ROOT_BYTES).ok_or_else(unread)?;
        if !MEDIA_TYPES.contains(&written.media_type.as_str()) {
            return Err(unread());
        }
        let read = Self {
            logs: each(&written.tlogs, Log::read)?,
            certificate_logs: each(&written.ctlogs, Log::read)?,
            authorities: each(&written.certificate_authorities, Authority::read)?,
            timestampers: each(&written.timestamp_authorities, Authority::read)?,
        };
        apart(&written.tlogs)?;
        apart(&written.ctlogs)?;
        Ok(read)
    }

    /// The authority of the trusted root that had issued `certificate`, a
    /// code-signing certificate, by each of `times`: the certificate that
    /// signed it.
    pub(crate) async fn issuer<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        certificate: &Certificate,
        times: &[Timestamp],
    ) -> Result<&Certificate, Error> {
        if !for_purpose(certificate, CODE_SIGNING) {
            return Err(Kind::Chain.into());
        }
        let mut refused = Error::chain(ChainError::NoRoot);
        for authority in &self.authorities {
            match authority.vouches(verifier, certificate, times).await {
                Ok(issuer) => return Ok(issuer),
                Err(error) => refused = Error::chain(error),
            }
        }
        Err(refused)
    }
}

/// Shows how many of each it holds: keys and certificates say nothing to a
/// reader of a log.
impl fmt::Debug for TrustedRoot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrustedRoot")
            .field("logs", &self.logs.len())
            .field("certificate_logs", &self.certificate_logs.len())
            .field("authorities", &self.authorities.len())
            .field("timestampers", &self.timestampers.len())
            .finish()
    }
}

/// Whether `certificate` says it is an authority's, which issues others.
fn issues(certificate: &Certificate) -> bool {
    certificate
        .basic_constraints()
        .is_some_and(BasicConstraints::authority)
}

/// Whether `certificate` says it is for `purpose` and nothing else.
pub(crate) fn for_purpose(certificate: &Certificate, purpose: &str) -> bool {
    certificate
        .purposes()
        .is_some_and(|purposes| purposes.len() == 1 && purposes.iter().any(|one| one == purpose))
}

/// That what is read is no trusted root.
const fn unread() -> Error {
    Error::new(Kind::TrustedRoot)
}

/// What `read` reads each of `written` as, those it passes over left out,
/// where there are no more than [`MOST_TRUSTED`].
fn each<W, T>(
    written: &[W],
    read: impl Fn(&W) -> Result<Option<T>, Error>,
) -> Result<Vec<T>, Error> {
    if written.len() > MOST_TRUSTED {
        return Err(unread());
    }
    let mut all = Vec::with_capacity(written.len());
    for one in written {
        all.extend(read(one)?);
    }
    Ok(all)
}

/// That no two of `logs` are named by one id, those whose key is not read
/// here among them.
fn apart(logs: &[WrittenLog]) -> Result<(), Error> {
    let mut named = BTreeSet::new();
    for log in logs {
        for id in log.ids()? {
            if !named.insert(id) {
                return Err(unread());
            }
        }
    }
    Ok(())
}

/// A log, of signatures or of certificates.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Log {
    /// Its name: its address without the scheme, as its checkpoints name
    /// it.
    pub(crate) name: String,
    pub(crate) key: PublicKey,
    /// The hash its key signs over.
    pub(crate) hash: Hash,
    /// What an entry names it by.
    ids: BTreeSet<Vec<u8>>,
    period: Option<Period>,
}

impl Log {
    /// The log `written` writes, or nothing where its key is not one read
    /// here.
    fn read(written: &WrittenLog) -> Result<Option<Self>, Error> {
        let ids = written.ids()?;
        let der = bytes(&written.public_key.raw_bytes).ok_or_else(unread)?;
        let period = match &written.public_key.valid_for {
            None => None,
            Some(period) => Some(Period::of(period).ok_or_else(unread)?),
        };
        let details = written.public_key.key_details.as_deref();
        let Some((hash, key)) = details.and_then(|details| key(details, &der)) else {
            return Ok(None);
        };
        let address = &written.base_url;
        let name = address
            .strip_prefix("https://")
            .or_else(|| address.strip_prefix("http://"))
            .unwrap_or(address);
        Ok(Some(Self {
            name: name.trim_end_matches('/').to_owned(),
            key,
            hash,
            ids,
            period,
        }))
    }

    /// Whether `id` names it.
    pub(crate) fn is(&self, id: &[u8]) -> bool {
        self.ids.contains(id)
    }

    /// Whether its key was trusted at `at`.
    pub(crate) fn trusted_at(&self, at: Timestamp) -> bool {
        self.period.as_ref().is_some_and(|period| period.holds(at))
    }
}

/// The key `der` holds and the hash it signs over, as the name `details` of
/// Protocol Buffers' `PublicKeyDetails` says, where it is a key read here
/// and of that kind.
fn key(details: &str, der: &[u8]) -> Option<(Hash, PublicKey)> {
    let key = match details {
        "PKCS1_RSA_PKCS1V5" => PublicKey::from_pkcs1(der),
        _ => PublicKey::from_spki(der),
    }
    .ok()?;
    let hash = match (details, key.kind()) {
        ("PKIX_ECDSA_P384_SHA_384", KeyKind::Ec(Curve::P384)) => Hash::Sha384,
        ("PKIX_ECDSA_P256_SHA_256", KeyKind::Ec(Curve::P256))
        | ("PKIX_ED25519", KeyKind::Ed25519)
        | (
            "PKCS1_RSA_PKCS1V5"
            | "PKIX_RSA_PKCS1V5"
            | "PKIX_RSA_PKCS1V15_2048_SHA256"
            | "PKIX_RSA_PKCS1V15_3072_SHA256"
            | "PKIX_RSA_PKCS1V15_4096_SHA256",
            KeyKind::Rsa,
        ) => Hash::Sha256,
        _ => return None,
    };
    Some((hash, key))
}

/// An authority: its certificates, the one it issues by first, and the last
/// one its anchor.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Authority {
    pub(crate) certificates: Vec<Certificate>,
    period: Period,
}

impl Authority {
    /// The authority `written` writes, or nothing where a certificate of it
    /// is not one read here.
    fn read(written: &WrittenAuthority) -> Result<Option<Self>, Error> {
        let period = written.valid_for.as_ref().and_then(Period::of);
        let period = period.ok_or_else(unread)?;
        let listed = &written.cert_chain.certificates;
        let mut certificates = Vec::with_capacity(listed.len());
        for certificate in listed {
            let der = bytes(&certificate.raw_bytes).ok_or_else(unread)?;
            match Certificate::read(&der) {
                Ok(certificate) => certificates.push(certificate),
                Err(_) => return Ok(None),
            }
        }
        Ok(Some(Self {
            certificates,
            period,
        }))
    }

    /// The certificates of its own that issue others, its anchor last.
    fn issuing(&self) -> Vec<Certificate> {
        let issuing = self.certificates.iter().filter(|own| issues(own));
        issuing.cloned().collect()
    }

    /// Whether it may be `certificate` that stamps for it. The certificate it
    /// stamps with is listed below those that issue others where whoever
    /// wrote the root knows which it is, and then no other of the same
    /// issuer's is it, whatever a token brings.
    pub(crate) fn stamps_with(&self, certificate: &Certificate) -> bool {
        let mut listed = self.certificates.iter().filter(|own| !issues(own));
        listed.clone().next().is_none() || listed.any(|own| own == certificate)
    }

    /// Its certificate that signed `certificate`, where it had by each of
    /// `times`, every certificate up to its anchor holding then, and the
    /// authority itself trusted: the hybrid model Sigstore's client
    /// specification asks for (section 4.3).
    pub(crate) async fn vouches<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        certificate: &Certificate,
        times: &[Timestamp],
    ) -> Result<&Certificate, ChainError> {
        let mut chain = vec![certificate.clone()];
        chain.extend(self.issuing());
        // The last is the anchor, and never the certificate itself.
        let anchor = chain.pop().filter(|_| !chain.is_empty());
        let anchor = anchor.ok_or(ChainError::NoRoot)?;
        let anchors = std::slice::from_ref(&anchor);
        for at in times {
            // The authority was one only while all of it held: its period
            // here, and its anchor, which the chain's check holds to its
            // dates as it holds every other certificate of the chain.
            if !self.period.holds(*at) {
                return Err(ChainError::OutOfDate);
            }
            Check::new(anchors, *at).verify(&verifier, &chain).await?;
        }
        self.certificates
            .iter()
            .find(|own| own.subject() == certificate.issuer())
            .ok_or(ChainError::NoRoot)
    }
}

/// A trusted root as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenRoot {
    media_type: String,
    #[serde(default)]
    tlogs: Vec<WrittenLog>,
    #[serde(default)]
    certificate_authorities: Vec<WrittenAuthority>,
    #[serde(default)]
    ctlogs: Vec<WrittenLog>,
    #[serde(default)]
    timestamp_authorities: Vec<WrittenAuthority>,
}

/// A log as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenLog {
    base_url: String,
    public_key: WrittenKey,
    log_id: Option<WrittenId>,
    checkpoint_key_id: Option<WrittenId>,
}

impl WrittenLog {
    /// What an entry names the log by: its id, and its checkpoints' where
    /// that is another.
    fn ids(&self) -> Result<BTreeSet<Vec<u8>>, Error> {
        let named = [&self.log_id, &self.checkpoint_key_id];
        let named = named.into_iter().flatten();
        named
            .map(|id| bytes(&id.key_id).ok_or_else(unread))
            .collect()
    }
}

/// A key as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenKey {
    raw_bytes: String,
    key_details: Option<String>,
    valid_for: Option<WrittenPeriod>,
}

/// What a log is named by, as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenId {
    key_id: String,
}

/// An authority as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenAuthority {
    cert_chain: WrittenChain,
    valid_for: Option<WrittenPeriod>,
}

/// Certificates as JSON writes them.
#[derive(Debug, Deserialize)]
pub(crate) struct WrittenChain {
    #[serde(default)]
    pub(crate) certificates: Vec<WrittenCertificate>,
}

/// A certificate as JSON writes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WrittenCertificate {
    pub(crate) raw_bytes: String,
}

#[cfg(test)]
mod tests;
