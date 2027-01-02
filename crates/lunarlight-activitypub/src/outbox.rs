//! An activity delivered to an inbox, as a signed request, and what the
//! inbox's answer means.
//!
//! A delivery is signed in one of two ways, as the inbox it goes to reads
//! it. [`sign_message`] signs it by RFC 9421: a `Signature-Input` and a
//! `Signature` field under the label [`LABEL`], over its method, its
//! target URI, and its `Content-Digest` and its `Content-Type` where it has
//! a body, saying its key in `keyid` and when it was made in `created`.
//! [`sign`] signs it as every server's inbox checks one: the `Signature`
//! header of the draft RFC 9421 came of, over the request's target, its
//! `Host`, its `Date`, its `Digest` and its `Content-Type`. An inbox that
//! reads RFC 9421 alone refuses the draft's, and one that reads the draft
//! alone refuses RFC 9421's, so a sender that signs by RFC 9421 first
//! signs anew by the draft where the inbox refuses that one, and keeps
//! what each inbox's server took.
//!
//! Neither names the algorithm where the inbox knows it from the key: an
//! RFC 9421 signature has no `alg`, and a draft one names `hs2019`, but for
//! an RSA key's, which names `rsa-sha256`, which every server reads.
//!
//! The `Host` a draft signature covers is the authority of the request's
//! URL, so the request is sent without one and the client writes it from
//! the URL, as every client does.

use std::future::Future;
use std::time::Duration;

use jiff::fmt::rfc2822::DateTimePrinter;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, Curve, KeyKind, PrivateKey, Signer, SigningKey};
use lunarlight_http::{Method, Request, Response, status};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_signature::cavage::{self, AlgorithmName, CheckError, Input};
use lunarlight_signature::digest::{CONTENT_DIGEST, Hash};
use lunarlight_signature::message::{self, Component};
use lunarlight_url::Url;

use crate::error::{Error, Kind};
use crate::id::{Ids, authority_of};
use crate::media::ACTIVITY_JSON;

/// The most bytes of an inbox's answer read: only its status and its
/// headers are used.
pub const MOST_ANSWER_BYTES: usize = 65_536;

/// The label an RFC 9421 signature of a delivery travels under: the one
/// every server signs with, though an inbox reads any.
pub const LABEL: &str = "sig1";

/// The request delivering `activity`, an activity's JSON, to `inbox`,
/// saying it is sent by `agent`, still to be [signed](sign).
///
/// # Errors
///
/// [`Kind::BadId`] where `inbox` is no id `ids` take, so that nothing is
/// delivered to an inbox a follower's document could not have named.
pub fn delivery(inbox: &str, activity: &[u8], ids: Ids, agent: &str) -> Result<Request, Error> {
    ids.origin(inbox).ok_or(Kind::BadId)?;
    Ok(Request::new(Method::Post, SecretText::plain(inbox))
        .header("Content-Type", SecretText::plain(ACTIVITY_JSON))
        .identified(agent)
        .at_most(MOST_ANSWER_BYTES)
        .body(activity))
}

/// The URL `request` is sent to, where it names a host to sign for.
fn addressed(request: &Request) -> Result<Url, Error> {
    let url = Url::parse(request.url.expose().as_str()).map_err(|_| Kind::BadId)?;
    // A URL of a scheme that is not special may have an empty host, which
    // names no one to sign for.
    if url.host_str().is_none_or(str::is_empty) {
        return Err(Kind::BadId.into());
    }
    Ok(url)
}

/// The algorithm a key of `kind` signs with, and the name the header gives
/// it.
fn named(kind: KeyKind) -> Result<(Algorithm, AlgorithmName), Error> {
    match kind {
        KeyKind::Rsa => Ok((Algorithm::RsaPkcs1Sha256, AlgorithmName::RsaSha256)),
        KeyKind::Ed25519 => Ok((Algorithm::Ed25519, AlgorithmName::Hs2019)),
        KeyKind::Ec(Curve::P256) => Ok((Algorithm::EcdsaP256Sha256, AlgorithmName::Hs2019)),
        KeyKind::Ec(Curve::P384) => Ok((Algorithm::EcdsaP384Sha384, AlgorithmName::Hs2019)),
        _ => Err(Kind::Algorithm.into()),
    }
}

