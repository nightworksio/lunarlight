//! The FIDO Metadata Service, version 3: what FIDO publishes of every
//! authenticator model it knows, fetched, checked and read into
//! [`Models`].
//!
//! The metadata is one JWS of some ten megabytes, whose payload lists the
//! models. It is checked as section 3.2 of the FIDO Metadata Service
//! (version 3.1) has a relying party check it:
//!
//! 1. It is a JWS in the compact form that carries its key's certificates
//!    in `x5c`. One that names them by a URL in `x5u` instead is refused:
//!    FIDO writes `x5c`, and a URL is one more thing to be led astray by.
//! 2. The certificates are a chain to the service's root, and none of them
//!    is revoked, each asked of its issuer's revocation list. A list that
//!    cannot be had is no list that names nothing, so the metadata is
//!    refused then.
//! 3. The signature is that of the first certificate.
//! 4. That certificate is made out to the service. The authority FIDO's
//!    certificate is from certifies whoever owns a domain, so its chain
//!    alone says only that somebody does. FIDO's says that it is a server's
//!    (RFC 5280, section 4.2.1.12), and none that says it is for something
//!    else is taken. One that names no purpose is for any, and is taken on
//!    its name.
//! 5. The payload is read. One with an object that names a member twice, at
//!    any depth, is refused: one reader keeps the first of the two and
//!    another the last, and a report FIDO signed would be there for the one
//!    and not for the other. A model with neither an AAGUID nor a key's
//!    identifier, as one of FIDO's older UAF protocol is, is passed over,
//!    and so is a status not read here, as section 3.1.4 asks, and a root
//!    that is no certificate read here, to which no chain then leads. Each
//!    report keeps the day it took effect (`effectiveDate`), which the
//!    model is judged by as [`Models`] says; one whose day is not written as
//!    ISO 8601 writes one is kept as one of no day, in force for as long as
//!    it is listed.
//!
//! The service's root is held to its dates, as every root of a chain is.
//! 6. Its number is no lower than that of the metadata held, and the day
//!    its next issue is due is not over. Section 3.2 leaves the second to
//!    the relying party. Here it is refused, since whoever keeps the next
//!    issue from arriving keeps from it what that revokes.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use lunarlight_crypto::jws::{Compact, JwsError};
use lunarlight_crypto::x509::{
    AlternativeName, Certificate, Check, MOST_LIST_BYTES, RevocationList,
};
use lunarlight_crypto::{Algorithm, Verifier};
use lunarlight_encoding::decode_base64;
use lunarlight_http::{Http, Method, Request, Response, ServiceAnswer, Validators};
use lunarlight_secret::SecretText;
use serde_json::{Map, Value};

use crate::encoding::from_uuid;
use crate::error::{Error, Kind};
use crate::models::{
    MOST_MODEL_ROOTS, MOST_MODELS, Model, ModelStatus, Models, Report, day, in_order,
    key_identifiers,
};
use crate::party::{MOST_NAME_BYTES, listed_once, root};

mod error;

pub use error::{MetadataError, MetadataKind};

/// Where FIDO publishes its metadata.
pub const METADATA_URL: &str = "https://mds.fidoalliance.org/";

/// The name the certificate FIDO signs its metadata with is made out to.
pub const METADATA_SIGNER: &str = "mds.fidoalliance.org";

