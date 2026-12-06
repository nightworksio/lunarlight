//! AWS Signature Version 4, over any request.

use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use lunarlight_http::Request;
use lunarlight_secret::{Secret, SecretText};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::canonical::{self, target};
use crate::credentials::Credentials;
use crate::error::{Error, named};

/// The signature's algorithm, as AWS names it.
const ALGORITHM: &str = "AWS4-HMAC-SHA256";

/// The headers that are not signed, though a request has them.
///
/// Each is one that something between the caller and AWS may add, change or
/// drop, and a signed header that arrives changed is a signature that does
/// not match: a proxy rewrites the agent and the connection, a client the
/// transfer's coding and the expectation of a `100 Continue`, and a tracer
/// the trace id. The authorization is what is written here.
const UNSIGNED: [&str; 6] = [
    "authorization",
    "connection",
    "expect",
    "transfer-encoding",
    "user-agent",
    "x-amzn-trace-id",
];

/// The header the time of the signature is in.
const DATE: &str = "x-amz-date";
/// The header the session token is in.
const TOKEN: &str = "x-amz-security-token";
/// The header the hash of the body is in, where the service asks for it.
const CONTENT: &str = "x-amz-content-sha256";

/// How a service reads a request before it checks the signature. Each
/// service follows one of two sets, [`STANDARD`](Self::STANDARD) and
/// [`S3`](Self::S3), and a service that is documented otherwise is signed
/// with the fields set as its documentation says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rules {
    /// Whether the path is signed with its dots resolved, or as it is.
    pub path: PathForm,
    /// How many times each segment of the path is escaped.
    pub escaping: Escaping,
    /// Whether the hash of the body is sent as well as signed.
    pub payload: Payload,
    /// Whether the session token of temporary credentials is signed with
    /// the rest, or added after.
    pub session: TokenPlace,
}

impl Rules {
    /// What every service but S3 reads.
    pub const STANDARD: Self = Self {
        path: PathForm::Normalized,
        escaping: Escaping::Twice,
        payload: Payload::Signed,
        session: TokenPlace::Signed,
    };

    /// What S3 reads.
    pub const S3: Self = Self {
        path: PathForm::AsWritten,
        escaping: Escaping::Once,
        payload: Payload::Sent,
        session: TokenPlace::Signed,
    };
}

impl Default for Rules {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// How the path is signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathForm {
    /// With its `.` and `..` segments resolved and its empty ones dropped,
    /// as a server resolves them.
    Normalized,
    /// As it is written, as S3 signs a key, which can hold any of them.
    ///
    /// A client that reads a URL as browsers do, `reqwest` and `fetch`
    /// among them, resolves the dots before it sends, so a path signed so
    /// is written without them.
    AsWritten,
}

/// How many times each segment of the path is escaped after it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Escaping {
    /// Once, as S3 escapes it.
    Once,
    /// Twice, as every other service does: its escapes escaped again.
    Twice,
}

/// Where the hash of the body goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Payload {
    /// Into the signature alone.
    Signed,
    /// Into the signature, and into `X-Amz-Content-Sha256`, signed with the
    /// rest, which S3 requires.
    Sent,
}

/// Where a session token goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenPlace {
    /// Into `X-Amz-Security-Token`, signed with the rest.
    Signed,
    /// Into `X-Amz-Security-Token` after the signature is made, as a few
    /// services ask.
    Added,
}

/// What signs requests to one service in one region.
///
/// It reads no clock: the time a request is signed at is handed to it, so a
/// test signs at a time of its choosing and a host reads its own clock.
/// Its `Debug` shows no credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signer {
    keys: Credentials,
    region: String,
    service: String,
    rules: Rules,
}

impl Signer {
    /// What signs requests to `service` in `region` with `credentials`,
    /// under the [`Rules::STANDARD`].
    ///
    /// `service` is the name the service signs with, which is not always
    /// the first label of its host: SES is reached at `email` and signs as
    /// `ses`.
    ///
    /// # Errors
    ///
    /// [`Error::Name`] when the region or the service is not named as AWS
    /// names one.
    pub fn new(credentials: Credentials, region: &str, service: &str) -> Result<Self, Error> {
        Ok(Self {
            keys: credentials,
            region: named(region)?.to_owned(),
            service: named(service)?.to_owned(),
            rules: Rules::STANDARD,
        })
    }