/// `request` signed by `key`, whose id is `key_id`, through `signer`, dated
/// the time `clock` tells: with its `Date`, with the `Digest` of its body
/// where it has one, and with its `Signature` over its target, its host,
/// its date, and its digest and its `Content-Type` where it has a body.
///
/// A `GET` is signed the same way, over its target, its host and its date,
/// as a server that answers only signed fetches asks.
///
/// # Errors
///
/// The request's URL names no host; the key is of a kind no delivery is
/// signed with; `key_id` cannot be written in the header; or the signer
/// refuses the key.
pub fn sign<'a>(
    request: Request,
    key_id: &'a str,
    signer: &'a impl Signer,
    key: &'a PrivateKey,
    clock: &'a impl Clock,
) -> impl Future<Output = Result<Request, Error>> + Send + 'a {
    let now = clock.now();
    async move {
        let url = addressed(&request)?;
        let (algorithm, name) = named(key.kind())?;
        let date = DateTimePrinter::new()
            .timestamp_to_rfc9110_string(&now)
            .map_err(|_| CheckError::Malformed { field: "date" })?;
        let mut request = request.replacing("Date", SecretText::plain(date));
        let mut covered = vec!["(request-target)", "host", "date"];
        if !request.body.is_empty() {
            let digest = cavage::digest::field(Hash::Sha256, &request.body);
            request = request.replacing("Digest", SecretText::plain(digest));
            covered.push("digest");
            if request.headers.get("content-type").is_some() {
                covered.push("content-type");
            }
        }
        let mut signing = request.headers.clone();
        signing.set("Host", SecretText::plain(authority_of(&url)));
        let target = url.expose_href().to_owned();
        let header = Input::new(key_id, covered)
            .with_algorithm(name)
            .sign(
                signer,
                algorithm,
                SigningKey::Private(key),
                &cavage::Request {
                    method: request.method.as_str(),
                    target: &target,
                    headers: &signing,
                },
            )
            .await?;
        let signature = SecretText::default().and_secret(Secret::new(header));
        Ok(request.replacing("Signature", signature))
    }
}

/// `request` signed by RFC 9421 with `key`, whose id is `key_id`, through
/// `signer`, made at the time `clock` tells: with the `Content-Digest` of
/// its body where it has one, and with its `Signature-Input` and its
/// `Signature` under [`LABEL`], over its method and its target URI, and
/// its digest and its `Content-Type` where it has a body, saying `keyid`
/// and `created`.
///
/// A `GET` is signed the same way, over its method and its target URI, as
/// a server that answers only signed fetches asks.
///
/// # Errors
///
/// The request's URL names no host; the key is of a kind no delivery is
/// signed with; `key_id` cannot be written in a field; or the signer
/// refuses the key.
pub fn sign_message<'a>(
    request: Request,
    key_id: &'a str,
    signer: &'a impl Signer,
    key: &'a PrivateKey,
    clock: &'a impl Clock,
) -> impl Future<Output = Result<Request, Error>> + Send + 'a {
    let now = clock.now();
    async move {
        let url = addressed(&request)?;
        let (algorithm, _) = named(key.kind())?;
        let mut request = request;
        let mut components = vec![Component::Method, Component::TargetUri];
        if !request.body.is_empty() {
            let digest = Hash::Sha256.field(&request.body);
            request = request.replacing("Content-Digest", SecretText::plain(digest));
            components.push(Component::field(CONTENT_DIGEST));
            if request.headers.get("content-type").is_some() {
                components.push(Component::field("content-type"));
            }
        }
        let input = message::Input::new(components)
            .with_created(now)
            .with_keyid(key_id);
        // A key id that cannot be written is found before anything is
        // signed, as the parameters are a line of the base.
        let target = url.expose_href().to_owned();
        let signature = input
            .sign(
                signer,
                algorithm,
                SigningKey::Private(key),
                &message::Message::Request(message::Request {
                    method: request.method.as_str(),
                    target: &target,
                    headers: &request.headers,
                }),
            )
            .await?;
        let [(_, covered), (_, proof)] = input.fields(LABEL, &signature)?;
        let proof = SecretText::default().and_secret(Secret::new(proof));
        Ok(request
            .replacing("Signature-Input", SecretText::plain(covered))
            .replacing("Signature", proof))
    }
}

/// What an inbox's answer to a delivery means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// It took the activity.
    Delivered,
    /// The inbox is gone for good: nothing will ever take an activity
    /// there, so its follower can be let go.
    Gone,
    /// It could not take the activity now: deliver it again later, after
    /// the wait it names where it names one.
    Later {
        /// The wait its `Retry-After` names.
        retry_after: Option<Duration>,
    },
    /// It refused the activity, and delivering it again changes nothing.
    Refused {
        /// The status it answered.
        status: u16,
    },
}

impl Outcome {
    /// Its name, in `snake_case`, the same in every language: `delivered`,
    /// `gone`, `later` or `refused`. A binding names its cases by it, so a
    /// new outcome is one it has no case for, and not one it reads as
    /// another.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Delivered => "delivered",
            Self::Gone => "gone",
            Self::Later { .. } => "later",
            Self::Refused { .. } => "refused",
        }
    }
}

/// What `response`, an inbox's answer to a delivery, means: a success is
/// delivered, `410` gone, a timeout, a rate limit or a server's fault to be
/// tried again, and any other status refused.
#[must_use]
pub fn outcome(response: &Response) -> Outcome {
    match response.status {
        _ if response.succeeded() => Outcome::Delivered,
        status::GONE => Outcome::Gone,
        408 | 425 | 429 | 500..=599 => Outcome::Later {
            retry_after: response.retry_after(),
        },
        status => Outcome::Refused { status },
    }
}

#[cfg(test)]
mod tests;
