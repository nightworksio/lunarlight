//! Verifying a delivery, described as JSON, with its body as bytes, and
//! accepting it once.
//!
//! ```text
//! { "vendor": "stripe",
//!   "headers": [["stripe-signature", "t=…,v1=…"]],
//!   "keys": [{ "secret": 0, "id": "2026" }],
//!   "now": "2026-01-01T00:00:00Z",
//!   "method": "POST", "url": "https://example.com/hook" }
//! ```
//!
//! Every credential a request names is a secret handle the call is handed,
//! named by its place among them, as the `secret` module says: a key is
//! `{ "secret": <place> }`, and a header's value is a text, plain or in
//! pieces, so a bearer token is `[{ "plain": "Bearer " }, { "secret": 0 }]`.
//!
//! `scheme` stands in place of `vendor` for a scheme of one's own:
//! `{ "kind": "body", "header", "prefix", "hash": "sha1" | "sha256",
//! "encoding": "hex" | "base64" }`, `{ "kind": "stamped", "header",
//! "label" }`, its signatures named `label`, or `v1` where it is left out,
//! or `{ "kind": "token", "header" }`. `tolerance` is how far, in whole
//! seconds, a signed time is accepted from `now` in place of the scheme's
//! own, from none to the crate's `MOST_TOLERANCE`, and `most_signatures`
//! the most signatures the delivery may carry, from one to the crate's
//! `MOST_SIGNATURES`; each may be left out. Each is a number, taken whole
//! with its fraction dropped, and one outside its bounds, however far, as
//! the nearer end, so every binding hands on what its caller was given. `method` and `url` are what the
//! delivery was sent to, for a vendor that signs them too. A pushed token
//! is described as `{ "headers", "jwks", "audience", "email", "issuers",
//! "now" }`, with the issuer's keys as it publishes them, and `issuers` the
//! names the issuer calls itself by, Google's where it is left out. An ID
//! token is checked by [`check_id_token`], and screened with no key by
//! [`screen_id_token`], and the token Microsoft's Bot Framework sends with
//! an activity by [`check_bot_framework`], in a build with
//! `webhook-id-token`.
//!
//! A [`Verified`] delivery is accepted once by [`Verified::once`], which
//! asks the host's store whether it has seen the delivery, through the
//! question loop:
//!
//! ```text
//! { "port": "seen", "call": "insert", "id": "stripe:…", "until": "2026-01-01T00:05:00Z" }
//! ```
//!
//! The store remembers `id` until `until`, an instant in RFC 3339, and
//! answers `{ "ok": true }` where the id is new, `{ "ok": false }` where it
//! held it already, and `{ "error": "<kind>" }`, such as `unkept`, where it
//! failed. Looking and remembering are one step, such as an insert that a
//! unique key refuses: with two, two copies that arrive together are both
//! new. [`Verified::release`] forgets a delivery whose handling failed:
//!
//! ```text
//! { "port": "seen", "call": "release", "id": "stripe:…" }
//! ```
//!
//! which the store answers `{ "ok": null }` once it forgets the id, one it
//! does not hold included, and `{ "error": "<kind>" }` where it failed.
//!
//! [`sign`] signs a delivery as its vendor would, in a build with
//! `webhook-sign`.
//!
//! A refusal that names what it is about, the header or the claim that is
//! missing, repeated, malformed or wrong, or what the store said where a
//! delivery could not be kept, carries it as `what` in its detail, from
//! which a package builds its own error; one for a time that is not
//! accepted carries which, as `timing`. A host whose issuer's
//! keys are a value of their own, read before they are used, checks them
//! with [`check_jwks`] where they are read.
//!
//! The engine takes the ports of `crypto`, and the bridge hands it the pure
//! implementation of them, which answers at once: each engine's future is
//! polled once, and is ready.

// A build without a part has none of its functions, so their names link
// to the list of what each feature carries.
#![cfg_attr(
    not(feature = "webhook-id-token"),
    doc = "",
    doc = "[`check_id_token`]: crate#the-surface",
    doc = "[`screen_id_token`]: crate#the-surface",
    doc = "[`check_bot_framework`]: crate#the-surface"
)]
#![cfg_attr(
    not(feature = "webhook-sign"),
    doc = "",
    doc = "[`sign`]: crate#the-surface"
)]

#[cfg(feature = "webhook-id-token")]
mod id_token;
mod rfc3339;
#[cfg(feature = "webhook-sign")]
mod sign;

