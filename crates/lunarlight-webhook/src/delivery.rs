//! What a delivery carries, read by its vendor's scheme and not yet believed.

use std::collections::BTreeSet;

use jiff::Timestamp;
use lunarlight_crypto::SharedKey;
use lunarlight_encoding::{decode_base64, decode_hex};
use lunarlight_http::form::{Form, Limits};
use lunarlight_http::{Authorization, Headers};
use lunarlight_json::Kind;
use lunarlight_json::strict::{Mark, ReadError, unique_bounded};
use lunarlight_secret::Secret;
use serde_json::Value;

use crate::key::Key;
use crate::refused::VerifyError;
use crate::scheme::{
    Carried, Encoding, KeyForm, MOST_SIGNATURES, Part, Scheme, Unit, names_a_signature,
};

/// The header credentials are in.
pub(crate) const AUTHORIZATION: &str = "authorization";

/// The query parameter that holds the hash of a body that is no form.
const BODY_HASH: &str = "bodySHA256";

/// What `HubSpot` decodes in the query before it signs it, and nothing else.
const DECODED: [(&str, &str); 12] = [
    ("%3A", ":"),
    ("%2F", "/"),
    ("%3F", "?"),
    ("%40", "@"),
    ("%21", "!"),
    ("%24", "$"),
    ("%27", "'"),
    ("%28", "("),
    ("%29", ")"),
    ("%2A", "*"),
    ("%2C", ","),
    ("%3B", ";"),
];

/// How a delivery was sent, for the vendors whose signature covers it.
///
/// The scheme, the host and the path are the ones the vendor was given, and
/// not put together from the request: behind a proxy the two differ, and a
/// `Host` header is written by whoever sends the request. The query is the
/// request's own, as it came, because a vendor may add to it.
///
/// It has no `Debug`, because a webhook's URL often has a secret in it.
#[derive(Clone, Copy)]
pub struct Sent<'a> {
    method: &'a str,
    url: &'a str,
}

impl<'a> Sent<'a> {
    /// A delivery sent with `method`, in capitals, to `url`.
    #[must_use]
    pub const fn new(method: &'a str, url: &'a str) -> Self {
        Self { method, url }
    }
}

/// A delivery, as it was received.
pub(crate) struct Delivery<'a> {
    pub(crate) sent: Option<Sent<'a>>,
    pub(crate) headers: &'a Headers,
    pub(crate) body: &'a [u8],
}

/// What a delivery claims.
pub(crate) struct Claim {
    /// The signatures, or the tokens, any one of which is enough.
    pub(crate) signatures: Vec<Vec<u8>>,
    pub(crate) at: Option<Timestamp>,
    pub(crate) id: Option<String>,
    /// The time as it was written, which is what was signed.
    time: String,
}

/// The one value of the header `name`.
pub(crate) fn one(headers: &Headers, name: &str) -> Result<String, VerifyError> {
    let what = || name.to_owned();
    let mut values = headers.all(name);
    let value = values
        .next()
        .ok_or_else(|| VerifyError::Missing { what: what() })?;
    match values.next() {
        None => Ok(value.expose().to_string()),
        Some(_) => Err(VerifyError::Repeated { what: what() }),
    }
}