/// The root FIDO's certificate chains to, `GlobalSign`'s Root R3, in DER in
/// base64 with its padding.
pub const METADATA_ROOT: &str = "MIIDXzCCAkegAwIBAgILBAAAAAABIVhTCKIwDQYJKoZIhvcNAQELBQAwTDEgMB4GA1UECxMXR2xvYmFsU2lnbiBSb290IENBIC0gUjMxEzARBgNVBAoTCkdsb2JhbFNpZ24xEzARBgNVBAMTCkdsb2JhbFNpZ24wHhcNMDkwMzE4MTAwMDAwWhcNMjkwMzE4MTAwMDAwWjBMMSAwHgYDVQQLExdHbG9iYWxTaWduIFJvb3QgQ0EgLSBSMzETMBEGA1UEChMKR2xvYmFsU2lnbjETMBEGA1UEAxMKR2xvYmFsU2lnbjCCASIwDQYJKoZIhvcNAQEBBQADggEPADCCAQoCggEBAMwldpB5BngiFvXAg7aEyiie/QV2EcWtiHL8RgJDx7KKnQRfJMsuS+FggkbhUqsMgUdwbN1k0ev1LKMPgj0MK66X17YUhhB5uzsTgHeMCOFJ0mpiLx9e+pZo34knlTifBtc+ycsmWQ1z3rDI6SYOgxXG71uL0gRgykmmKPZpO/bLyCiR5Z2KYVc3rHQU3HTgOu5yLy6c+9C7v/U9AOEGM+iCK65TpjoWc4zdQQ4gOsC0p6Hpsk+QLjJg6VfLuQSSaGjlOCZgdbKfd/+RFO+uIEn8rUAVSNECMWEZXriX7613t2Saer9fwRPvm2L7DWzgVGkWqQPabumDk3F2xmmFghcCAwEAAaNCMEAwDgYDVR0PAQH/BAQDAgEGMA8GA1UdEwEB/wQFMAMBAf8wHQYDVR0OBBYEFI/wS3+oLkUkrk1Q+mOai97i3Ru8MA0GCSqGSIb3DQEBCwUAA4IBAQBLQNvAUKr+yAzv95ZURUm7lgAJQayzE4aGKAczymvmdLm6AC2upArT9fHxD4q/c2dKg8dEe3jgr25sbwMpjjM5RcOO5LlXbKr8EpbsU8Yt5CRsuZRj+9xTaGdWPoO4zzUhw8lo/s7awlOqzJCK6fBdRoyV3XpYKBovHd7NADdBj+1EbddTKJd+82cEHhXXipa0095MJ6RMG3NzdvQXmcIfeg7jLQitChws/zyrVQ4PkX4268NXSb7hLi18YIvDQVETI53O9zJrlAGomecsMx86OyXShkDOOyyGeMlhLxS67ttVb9+E7gUJTb0o2HLO02JQZR7rkpeDMdmztcpHWD9f";

/// The most bytes of metadata read: some three times what FIDO publishes.
pub const MOST_METADATA_BYTES: usize = 32 * 1024 * 1024;

/// The purpose of a server's certificate, `id-kp-serverAuth`, which is what
/// FIDO's names.
const FOR_A_SERVER: &str = "1.3.6.1.5.5.7.3.1";

/// The most addresses one certificate's revocation list is asked for at.
const MOST_POINTS: usize = 4;

/// The algorithms metadata is taken signed under: RSA over SHA-256, which
/// FIDO signs under, and ECDSA, which the specification's example does.
const SIGNED_UNDER: [Algorithm; 3] = [
    Algorithm::RsaPkcs1Sha256,
    Algorithm::EcdsaP256Sha256,
    Algorithm::EcdsaP384Sha384,
];

/// A service that publishes metadata as the FIDO Metadata Service does:
/// where, under what name it signs, and the roots its certificate chains
/// to.
///
/// Its `Debug` shows its URL without its query.
#[derive(Clone, PartialEq, Eq)]
pub struct MetadataService {
    url: SecretText,
    signer: String,
    roots: Vec<Certificate>,
}

impl fmt::Debug for MetadataService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MetadataService")
            .field("url", &self.url.without_credentials())
            .field("signer", &self.signer)
            .field("roots", &self.roots)
            .finish()
    }
}

impl MetadataService {
    /// FIDO's own: [`METADATA_URL`], [`METADATA_SIGNER`] and
    /// [`METADATA_ROOT`].
    ///
    /// # Errors
    ///
    /// None: the root is one that is read.
    pub fn fido() -> Result<Self, Error> {
        Self::new(
            SecretText::plain(METADATA_URL),
            METADATA_SIGNER,
            &[root(METADATA_ROOT)?],
        )
    }

    /// The service at `url` whose certificate is made out to the DNS name
    /// `signer` and chains to one of `roots`: one a vendor or a test keeps.
    /// The certificate is for a server, as FIDO's is, or names no purpose.
    ///
    /// # Errors
    ///
    /// [`Kind::Roots`] where no root is given, or one is given twice.
    pub fn new(url: SecretText, signer: &str, roots: &[Certificate]) -> Result<Self, Error> {
        if roots.is_empty() || !listed_once(roots, |_| true) {
            return Err(Kind::Roots.into());
        }
        Ok(Self {
            url,
            signer: signer.to_owned(),
            roots: roots.to_vec(),
        })
    }

