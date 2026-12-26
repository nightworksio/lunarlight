//! AWS Signature Version 4, over any request.

use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use lunarlight_crypto::Digest;
use lunarlight_http::{Credential, Method, Request};
use lunarlight_secret::{Misdirected, Secret, SecretText};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::canonical::{self, encoded, target};
use crate::credentials::Credentials;
use crate::error::{self, Error, named};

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

/// The longest a presigned URL holds, in seconds: seven days, which is as
/// long as AWS honours one.
pub const MOST_EXPIRES: u32 = 604_800;

/// What the payload of a presigned request is signed as.
pub const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";

/// The name the signature is held by as a secret: the name AWS gives it
/// where it stands as a parameter of its own, in a presigned URL's query.
///
/// The signature lets the request it signs be sent again for a few minutes,
/// so it is a secret wherever it is written, in `Authorization` and in a
/// presigned URL, and is shown as `[REDACTED:X-Amz-Signature]`. A caller
/// that holds a request's secrets by their names, such as one that writes
/// a request down with each secret in its place, holds it by this one.
pub const SIGNATURE: &str = "X-Amz-Signature";

/// How long a presigned URL holds, and whether its body is signed.
///
/// A presigned URL is handed to someone who sends it without the keys, a
/// browser that uploads a file or a service that fetches one, so it is
/// signed for a time and then refused. S3 signs no body in one, because the
/// body is not known when the URL is made: [`Presign::unsigned_payload`]
/// says so. Every other service hashes the body, empty where there is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Presign {
    expires: u32,
    signed_payload: bool,
}

impl Presign {
    /// A URL that holds for `seconds`, with its body hashed.
    ///
    /// # Errors
    ///
    /// [`Error::Expires`] where `seconds` is 0 or more than
    /// [`MOST_EXPIRES`]: AWS refuses either.
    pub const fn new(seconds: u32) -> Result<Self, Error> {
        if seconds == 0 || seconds > MOST_EXPIRES {
            return Err(Error::Expires);
        }
        Ok(Self {
            expires: seconds,
            signed_payload: true,
        })
    }

    /// The same, with its payload signed as [`UNSIGNED_PAYLOAD`], as S3
    /// presigns a request.
    #[must_use]
    pub const fn unsigned_payload(mut self) -> Self {
        self.signed_payload = false;
        self
    }

    /// How many seconds the URL holds, as `X-Amz-Expires` writes it.
    #[must_use]
    pub const fn expires(self) -> u32 {
        self.expires
    }

    /// Whether the body's hash is signed, rather than [`UNSIGNED_PAYLOAD`].
    #[must_use]
    pub const fn signs_payload(self) -> bool {
        self.signed_payload
    }
}

/// How a signature is carried: in the headers, or in the URL's query.
#[derive(Debug, Clone, Copy)]
enum Carried {
    Headers,
    Query(Presign),
}

/// Whether a request is signed with the keys, or written with every
/// credential left empty, for a preview that no client sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keys {
    /// Signed with the keys, each credential written as it is.
    Used,
    /// Signed with none: the key's id, the token and the signature each
    /// written empty.
    Emptied,
}