#[cfg(feature = "webhook-id-token")]
pub use id_token::{
    IdToken, bot_framework_cloud, bot_framework_endorsement, check_bot_framework, check_id_token,
    is_token_algorithm, screen_id_token,
};
#[cfg(feature = "webhook-sign")]
pub use sign::{check_private_key, refused_to_sign, sign};

use std::cmp::Ordering;
use std::future::Future;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_crypto::JwkSet;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_webhook::{
    Encoding, Hash, Key, Keys, Refused, Scheme, Seen, SeenError, Sent, Timing, openid,
    vendors as catalogue, verify_sent,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, at_once, read, written};
use crate::given::never_null;
use crate::secret::{Secret, Written, text, whole};
use crate::task::{Desk, Step, suspended};

/// What every signature is checked with: the pure implementation of the
/// ports, taking an RSA key from the size every implementation of the
/// engine takes one.
pub(crate) fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS)
}

/// What a request is refused with where a time it names is not an instant.
const UNWRITTEN: &str = "the time is not written in RFC 3339";

/// The instant a request names, as a check reads the time: a host hands
/// over the time it read from its own clock.
pub(crate) struct At(pub(crate) Timestamp);

/// An instant is read from its text as `rfc3339` reads it.
impl<'de> Deserialize<'de> for At {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        rfc3339::read(&text)
            .map(Self)
            .ok_or_else(|| serde::de::Error::custom(UNWRITTEN))
    }
}

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// A delivery, as JSON describes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    #[serde(default, deserialize_with = "never_null")]
    vendor: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    scheme: Option<Own>,
    #[serde(default)]
    headers: Vec<(String, Written)>,
    #[serde(default)]
    keys: Vec<Given>,
    now: At,
    #[serde(default, deserialize_with = "never_null")]
    tolerance: Option<f64>,
    #[serde(default, deserialize_with = "never_null")]
    most_signatures: Option<f64>,
    #[serde(default, deserialize_with = "never_null")]
    method: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    url: Option<String>,
}

/// A scheme of one's own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
enum Own {
    Body {
        header: String,
        prefix: String,
        hash: Hashed,
        encoding: Encoded,
    },
    Stamped {
        header: String,
        #[serde(default, deserialize_with = "never_null")]
        label: Option<String>,
    },
    Token {
        header: String,
    },
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Hashed {
    Sha1,
    Sha256,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Encoded {
    Hex,
    Base64,
}

/// A key: the place of its secret among those the call is handed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    secret: usize,
    #[serde(default, deserialize_with = "never_null")]
    id: Option<String>,
}

/// A pushed token, as JSON describes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pushed {
    #[serde(default)]
    headers: Vec<(String, Written)>,
    jwks: Value,
    audience: String,
    email: String,
    #[serde(default, deserialize_with = "never_null")]
    issuers: Option<Vec<String>>,
    now: At,
}

/// The names of the vendors in the catalogue, as JSON.
#[must_use]
pub fn vendors() -> String {
    written(&catalogue::ALL.iter().map(Scheme::name).collect::<Vec<_>>())
}

/// Verifies the delivery `request` describes, whose body is `body`, each
/// secret it names the one at its place in `secrets`.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// `request` cannot be read, names no vendor there is, names none, or
/// names a secret it was not handed or one whose value is not UTF-8.
pub fn verify(request: &str, body: &[u8], secrets: &[&Secret]) -> Result<Verified, Failure> {
    let delivery: Delivery = read(request)?;
    let mut scheme = chosen(delivery.vendor.as_deref(), delivery.scheme.as_ref())?;
    if let Some(seconds) = delivery.tolerance {
        scheme = scheme.tolerance(lasting(seconds));
    }
    if let Some(most) = delivery.most_signatures {
        scheme = scheme.most_signatures(counted(most));
    }
    let headers = arrived(delivery.headers, secrets)?;
    let keys: Keys = delivery
        .keys
        .into_iter()
        .map(|Given { secret, id }| {
            let key = Key::new(whole(secrets, secret)?);
            Ok(match id {
                Some(id) => key.with_id(id),
                None => key,
            })
        })
        .collect::<Result<_, Failure>>()?;
    let (crypto, clock) = (verifier(), delivery.now);
    let verified = match delivery.method.as_deref().zip(delivery.url.as_deref()) {
        Some((method, url)) => {
            let sent = Sent::new(method, url);
            at_once(
                verify_sent(&crypto, &scheme, sent, &headers, body, &keys, &clock),
                |refused| refusal(&refused),
            )
        }
        None => at_once(
            lunarlight_webhook::verify(&crypto, &scheme, &headers, body, &keys, &clock),
            |refused| refusal(&refused),
        ),
    };
    verified.map(Verified)
}

