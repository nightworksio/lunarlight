//! An activity delivered to an inbox, as a signed request, and what the
//! inbox's answer means.
//!
//! A delivery is signed as every server's inbox checks one: the `Signature`
//! header of the draft RFC 9421 came of, over the request's target, its
//! `Host`, its `Date`, its `Digest` and its `Content-Type`. An RSA key
//! names its algorithm `rsa-sha256`, which every server reads; any other
//! key names `hs2019`, which leaves the algorithm to what the inbox knows
//! of the key.
//!
//! The `Host` a signature covers is the authority of the request's URL, so
//! the request is sent without one and the client writes it from the URL,
//! as every client does.

use std::future::Future;
use std::time::Duration;

use jiff::fmt::rfc2822::DateTimePrinter;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, Curve, KeyKind, PrivateKey, Signer, SigningKey};
use lunarlight_http::{Method, Request, Response, status};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_signature::cavage::{self, AlgorithmName, Input, Refused};
use lunarlight_signature::digest::Hash;
use lunarlight_url::Url;

use crate::error::{Error, Kind};
use crate::id::{Ids, authority_of};
use crate::media::ACTIVITY_JSON;

/// The most bytes of an inbox's answer read: only its status and its
/// headers are used.
pub const MOST_ANSWER_BYTES: usize = 65_536;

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
        let url = Url::parse(request.url.expose().as_str()).map_err(|_| Kind::BadId)?;
        // A URL of a scheme that is not special may have an empty host,
        // which names no one to sign for.
        if url.host_str().is_none_or(str::is_empty) {
            return Err(Kind::BadId.into());
        }
        let (algorithm, name) = named(key.kind())?;
        let date = DateTimePrinter::new()
            .timestamp_to_rfc9110_string(&now)
            .map_err(|_| Refused::Malformed { field: "date" })?;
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