    /// The same signer, under `rules`.
    #[must_use]
    pub const fn with_rules(mut self, rules: Rules) -> Self {
        self.rules = rules;
        self
    }

    /// The region it signs for.
    #[must_use]
    pub fn region(&self) -> &str {
        &self.region
    }

    /// The service it signs for.
    #[must_use]
    pub fn service(&self) -> &str {
        &self.service
    }

    /// The rules it signs under.
    #[must_use]
    pub const fn rules(&self) -> Rules {
        self.rules
    }

    /// `request`, signed at `now`.
    ///
    /// It carries the time in `X-Amz-Date`, the session token in
    /// `X-Amz-Security-Token` where there is one, the hash of its body in
    /// `X-Amz-Content-Sha256` where the rules say so, and the signature in
    /// `Authorization`, each in place of any it had. Every other header it
    /// has is signed as it is, but for the few that something on the way may
    /// change. The host is the URL's, unless the request names its own.
    ///
    /// The key's id, the token and the signature are secrets of the headers,
    /// so the request shows none of them.
    ///
    /// # Errors
    ///
    /// [`Error::Url`] when the request's URL is not one of a host over HTTP
    /// or HTTPS.
    pub fn sign(&self, request: Request, now: Timestamp) -> Result<Request, Error> {
        let signature = self.signature(&request, now)?;
        let mut request = request.replacing("X-Amz-Date", SecretText::plain(&signature.date));
        if self.rules.payload == Payload::Sent {
            let hash = SecretText::plain(&signature.payload);
            request = request.replacing("X-Amz-Content-Sha256", hash);
        }
        if let Some(token) = &self.keys.session_token {
            let token = SecretText::secret(token.clone());
            request = request.replacing("X-Amz-Security-Token", token);
        }
        Ok(request.replacing("Authorization", signature.authorization()))
    }

    /// The signature `request` has at `now`, with each step it is made
    /// from: for a caller that sends the signature another way, and for one
    /// that finds out why AWS answers that a signature does not match.
    ///
    /// # Errors
    ///
    /// As [`sign`](Self::sign).
    pub fn signature(&self, request: &Request, now: Timestamp) -> Result<Signature, Error> {
        let url = request.url.expose();
        let target = target(&url)?;
        let date = now.strftime("%Y%m%dT%H%M%SZ").to_string();
        let day = date.get(..8).unwrap_or_default();
        let payload = base16ct::lower::encode_string(&Sha256::digest(&request.body));

        let mut headers: Vec<(String, Zeroizing<String>)> = Vec::new();
        for (name, value) in &request.headers {
            let name = name.to_ascii_lowercase();
            let own = [DATE, TOKEN, CONTENT].contains(&name.as_str());
            if !own && !UNSIGNED.contains(&name.as_str()) {
                headers.push((name, Zeroizing::new(canonical::value(&value.expose()))));
            }
        }
        if !headers.iter().any(|(name, _)| name == "host") {
            headers.push(("host".to_owned(), Zeroizing::new(target.host)));
        }
        headers.push((DATE.to_owned(), Zeroizing::new(date.clone())));
        if self.rules.payload == Payload::Sent {
            headers.push((CONTENT.to_owned(), Zeroizing::new(payload.clone())));
        }
        if let Some(token) = &self.keys.session_token
            && self.rules.session == TokenPlace::Signed
        {
            let token = Zeroizing::new(canonical::value(token.expose()));
            headers.push((TOKEN.to_owned(), token));
        }
        // Stable, so the values of a header sent more than once keep their
        // order, which is signed.
        headers.sort_by(|(one, _), (other, _)| one.cmp(other));

        let path = canonical::path(
            target.path,
            self.rules.path == PathForm::Normalized,
            self.rules.escaping == Escaping::Twice,
        );
        let mut canonical = format!(
            "{}\n{path}\n{}\n",
            request.method.as_str(),
            canonical::query(target.query)
        );
        let mut names: Vec<&str> = Vec::new();
        for (name, value) in &headers {
            if names.last() == Some(&name.as_str()) {
                canonical.push(',');
            } else {
                if !names.is_empty() {
                    canonical.push('\n');
                }
                canonical.extend([name.as_str(), ":"]);
                names.push(name);
            }
            canonical.push_str(value);
        }
        let signed_headers = names.join(";");
        canonical.extend(["\n\n", &signed_headers, "\n", &payload]);

        let scope = format!("{day}/{}/{}/aws4_request", self.region, self.service);
        let hashed = base16ct::lower::encode_string(&Sha256::digest(&canonical));
        let string_to_sign = format!("{ALGORITHM}\n{date}\n{scope}\n{hashed}");
        let key = signing_key(
            self.keys.secret_access_key.expose(),
            day,
            &self.region,
            &self.service,
        );
        let signature = base16ct::lower::encode_string(&hmac(&key, &string_to_sign));
        Ok(Signature {
            access_key_id: self.keys.access_key_id.clone(),
            date,
            payload,
            canonical_request: Secret::new(canonical),
            string_to_sign,
            scope,
            signed_headers,
            value: Secret::new(signature),
        })
    }
}