/// The most seconds a caller may let a signed time be from now: the
/// engine's `MOST_TOLERANCE`, for a binding that names it.
pub const MOST_TOLERANCE: i64 = lunarlight_webhook::MOST_TOLERANCE.as_secs();

/// The most signatures of one delivery that are tried, and the most a
/// caller may let one carry: the engine's, for a binding that names it.
pub const MOST_SIGNATURES: usize = lunarlight_webhook::MOST_SIGNATURES;

/// `seconds`, a tolerance, as a duration the engine takes in whole
/// seconds: one past what a duration holds as the longest or the shortest
/// there is, which the engine takes as its bound or as none.
fn lasting(seconds: f64) -> SignedDuration {
    SignedDuration::try_from_secs_f64(seconds).unwrap_or(match seconds.partial_cmp(&0.0) {
        Some(Ordering::Less) => SignedDuration::MIN,
        // Past the longest, or no number at all: the engine holds either
        // to its own bound.
        _ => SignedDuration::MAX,
    })
}

/// `most`, a bound on the signatures, as the whole number the engine
/// takes: its fraction dropped, none below none, and the engine's bound
/// past it, however far.
fn counted(most: f64) -> usize {
    (1..=lunarlight_webhook::MOST_SIGNATURES)
        .rev()
        .find(|&count| u32::try_from(count).is_ok_and(|count| most >= f64::from(count)))
        .unwrap_or(0)
}

/// The scheme a request names, as `vendor`, or describes, as `scheme`.
fn chosen<'a>(vendor: Option<&str>, own: Option<&'a Own>) -> Result<Scheme<'a>, Failure> {
    match (vendor, own) {
        (Some(name), None) => catalogue::named(name).ok_or_else(|| {
            Failure::new(
                Failure::REQUEST,
                format_args!("no vendor is named {name:?}"),
            )
        }),
        (None, Some(given)) => Ok(scheme(given)),
        _ => Err(Failure::new(
            Failure::REQUEST,
            "a delivery names a vendor or describes a scheme, and not both",
        )),
    }
}

fn scheme(given: &Own) -> Scheme<'_> {
    match given {
        Own::Body {
            header,
            prefix,
            hash,
            encoding,
        } => Scheme::body(
            header,
            prefix,
            match hash {
                Hashed::Sha1 => Hash::Sha1,
                Hashed::Sha256 => Hash::Sha256,
            },
            match encoding {
                Encoded::Hex => Encoding::Hex,
                Encoded::Base64 => Encoding::Base64,
            },
        ),
        Own::Stamped {
            header,
            label: None,
        } => Scheme::stamped(header),
        Own::Stamped {
            header,
            label: Some(label),
        } => Scheme::stamped_labelled(header, label),
        Own::Token { header } => Scheme::token(header),
    }
}

/// The headers `given` writes, held as a message arrived with them, each
/// secret of their values taken from `secrets`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where a value names a secret the call
/// was not handed, or one whose value is not UTF-8.
pub(crate) fn arrived(
    given: Vec<(String, Written)>,
    secrets: &[&Secret],
) -> Result<Headers, Failure> {
    let headers = given
        .into_iter()
        .map(|(name, value)| Ok((name, text(value, secrets)?.expose().as_str().to_owned())))
        .collect::<Result<Vec<_>, Failure>>()?;
    Ok(Headers::received(headers))
}

/// Verifies the token pushed with the delivery `request` describes, each
/// secret of its headers the one at its place in `secrets`.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// `request` cannot be read or names a secret it was not handed.
pub fn verify_token(request: &str, secrets: &[&Secret]) -> Result<Verified, Failure> {
    let pushed: Pushed = read(request)?;
    let headers = arrived(pushed.headers, secrets)?;
    let keys = JwkSet::read(pushed.jwks.to_string().as_bytes())
        .map_err(|error| refusal(&Refused::from(error)))?;
    let mut expected = openid::Expected::google(&pushed.audience, &pushed.email);
    let issuers: Vec<&str> = pushed
        .issuers
        .iter()
        .flatten()
        .map(String::as_str)
        .collect();
    if pushed.issuers.is_some() {
        expected.issuers = &issuers;
    }
    let (crypto, clock) = (verifier(), pushed.now);
    at_once(
        openid::verify(&crypto, &headers, &keys, &expected, &clock),
        |refused| refusal(&refused),
    )
    .map(Verified)
}