    /// The models `metadata` lists, as it was served, checked at `now`, its
    /// certificates against the revocation lists `lists` and its signatures
    /// through `verifier`. `held` is the number of the metadata held, where
    /// some is.
    ///
    /// For a caller that fetches for itself; [`MetadataService::fetch`]
    /// does both.
    ///
    /// # Errors
    ///
    /// The [`MetadataKind`] of the first check that fails, in the order they
    /// are declared in.
    pub async fn check<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        metadata: &[u8],
        lists: &[RevocationList],
        held: Option<u32>,
        now: Timestamp,
    ) -> Result<Models, MetadataError> {
        let token = token(metadata)?;
        let check = Check::new(&self.roots, now).against(lists);
        self.signed(verifier, &token, &check).await?;
        contents(&token, held, now)
    }

    /// The models the service lists, asked for through `http` and checked at
    /// `now` as [`MetadataService::check`] checks them, against the
    /// revocation lists its certificates name, fetched through `http` too;
    /// or nothing where the service has none newer than `held`, the number
    /// of the metadata held.
    ///
    /// The metadata is good until the day it says its next is due, so it is
    /// asked for once a day at the most, and kept with
    /// [`Models::to_json`]. The revocation lists are at addresses its
    /// certificates name, on plain `http`, as authorities serve them: a list
    /// is signed. They are asked for only once the chain, the signature and
    /// the name have held, so nobody but the authority chooses where.
    ///
    /// # Errors
    ///
    /// As [`MetadataService::check`], and [`MetadataKind::Unanswered`],
    /// [`MetadataKind::Answered`] and [`MetadataKind::TooLong`] for the
    /// service's own answer. A revocation list that cannot be had is
    /// [`MetadataKind::Chain`], with `revocation_unknown`.
    pub async fn fetch<H, V>(
        &self,
        http: &H,
        verifier: &V,
        held: Option<u32>,
        now: Timestamp,
    ) -> Result<Option<Models>, MetadataError>
    where
        H: Http + ?Sized,
        V: Verifier + ?Sized,
    {
        // The service's entity tag is the number (section 3.2).
        let tag = held.map(|number| format!("\"{number}\""));
        let known = Validators::given(tag.as_deref(), None);
        let request = Request::new(Method::Get, self.url.clone()).at_most(MOST_METADATA_BYTES);
        let response = http.send(known.asked(request)).await?;
        if known.unchanged(&response) {
            return Ok(None);
        }
        let metadata = body(response)?;
        let token = token(&metadata)?;
        let check = Check::new(&self.roots, now);
        let chain = self.signed(verifier, &token, &check).await?;
        let lists = lists(http, &chain).await;
        check
            .against(&lists)
            .verify(&verifier, &chain)
            .await
            .map_err(MetadataError::chain)?;
        contents(&token, held, now).map(Some)
    }

    /// The certificates of `token`, whose signature is the first one's, made
    /// out to the service, once `check` finds them a chain.
    async fn signed<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        token: &Compact<'_>,
        check: &Check<'_>,
    ) -> Result<Vec<Certificate>, MetadataError> {
        let algorithm = token
            .algorithm(&SIGNED_UNDER)
            .map_err(|_| MetadataError::new(MetadataKind::Algorithm))?;
        let chain = token
            .certificates()
            .map_err(|_| MetadataError::new(MetadataKind::Unreadable))?;
        let own = token
            .verify_chained(&verifier, algorithm, check)
            .await
            .map_err(|error| match error {
                JwsError::Chain(error) => MetadataError::chain(error),
                _ => MetadataError::new(MetadataKind::Signature),
            })?;
        let names = own.alternative_names().unwrap_or_default();
        let made_out = names.iter().any(|name| {
            matches!(name, AlternativeName::Dns(name) if name.eq_ignore_ascii_case(&self.signer))
        });
        let serves = own
            .purposes()
            .is_none_or(|purposes| purposes.iter().any(|purpose| purpose == FOR_A_SERVER));
        if !made_out || !serves {
            return Err(MetadataError::new(MetadataKind::Signer));
        }
        Ok(chain)
    }
}

/// The body of `response`, a success read whole.
fn body(response: Response) -> Result<Vec<u8>, MetadataError> {
    if !response.succeeded() {
        let answer = ServiceAnswer::of(response.status).waiting(response.retry_after());
        return Err(MetadataError::answered(answer));
    }
    if let Some(long) = response.too_long() {
        return Err(long.into());
    }
    Ok(response.body.unwrap_or_default())
}

/// The JWS `metadata` is, with the line's end some servers write after it.
fn token(metadata: &[u8]) -> Result<Compact<'_>, MetadataError> {
    if metadata.len() > MOST_METADATA_BYTES {
        return Err(MetadataError::new(MetadataKind::TooLong));
    }
    std::str::from_utf8(metadata.trim_ascii_end())
        .ok()
        .and_then(|text| Compact::read_within(text, MOST_METADATA_BYTES).ok())
        .ok_or(MetadataError::new(MetadataKind::Unreadable))
}