/// A request's signature, with each step it is made from.
///
/// The canonical request holds the session token where it is signed, and
/// the signature lets the request it signs be sent again for a few minutes,
/// so both are secrets. Its `Debug` shows neither, nor the key's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    access_key_id: Secret<String>,
    date: String,
    payload: String,
    canonical_request: Secret<String>,
    string_to_sign: String,
    scope: String,
    signed_headers: String,
    value: Secret<String>,
}

impl Signature {
    /// The time it was made at, as `X-Amz-Date` writes it.
    #[must_use]
    pub fn date(&self) -> &str {
        &self.date
    }

    /// The hash of the body, as `X-Amz-Content-Sha256` writes it.
    #[must_use]
    pub fn payload_hash(&self) -> &str {
        &self.payload
    }

    /// The request as AWS writes it again before it checks the signature.
    /// Where AWS answers that a signature does not match, it quotes the one
    /// it wrote, and the two differ where the request was sent otherwise
    /// than it was signed.
    #[must_use]
    pub const fn canonical_request(&self) -> &Secret<String> {
        &self.canonical_request
    }

    /// What the signature is the HMAC of.
    #[must_use]
    pub fn string_to_sign(&self) -> &str {
        &self.string_to_sign
    }

    /// The day, the region and the service the key is derived for, as the
    /// credential names them: `20150830/us-east-1/iam/aws4_request`.
    #[must_use]
    pub fn scope(&self) -> &str {
        &self.scope
    }

    /// The names of the signed headers, in lower case and in order, with
    /// `;` between them.
    #[must_use]
    pub fn signed_headers(&self) -> &str {
        &self.signed_headers
    }

    /// The signature itself, in lower-case hexadecimal.
    #[must_use]
    pub const fn value(&self) -> &Secret<String> {
        &self.value
    }

    /// The value of the `Authorization` header that carries it, with the
    /// key's id and the signature as its secrets.
    #[must_use]
    pub fn authorization(&self) -> SecretText {
        SecretText::plain(format!("{ALGORITHM} Credential="))
            .then_secret(self.access_key_id.clone())
            .then(format!(
                "/{}, SignedHeaders={}, Signature=",
                self.scope, self.signed_headers
            ))
            .then_secret(self.value.clone())
    }
}

/// The HMAC-SHA256 of `message` under `key`.
fn hmac(key: &[u8], message: &str) -> Zeroizing<Vec<u8>> {
    // A key of any length is one, so there is no error to give.
    let mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key)
        .map(|mac| mac.chain_update(message).finalize().into_bytes().to_vec());
    Zeroizing::new(mac.unwrap_or_default())
}

/// The key a day's requests to `service` in `region` are signed with,
/// derived from `secret`. It signs any request of that day there, so it is
/// overwritten once it has signed.
fn signing_key(secret: &str, day: &str, region: &str, service: &str) -> Zeroizing<Vec<u8>> {
    let mut key = Zeroizing::new(format!("AWS4{secret}").into_bytes());
    for part in [day, region, service, "aws4_request"] {
        key = hmac(&key, part);
    }
    key
}

#[cfg(test)]
mod tests;