/// Checks the issuer's keys `jwks`, as they are published, as a pushed
/// token or an ID token reads them.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal where they are not a JSON
/// object with a list of `keys`.
pub fn check_jwks(jwks: &[u8]) -> Result<(), Failure> {
    JwkSet::read(jwks)
        .map(drop)
        .map_err(|error| refusal(&Refused::from(error)))
}

/// A delivery that is its vendor's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified(lunarlight_webhook::Verified);

impl Verified {
    /// What was proven, as JSON: `{ "scheme", "proof": "signed" |
    /// "presented", "id", "until", "key", "digest" }`, with `scheme` the
    /// name of the scheme it was checked under, `openid` for a token, which
    /// tells a credential that signs nothing, and so names no id, from
    /// another service's, `until` in RFC 3339, or `null` where nothing
    /// signed a time, `key` the id of the key that held, or `null` where it
    /// has none, and `digest` the SHA-256 of the body it was checked with,
    /// in lower-case hex, or `null` for a token, which covers no body: a
    /// reader holds what it reads to it.
    #[must_use]
    pub fn proven(&self) -> String {
        let until = self.0.until().map(|until| until.to_string());
        written(&json!({
            "scheme": self.0.scheme(),
            "proof": self.0.proof().name(),
            "id": self.0.id(),
            "until": until,
            "key": self.0.key(),
            "digest": self.0.digest(),
        }))
    }

    /// The delivery, unless the host's store was told of it before, which
    /// the store is asked as a question. It is remembered until `until`, an
    /// instant in RFC 3339, and never for less long than its signed time is
    /// accepted. The delivery is lent and not given: it is still the
    /// caller's after, as a delivery may be accepted once and asked about
    /// again.
    ///
    /// It is done with a [`Failure`] of kind `replayed` where the store held
    /// the delivery, `unidentified` where nothing says which delivery it is,
    /// `unkept` where the store failed, said as the crate says it with the
    /// reason that the store did not answer, and `request` where `until` is
    /// no instant or the store's answer cannot be read. What a store says of
    /// its failure is never quoted: it may name where the store lives and
    /// how it is logged in to, and a host answers with a kind alone.
    #[must_use]
    pub fn once(&self, until: &str) -> Step<Self> {
        let until = match instant(until) {
            Ok(until) => until,
            Err(failure) => return Step::Done(Err(failure)),
        };
        let desk = Arc::new(Desk::default());
        let store = Asked(Arc::clone(&desk));
        let verified = self.0.clone();
        suspended(desk, async move {
            verified
                .once(&store, until)
                .await
                .map(Self)
                .map_err(|refused| refusal(&refused))
        })
    }

    /// Forgets the delivery in the host's store, which [`once`](Self::once)
    /// remembered, so that its sender's next attempt is accepted: for a
    /// delivery whose handling failed before anything it did was kept. The
    /// store is asked as a question, and a delivery that names no id was
    /// never remembered and asks nothing.
    ///
    /// It is done with a [`Failure`] of kind `unkept` where the store
    /// failed, said as `once` says it, and `request` where the store's
    /// answer cannot be read.
    #[must_use]
    pub fn release(&self) -> Step<()> {
        let desk = Arc::new(Desk::default());
        let store = Asked(Arc::clone(&desk));
        let verified = self.0.clone();
        suspended(desk, async move {
            verified
                .release(&store)
                .await
                .map_err(|reason| refusal(&Refused::Unkept { reason }))
        })
    }
}

/// The host's store of the deliveries that were accepted, asked through
/// the question loop.
struct Asked(Arc<Desk>);

impl Seen for Asked {
    fn insert(
        &self,
        id: &str,
        until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        let question = json!({
            "port": "seen",
            "call": "insert",
            "id": id,
            "until": until.to_string(),
        });
        let asking = self
            .0
            .call::<bool>(&question, "a store answers true or false");
        async move {
            asking
                .await
                .map_err(|declined| declined.either(unreadable, |_| unanswered()))
        }
    }