impl Delivery<'_> {
    /// What the delivery claims under `scheme`.
    pub(crate) fn claim(&self, scheme: &Scheme<'_>) -> Result<Claim, VerifyError> {
        let (header, text) = self.carried(&scheme.carried)?;
        let malformed = |what: &str| VerifyError::Malformed {
            what: what.to_owned(),
        };
        let (stamp, signatures) = split(&scheme.carried, &text).ok_or_else(|| malformed(header))?;
        // More than the caller's senders would send is refused before any
        // is decoded or tried.
        if scheme
            .most_signatures
            .is_some_and(|most| signatures.len() > most)
        {
            return Err(malformed(header));
        }
        let signatures: Vec<Vec<u8>> = signatures
            .into_iter()
            .take(MOST_SIGNATURES)
            .filter_map(|written| decoded(scheme.encoding, written))
            .filter(|signature| !signature.is_empty())
            .collect();
        if signatures.is_empty() {
            return Err(malformed(header));
        }
        let (time, at) = match scheme.time {
            None => (String::new(), None),
            Some(time) => {
                let (from, written) = match time.header {
                    Some(name) => (name, one(self.headers, name)?),
                    None => (header, stamp.to_owned()),
                };
                let at = instant(&written, time.unit).ok_or_else(|| malformed(from))?;
                (written, Some(at))
            }
        };
        let id = match scheme.id {
            None => None,
            // The id is signed with a full stop after it. One that holds a
            // full stop itself could be cut in two places, and the same
            // signature would then cover another time and body.
            Some(name) => Some(
                Some(one(self.headers, name)?)
                    .filter(|id| !id.is_empty() && !id.contains('.'))
                    .ok_or_else(|| malformed(name))?,
            ),
        };
        Ok(Claim {
            signatures,
            at,
            id,
            time,
        })
    }

    /// The text the proof is in, and the name of where that is.
    fn carried<'c>(&self, carried: &Carried<'c>) -> Result<(&'c str, String), VerifyError> {
        match *carried {
            Carried::Whole { header, .. }
            | Carried::Labelled { header, .. }
            | Carried::Stamped { header, .. }
            | Carried::Paired { header } => Ok((header, one(self.headers, header)?)),
            Carried::Either { header, or, .. } => {
                let carried = [header, or]
                    .into_iter()
                    .find(|name| self.headers.all(name).next().is_some())
                    .ok_or_else(|| VerifyError::Missing {
                        what: format!("{header} or {or}"),
                    })?;
                Ok((carried, one(self.headers, carried)?))
            }
            Carried::Several { header, .. } => {
                let copies: Vec<String> = self
                    .headers
                    .all(header)
                    .map(|value| value.expose().to_string())
                    .collect();
                if copies.is_empty() {
                    return Err(VerifyError::Missing {
                        what: header.to_owned(),
                    });
                }
                Ok((header, copies.join(",")))
            }
            Carried::AuthScheme { name } => {
                let written = one(self.headers, AUTHORIZATION)?;
                let token = Authorization::parse(&written)
                    .filter(|credentials| credentials.is(name))
                    .and_then(|credentials| {
                        credentials.token68().map(|token| token.expose().clone())
                    })
                    .ok_or_else(|| VerifyError::Malformed {
                        what: AUTHORIZATION.to_owned(),
                    })?;
                Ok((AUTHORIZATION, token))
            }
            // A body that names a key twice says two things to two readers.
            Carried::Field(field) => match unique_bounded::<Value>(self.body, Mark::Refused) {
                Err(ReadError::Json(error)) if error.reason() == Kind::Repeated => {
                    Err(VerifyError::Malformed {
                        what: field.to_owned(),
                    })
                }
                read => read
                    .ok()
                    .as_ref()
                    .and_then(|body| body.get(field)?.as_str())
                    .map(|value| (field, value.to_owned()))
                    .ok_or_else(|| VerifyError::Missing {
                        what: field.to_owned(),
                    }),
            },
        }
    }

    /// Whether the scheme's signature covers what this delivery does not say.
    pub(crate) fn unaddressed(&self, scheme: &Scheme<'_>) -> bool {
        self.sent.is_none() && Covered::addressed(scheme)
    }

    /// Whether the address names another body than the one that came.
    pub(crate) fn another_body(&self, scheme: &Scheme<'_>) -> bool {
        scheme.content.contains(&Part::Fields)
            && self.body_hash().is_some_and(|hash| {
                let body = lunarlight_crypto::Digest::of(self.body).hex();
                !hash.eq_ignore_ascii_case(&body)
            })
    }

    fn body_hash(&self) -> Option<String> {
        body_hash(self.sent)
    }

    /// The bytes that were signed, if `key` signed them. Nothing where the
    /// signature covers the id of a key that has none.
    pub(crate) fn content(&self, scheme: &Scheme<'_>, claim: &Claim, key: &Key) -> Option<Vec<u8>> {
        let covered = Covered {
            sent: self.sent,
            body: self.body,
            time: &claim.time,
            id: claim.id.as_deref(),
            key: key.id.as_deref(),
        };
        covered.content(scheme)
    }
}

/// What a scheme may sign of a delivery, received or sent.
#[derive(Clone, Copy)]
pub(crate) struct Covered<'a> {
    pub(crate) sent: Option<Sent<'a>>,
    pub(crate) body: &'a [u8],
    /// The time as it is written.
    pub(crate) time: &'a str,
    pub(crate) id: Option<&'a str>,
    /// The id of the key.
    pub(crate) key: Option<&'a str>,
}

impl Covered<'_> {
    /// Whether `scheme` signs the address a delivery is sent to.
    pub(crate) fn addressed(scheme: &Scheme<'_>) -> bool {
        scheme
            .content
            .iter()
            .any(|part| matches!(part, Part::Method | Part::Url | Part::DecodedUrl))
    }

    /// The bytes `scheme` signs. Nothing where it signs an id, or the id
    /// of a key, that is not there.
    pub(crate) fn content(&self, scheme: &Scheme<'_>) -> Option<Vec<u8>> {
        let (method, url) = self.sent.map_or(("", ""), |sent| (sent.method, sent.url));
        let mut content = Vec::with_capacity(self.body.len());
        for part in scheme.content {
            match part {
                Part::Text(text) => content.extend_from_slice(text.as_bytes()),
                Part::Body => content.extend_from_slice(self.body),
                Part::Time => content.extend_from_slice(self.time.as_bytes()),
                Part::Id => content.extend_from_slice(self.id?.as_bytes()),
                Part::KeyId => content.extend_from_slice(self.key?.as_bytes()),
                Part::Method => content.extend_from_slice(method.as_bytes()),
                Part::Url => content.extend_from_slice(url.as_bytes()),
                Part::DecodedUrl => content.extend_from_slice(decoded_url(url).as_bytes()),
                Part::Fields if body_hash(self.sent).is_some() => {}
                Part::Fields => {
                    let form = whole(self.body);
                    // Each is inserted rather than collected: a set collected
                    // sorts the fields first, with a sort a module would carry
                    // for this alone, and the set orders them either way.
                    let mut fields = BTreeSet::new();
                    for (name, value) in form.fields() {
                        fields.insert((name, value.expose().as_str()));
                    }
                    for (name, value) in fields {
                        content.extend_from_slice(name.as_bytes());
                        content.extend_from_slice(value.as_bytes());
                    }
                }
            }
        }
        Some(content)
    }
}