/// The revocation lists the certificates of `chain` name, one of each that
/// could be had: what is missing is told by the check against them.
async fn lists<H: Http + ?Sized>(http: &H, chain: &[Certificate]) -> Vec<RevocationList> {
    let mut lists = Vec::with_capacity(chain.len());
    for certificate in chain {
        let points = certificate.revocation_points();
        let points = points
            .iter()
            .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
            .take(MOST_POINTS);
        for url in points {
            if let Some(list) = list(http, url).await {
                lists.push(list);
                break;
            }
        }
    }
    lists
}

/// The revocation list at `url`, where one can be had there.
async fn list<H: Http + ?Sized>(http: &H, url: &str) -> Option<RevocationList> {
    let request = Request::new(Method::Get, SecretText::plain(url)).at_most(MOST_LIST_BYTES);
    let response = http.send(request).await.ok()?;
    let body = response.succeeded().then_some(response.body)??;
    RevocationList::read(&body).ok()
}

/// The models the payload of `token`, whose signature has held, lists, where
/// it is metadata as FIDO writes it, no older than `held` and not overdue at
/// `now`.
fn contents(
    token: &Compact<'_>,
    held: Option<u32>,
    now: Timestamp,
) -> Result<Models, MetadataError> {
    // The one reader of a payload that refuses a member named twice.
    let payload = token.unverified_claims().ok();
    let models = payload
        .and_then(|payload| read(&payload))
        .ok_or(MetadataError::new(MetadataKind::Contents))?;
    if held > models.number {
        return Err(MetadataError::new(MetadataKind::Older));
    }
    if !models.stands_at(now) {
        return Err(MetadataError::new(MetadataKind::Expired));
    }
    Ok(models)
}

/// The models `payload` lists (section 3.1.6): an object of `no`, its
/// number, `nextUpdate`, the day its next issue is due, and `entries`, one
/// for each model.
fn read(payload: &Map<String, Value>) -> Option<Models> {
    let entries = payload.get("entries")?.as_array()?;
    if entries.len() > MOST_MODELS {
        return None;
    }
    let mut certificates = Certificates::default();
    let mut models = Vec::with_capacity(entries.len());
    for entry in entries {
        models.push(model(entry, &mut certificates)?);
    }
    Some(Models {
        held: models
            .into_iter()
            .filter(|model| model.aaguid.is_some() || !model.keys.is_empty())
            .collect(),
        number: Some(u32::try_from(payload.get("no")?.as_u64()?).ok()?),
        next_update: Some(day(payload.get("nextUpdate")?.as_str()?)?),
        ..Models::new()
    })
}

/// The certificates read already, by the text they are written as: a vendor
/// lists one root for each of its models.
type Certificates<'a> = HashMap<&'a str, Option<Arc<Certificate>>>;

/// The model an entry describes (section 3.1.1), whose metadata statement
/// names its roots.
fn model<'a>(entry: &'a Value, certificates: &mut Certificates<'a>) -> Option<Model> {
    let aaguid = match entry.as_object()?.get("aaguid") {
        None => None,
        Some(written) => Some(from_uuid(written.as_str()?)?),
    };
    let keys = match entry.get("attestationCertificateKeyIdentifiers") {
        None => Vec::new(),
        Some(written) => key_identifiers(written)?,
    };
    let mut reports = Vec::new();
    for report in entry.get("statusReports")?.as_array()? {
        let Some(status) = ModelStatus::named(report.get("status")?.as_str()?) else {
            continue;
        };
        let effective = report.get("effectiveDate").and_then(Value::as_str);
        reports.push(Report {
            status,
            effective: effective.and_then(day),
        });
    }
    let mut roots = Vec::new();
    let mut description = None;
    if let Some(statement) = entry.get("metadataStatement") {
        let listed = statement.get("attestationRootCertificates")?.as_array()?;
        if listed.len() > MOST_MODEL_ROOTS {
            return None;
        }
        for written in listed {
            let certificate = certificates
                .entry(written.as_str()?)
                .or_insert_with_key(|written| certificate(written));
            roots.extend(certificate.clone());
        }
        description = statement
            .get("description")
            .and_then(Value::as_str)
            .filter(|text| text.len() <= MOST_NAME_BYTES)
            .map(ToOwned::to_owned);
    }
    Some(Model {
        aaguid,
        keys,
        roots,
        reports: in_order(reports),
        description,
    })
}

/// The certificate `written` writes in base64, where it is one read here.
fn certificate(written: &str) -> Option<Arc<Certificate>> {
    let read = Certificate::read(&decode_base64(written)?).ok()?;
    Some(Arc::new(read))
}

#[cfg(test)]
mod tests;