    fn release(&self, id: &str) -> impl Future<Output = Result<(), SeenError>> + Send {
        let question = json!({ "port": "seen", "call": "release", "id": id });
        let asking = self
            .0
            .call::<()>(&question, "a store answers null once it forgets");
        async move {
            asking
                .await
                .map_err(|declined| declined.either(unreadable, |_| unanswered()))
        }
    }
}

/// That the host's store answered what cannot be read, as the engine is
/// told it.
fn unreadable() -> SeenError {
    SeenError::new("the store's answer cannot be read")
}

/// That the host's store failed, as the engine is told it. A store's
/// failure is never quoted: what its kind says of it can name what it
/// connects with.
fn unanswered() -> SeenError {
    SeenError::new("the store did not answer")
}

/// A refusal, as the host is told it, with what it is about as `what`
/// where it names that. Its message names a header at most, and never a
/// value that was presented.
#[must_use]
fn refusal(refused: &Refused) -> Failure {
    let failure = Failure::new(refused.kind(), refused).said_by(refused);
    match refused {
        Refused::Missing { what }
        | Refused::Repeated { what }
        | Refused::Malformed { what }
        | Refused::WrongClaim { what } => failure.with("what", what.as_str()),
        Refused::Unkept { reason } => failure.with("what", reason.to_string()),
        Refused::OutsideTolerance { timing } => failure.with("timing", timing.name()),
        _ => failure,
    }
}

/// What a refusal a host makes itself is about, as JSON describes it:
/// `{ "what", "timing" }`, each where the refusal names it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    #[serde(default)]
    what: String,
    timing: Option<String>,
}

/// The refusal of `kind` about what `about` describes, `{ "what", "timing" }`
/// as JSON, as the engine tells it: the same kind, message and detail, for a
/// host that makes a refusal itself, as a PHP caller constructs one.
///
/// A refusal that names what it is about names nothing where it is given
/// nothing. One of a time that names none is of one that expired, as every
/// package makes it. What a store said is withheld, as the engine withholds
/// it.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the engine has no refusal of
/// `kind`, where `about` is not JSON of that shape, or where it names a
/// time there is none of.
pub fn refused(kind: &str, about: &str) -> Result<Failure, Failure> {
    let About { what, timing } = read(about)?;
    let refused = match kind {
        "missing" => Refused::Missing { what },
        "repeated" => Refused::Repeated { what },
        "malformed" => Refused::Malformed { what },
        "wrong_signature" => Refused::WrongSignature,
        "outside_tolerance" => Refused::OutsideTolerance {
            timing: timing.as_deref().map_or(Ok(Timing::Expired), timed)?,
        },
        "replayed" => Refused::Replayed,
        "unidentified" => Refused::Unidentified,
        "unkept" => Refused::Unkept {
            reason: SeenError::new(what),
        },
        "no_key" => Refused::NoKey,
        "unusable_key" => Refused::UnusableKey,
        "unknown_key" => Refused::UnknownKey,
        "unaddressed" => Refused::Unaddressed,
        "algorithm" => Refused::Algorithm,
        "critical" => Refused::Critical,
        "unfit_key" => Refused::UnfitKey,
        "wrong_issuer" => Refused::WrongIssuer,
        "wrong_audience" => Refused::WrongAudience,
        "wrong_account" => Refused::WrongAccount,
        "wrong_nonce" => Refused::WrongNonce,
        "stale_sign_in" => Refused::StaleSignIn,
        "wrong_claim" => Refused::WrongClaim { what },
        _ => {
            return Err(Failure::new(
                Failure::REQUEST,
                "the engine refuses a delivery for no reason of that name",
            ));
        }
    };
    Ok(refusal(&refused))
}

/// What a refusal says of the time `name` names, where it is not accepted:
/// `is not valid yet` of `not_yet`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where no time has that name.
pub fn timing(name: &str) -> Result<String, Failure> {
    timed(name).map(|timing| timing.to_string())
}

/// The time `name` names.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where no time has that name.
fn timed(name: &str) -> Result<Timing, Failure> {
    Timing::ALL
        .into_iter()
        .find(|timing| timing.name() == name)
        .ok_or_else(|| Failure::new(Failure::REQUEST, "no time of a delivery has that name"))
}

/// The instant `text` writes in RFC 3339.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it writes none.
fn instant(text: &str) -> Result<Timestamp, Failure> {
    rfc3339::read(text).ok_or_else(|| Failure::new(Failure::REQUEST, UNWRITTEN))
}

#[cfg(test)]
mod tests;