/// What signs requests to one service in one region.
///
/// It reads no clock: the time a request is signed at is handed to it, so a
/// test signs at a time of its choosing and a host reads its own clock.
/// Its `Debug` shows no credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signer {
    keys: Credentials,
    /// The session token, as `X-Amz-Security-Token` carries it.
    token: Option<Credential>,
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
    /// names one, and [`Error::Credentials`] when the access key's id or the
    /// session token is not one a header carries as it is, as `http`'s
    /// [`Credential`] checks one: the id is written into `Authorization`
    /// and the token into `X-Amz-Security-Token`, where a line end would end
    /// the header and write another.
    pub fn new(credentials: Credentials, region: &str, service: &str) -> Result<Self, Error> {
        let carried = |secret: &Secret<String>| {
            Credential::new(secret.clone()).map_err(|_| Error::Credentials)
        };
        carried(&credentials.access_key_id)?;
        let token = credentials
            .session_token
            .as_ref()
            .map(carried)
            .transpose()?;
        Ok(Self {
            keys: credentials,
            token,
            region: error::region(region)?.to_owned(),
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
    /// A key bound to hosts signs for those hosts alone: what is bound is
    /// the key, so a request to another host is refused here, when it is
    /// signed. The signature carries no binding: it is not the key, and
    /// the host it is for is among what it signs. The key's id and the
    /// session token travel in their headers as the secrets they are, each
    /// bound as it was, so the signed request is held to their hosts as
    /// any request that carries a bound secret is.
    ///
    /// # Errors
    ///
    /// [`Error::Url`] when the request's URL is not one of a host over HTTP
    /// or HTTPS, or is one a client would not send as it is written: with a
    /// tab or a newline, a space or a control at an end, or its host after
    /// anything but `//`, and [`Error::Misdirected`] when the key, its id
    /// or the session token is bound to hosts and the URL's is not one of
    /// them, as [`misdirected`](Self::misdirected) tells it.
    pub fn sign(&self, request: Request, now: Timestamp) -> Result<Request, Error> {
        self.signed(request, now, Keys::Used)
    }

    /// `request`, signed at `now` as [`sign`](Self::sign) signs it, with
    /// the keys as `keys` says.
    fn signed(&self, request: Request, now: Timestamp, keys: Keys) -> Result<Request, Error> {
        let signature = self.made(&request, now, Carried::Headers, keys)?;
        let mut request = request.replacing("X-Amz-Date", SecretText::plain(&signature.date));
        if self.rules.payload == Payload::Sent {
            let hash = SecretText::plain(&signature.payload);
            request = request.replacing("X-Amz-Content-Sha256", hash);
        }
        let token = match keys {
            Keys::Used => self.token.as_ref().map(Credential::value),
            // Where the credentials are temporary, a preview writes the
            // header with nothing in it.
            Keys::Emptied => self
                .keys
                .session_token
                .as_ref()
                .map(|_| SecretText::default()),
        };
        if let Some(token) = token {
            request = request.replacing("X-Amz-Security-Token", token);
        }
        Ok(request.replacing("Authorization", signature.authorization()))
    }

    /// The secret of the credentials that may not go where `request` does,
    /// by its name, and the host, or nothing where each of them may: the
    /// secret access key first, then its id, then the session token.
    ///
    /// It is what [`Error::Misdirected`] is refused for, told in full. The
    /// request is read as every request that carries a bound secret is, by
    /// [`Request::misdirected`], so a signer and a client read the same
    /// host in a URL.
    #[must_use]
    pub fn misdirected(&self, request: &Request) -> Option<Misdirected> {
        let keys = [&self.keys.secret_access_key, &self.keys.access_key_id];
        let keys = keys.into_iter().chain(self.keys.session_token.as_ref());
        let held = Request {
            carries: keys.filter_map(Secret::carried).collect(),
            ..Request::new(Method::Get, request.url.clone())
        };
        held.misdirected()
    }

    /// The signature `request` has at `now`, with each step it is made
    /// from: for a caller that sends the signature another way, and for one
    /// that finds out why AWS answers that a signature does not match.
    ///
    /// # Errors
    ///
    /// As [`sign`](Self::sign).
    pub fn signature(&self, request: &Request, now: Timestamp) -> Result<Signature, Error> {
        self.made(request, now, Carried::Headers, Keys::Used)
    }

    /// `request`'s URL, presigned at `now`: a URL anyone who holds it can
    /// send the request to until it expires, with no keys.
    ///
    /// The signature and what it is made with are parameters of the query,
    /// after any the URL has: `X-Amz-Algorithm`, `X-Amz-Credential`,
    /// `X-Amz-Date`, `X-Amz-Expires`, `X-Amz-Security-Token` where there is
    /// a token, `X-Amz-SignedHeaders`, and `X-Amz-Signature` last. The
    /// request's headers are signed as [`sign`](Self::sign) signs them, so
    /// the one who sends the URL sends each of them as it is; `Host` alone
    /// is usual. A session token that the rules add after the signature is
    /// in the URL and not signed.
    ///
    /// The URL is a credential until it expires, so the key's id, the token
    /// and the signature are its secrets, and the request shows none of
    /// them. The rest of the request is as it was.
    ///
    /// A key bound to hosts presigns a URL of those hosts alone. The URL
    /// that is made is free to hand on: it is meant for whoever is given
    /// it, so its secrets carry no binding, and the host it is good for is
    /// the one it was signed for.
    ///
    /// # Errors
    ///
    /// [`Error::Url`] when the request's URL is not one of a host over HTTP
    /// or HTTPS, is one a client would not send as it is written, as
    /// [`sign`](Self::sign) refuses one, or has a fragment, after which no
    /// query can be added, and [`Error::Misdirected`] as
    /// [`sign`](Self::sign) refuses one.
    pub fn presign(
        &self,
        request: Request,
        now: Timestamp,
        presign: Presign,
    ) -> Result<Request, Error> {
        self.presigned(request, now, presign, Keys::Used)
    }

    /// `request`'s URL, presigned at `now` as [`presign`](Self::presign)
    /// presigns it, with the keys as `keys` says.
    fn presigned(
        &self,
        request: Request,
        now: Timestamp,
        presign: Presign,
        keys: Keys,
    ) -> Result<Request, Error> {
        let signature = self.made(&request, now, Carried::Query(presign), keys)?;
        let url = request.url.expose();
        let separator = match url.find('?') {
            None => "?",
            Some(_) if url.ends_with(['?', '&']) => "",
            Some(_) => "&",
        };
        let token = self.keys.session_token.as_ref();
        let mut query = request
            .url
            .clone()
            .and(separator)
            .and(format!("X-Amz-Algorithm={ALGORITHM}&X-Amz-Credential="))
            .and_secret(Secret::new(encoded(
                self.keys.access_key_id.expose().as_bytes(),
            )))
            .and(format!(
                "{}&X-Amz-Date={}&X-Amz-Expires={}",
                encoded(format!("/{}", signature.scope).as_bytes()),
                signature.date,
                presign.expires
            ));
        if let Some(token) = token.filter(|_| self.rules.session == TokenPlace::Signed) {
            query = query
                .and("&X-Amz-Security-Token=")
                .and_secret(Secret::new(encoded(token.expose().as_bytes())));
        }
        query = query
            .and(format!(
                "&X-Amz-SignedHeaders={}&X-Amz-Signature=",
                encoded(signature.signed_headers.as_bytes())
            ))
            .and_secret(signature.value.clone());
        if let Some(token) = token.filter(|_| self.rules.session == TokenPlace::Added) {
            query = query
                .and("&X-Amz-Security-Token=")
                .and_secret(Secret::new(encoded(token.expose().as_bytes())));
        }
        drop(url);
        let mut request = request;
        request.url = query;
        Ok(request)
    }

    /// The signature `request`'s URL has, presigned at `now`, with each step
    /// it is made from, as [`presign`](Self::presign) makes it.
    ///
    /// # Errors
    ///
    /// As [`presign`](Self::presign).
    pub fn presigned_signature(
        &self,
        request: &Request,
        now: Timestamp,
        presign: Presign,
    ) -> Result<Signature, Error> {
        self.made(request, now, Carried::Query(presign), Keys::Used)
    }

    /// The signature of `request` at `now`, carried as `carried` says, and
    /// made with the keys or left empty as `keys` says.
    fn made(
        &self,
        request: &Request,
        now: Timestamp,
        carried: Carried,
        keys: Keys,
    ) -> Result<Signature, Error> {
        let url = request.url.expose();
        let target = target(&url)?;
        // The key is what is bound, so it signs nothing for a host it may
        // not go to: no signature, and no presigned URL, is made for one.
        if self.misdirected(request).is_some() {
            return Err(Error::Misdirected);
        }
        let presign = match carried {
            Carried::Headers => None,
            Carried::Query(_) if url.contains('#') => return Err(Error::Url),
            Carried::Query(presign) => Some(presign),
        };
        let date = dated(now);
        let day = day_of(&date);
        let payload = match presign {
            Some(presign) if !presign.signed_payload => UNSIGNED_PAYLOAD.to_owned(),
            _ => Digest::of(&request.body).hex(),
        };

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
        // A presigned request carries its date, its token and its hash in the
        // query, and none of them in its headers.
        if presign.is_none() {
            headers.push((DATE.to_owned(), Zeroizing::new(date.clone())));
        }
        if presign.is_none() && self.rules.payload == Payload::Sent {
            headers.push((CONTENT.to_owned(), Zeroizing::new(payload.clone())));
        }
        if let Some(token) = &self.keys.session_token
            && self.rules.session == TokenPlace::Signed
            && presign.is_none()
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
        let scope = self.scope(day);
        let mut names: Vec<&str> = headers.iter().map(|(name, _)| name.as_str()).collect();
        names.dedup();
        let signed_headers = names.join(";");
        let query = match presign {
            None => canonical::query(target.query),
            Some(presign) => {
                let query = Zeroizing::new(self.presigned_query(
                    target.query,
                    &scope,
                    &date,
                    presign,
                    &signed_headers,
                ));
                canonical::query(&query)
            }
        };
        let mut canonical = format!("{}\n{path}\n{query}\n", request.method.as_str());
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
        canonical.extend(["\n\n", &signed_headers, "\n", &payload]);

        let hashed = Digest::of(&canonical).hex();
        let string_to_sign = format!("{ALGORITHM}\n{date}\n{scope}\n{hashed}");
        let signature = match keys {
            Keys::Used => {
                let secret = self.keys.secret_access_key.expose();
                let key = signing_key(secret, day, &self.region, &self.service);
                lunarlight_encoding::encode_hex(&hmac(&key, &string_to_sign))
            }
            // A preview is signed with no key, and its signature is empty.
            Keys::Emptied => String::new(),
        };
        Ok(Signature {
            access_key_id: self.keys.access_key_id.clone(),
            date,
            payload,
            canonical_request: Secret::new(canonical),
            string_to_sign,
            scope,
            signed_headers,
            value: Secret::named(SIGNATURE, signature),
        })
    }
}

impl Signer {
    /// What a key derived on `day` signs for, as a credential names it.
    fn scope(&self, day: &str) -> String {
        format!("{day}/{}/{}/aws4_request", self.region, self.service)
    }

    /// The query `raw` with the parameters a presigned URL is signed with
    /// after it, each written as AWS writes it, for the canonical query to
    /// sort with the rest. The session token is among them where the rules
    /// sign it.
    fn presigned_query(
        &self,
        raw: &str,
        scope: &str,
        date: &str,
        presign: Presign,
        signed_headers: &str,
    ) -> String {
        let credential = Zeroizing::new(format!("{}/{scope}", self.keys.access_key_id.expose()));
        let mut query = format!(
            "{raw}&X-Amz-Algorithm={ALGORITHM}&X-Amz-Credential={}&X-Amz-Date={date}&X-Amz-Expires={}&X-Amz-SignedHeaders={}",
            encoded(credential.as_bytes()),
            presign.expires,
            encoded(signed_headers.as_bytes()),
        );
        if let Some(token) = &self.keys.session_token
            && self.rules.session == TokenPlace::Signed
        {
            query.extend([
                "&X-Amz-Security-Token=",
                &encoded(token.expose().as_bytes()),
            ]);
        }
        query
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

    /// The signature itself, in lower-case hexadecimal, a secret named
    /// [`SIGNATURE`].
    #[must_use]
    pub const fn value(&self) -> &Secret<String> {
        &self.value
    }

    /// The value of the `Authorization` header that carries it, with the
    /// key's id and the signature as its secrets.
    #[must_use]
    pub fn authorization(&self) -> SecretText {
        SecretText::plain(format!("{ALGORITHM} Credential="))
            .and_secret(self.access_key_id.clone())
            .and(format!(
                "/{}, SignedHeaders={}, Signature=",
                self.scope, self.signed_headers
            ))
            .and_secret(self.value.clone())
    }
}

/// The time `now` as `X-Amz-Date` writes it.
fn dated(now: Timestamp) -> String {
    now.strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// The day of `date`, as [`dated`] writes one: what a key is derived for.
fn day_of(date: &str) -> &str {
    date.get(..8).unwrap_or_default()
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

mod policy;
mod preview;

pub use preview::{Preview, Unkeyed};

#[cfg(test)]
mod tests;