/// The hash of the body the address names, for a body that is no form.
fn body_hash(sent: Option<Sent<'_>>) -> Option<String> {
    let (_, query) = sent?.url.split_once('?')?;
    whole(query.as_bytes())
        .all(BODY_HASH)
        .next()
        .map(|hash| hash.expose().clone())
}

/// Every field of the form `written`, as `http` reads one. Its limits are
/// those it cannot pass: each field is signed, and the whole of it is
/// already in hand, so a bound would refuse a delivery its vendor signed
/// and save nothing.
fn whole(written: &[u8]) -> Form {
    let limits = Limits::new().bytes(written.len()).fields(written.len());
    Form::read(written, limits).unwrap_or_default()
}

/// The time and the signatures in `text`, each as it is written. The time is
/// empty where `carried` has none.
fn split<'t, 'c>(carried: &Carried<'c>, text: &'t str) -> Option<(&'t str, Vec<&'t str>)> {
    match carried {
        Carried::Whole { prefix, .. } | Carried::Either { prefix, .. } => {
            Some(("", vec![text.strip_prefix(prefix)?]))
        }
        // The credentials were read where they were found.
        Carried::Field(_) | Carried::AuthScheme { .. } => Some(("", vec![text])),
        Carried::Several { prefix, .. } => Some((
            "",
            text.split(',')
                .filter_map(|entry| entry.trim().strip_prefix(prefix))
                .collect(),
        )),
        Carried::Labelled { label, .. } => Some((
            "",
            text.split(' ')
                .filter_map(|entry| entry.strip_prefix(label))
                .collect(),
        )),
        Carried::Paired { .. } => {
            let (time, signature) = text.split_once(';')?;
            Some((time, vec![signature]))
        }
        Carried::Stamped { label, .. } => {
            let label = *label;
            if !names_a_signature(label) {
                return None;
            }
            let entries = || {
                text.split(',')
                    .filter_map(|entry| entry.trim().split_once('='))
            };
            let named = |wanted: &'c str| {
                entries()
                    .filter(move |(name, _)| *name == wanted)
                    .map(|(_, value)| value)
            };
            let mut times = named("t");
            // Two times would let the one that is signed and the one that is
            // judged be different.
            match (times.next(), times.next()) {
                (Some(time), None) => Some((time, named(label).collect())),
                _ => None,
            }
        }
    }
}

/// The instant `written` counts to, in digits alone: a sign or a space is
/// read by some parsers and not by others.
fn instant(written: &str, unit: Unit) -> Option<Timestamp> {
    if !written.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let count = written.parse().ok()?;
    match unit {
        Unit::Seconds => Timestamp::from_second(count),
        Unit::Milliseconds => Timestamp::from_millisecond(count),
    }
    .ok()
}

fn decoded(encoding: Encoding, written: &str) -> Option<Vec<u8>> {
    match encoding {
        Encoding::Text => Some(written.as_bytes().to_vec()),
        Encoding::Hex => decode_hex(written),
        Encoding::Base64 => decode_base64(written),
    }
}

/// The key written as `form` says, where it is one and is not empty: anyone
/// can sign with an empty key. Its bytes stay a secret, whichever kind of
/// key they are.
pub(crate) fn key_bytes(form: &KeyForm<'_>, written: &str) -> Option<SharedKey> {
    let bytes = match form {
        KeyForm::Text => Some(written.as_bytes().to_vec()),
        KeyForm::Hex => decode_hex(written),
        KeyForm::Base64 { prefix } => {
            decode_base64(written.strip_prefix(prefix).unwrap_or(written))
        }
    }?;
    SharedKey::new(Secret::new(bytes)).ok()
}

/// `url` as `HubSpot` signs it: without its fragment, and with the characters
/// it lists decoded in the query.
fn decoded_url(url: &str) -> String {
    let url = url.split_once('#').map_or(url, |(url, _)| url);
    match url.split_once('?') {
        None => url.to_owned(),
        Some((path, query)) => {
            let query = DECODED
                .iter()
                .fold(query.to_owned(), |query, (written, meant)| {
                    query.replace(written, meant)
                });
            format!("{path}?{query}")
        }
    }
}
