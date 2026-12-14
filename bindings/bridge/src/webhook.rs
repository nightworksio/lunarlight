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
//! or `{ "kind": "token", "header" }`. `method` and `url` are what the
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
//! new.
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

#[cfg(feature = "webhook-id-token")]
mod id_token;
#[cfg(feature = "webhook-sign")]
mod sign;

#[cfg(feature = "webhook-id-token")]
pub use id_token::{
    IdToken, bot_framework_cloud, check_bot_framework, check_id_token, is_token_algorithm,
    screen_id_token,
};
#[cfg(feature = "webhook-sign")]
pub use sign::{refused_to_sign, sign};

use std::future::Future;
use std::sync::Arc;
use std::task::Poll;

use jiff::Timestamp;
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

use crate::failure::{Failure, read, written};
use crate::secret::{Secret, Written, text, whole};
use crate::task::{Desk, Step, suspended};

/// What every signature is checked with: the pure implementation of the
/// ports, taking an RSA key from the size every implementation of the
/// engine takes one.
pub(crate) fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS)
}

/// The instant a request names, as a check reads the time: a host hands
/// over the time it read from its own clock.
pub(crate) struct At(pub(crate) Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// What `future` answers when it is polled once, its refusal told as
/// `refused` tells it. The ports of `crypto` it awaits answer at once, so a
/// future that is not ready then would wait for ever, and is answered as a
/// failure of its own.
///
/// # Errors
///
/// The refusal the future answers, as `refused` tells it, or a [`Failure`]
/// of kind `unanswered`, where the future waits.
pub(crate) fn at_once<T, E>(
    future: impl Future<Output = Result<T, E>>,
    refused: impl FnOnce(E) -> Failure,
) -> Result<T, Failure> {
    match lunarlight_port::poll_once(future) {
        Poll::Ready(answer) => answer.map_err(refused),
        Poll::Pending => Err(Failure::new(
            Failure::UNANSWERED,
            "the engine waited for an answer the bridge never gives",
        )),
    }
}

/// A delivery, as JSON describes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    vendor: Option<String>,
    scheme: Option<Own>,
    #[serde(default)]
    headers: Vec<(String, Written)>,
    #[serde(default)]
    keys: Vec<Given>,
    now: Timestamp,
    method: Option<String>,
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
    issuers: Option<Vec<String>>,
    now: Timestamp,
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
    let scheme = chosen(delivery.vendor.as_deref(), delivery.scheme.as_ref())?;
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
    let (crypto, clock) = (verifier(), At(delivery.now));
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
    let (crypto, clock) = (verifier(), At(pushed.now));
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
    /// "presented", "id", "until" }`, with `scheme` the name of the scheme
    /// it was checked under, `openid` for a token, which tells a credential
    /// that signs nothing, and so names no id, from another service's, and
    /// `until` in RFC 3339, or `null` where nothing signed a time.
    #[must_use]
    pub fn proven(&self) -> String {
        let until = self.0.until().map(|until| until.to_string());
        written(&json!({
            "scheme": self.0.scheme(),
            "proof": self.0.proof().name(),
            "id": self.0.id(),
            "until": until,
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
            // A store's failure is never quoted: what its kind says of
            // it can name what it connects with.
            asking.await.map_err(|declined| {
                declined.either(
                    || SeenError::new("the store's answer cannot be read"),
                    |_| SeenError::new("the store did not answer"),
                )
            })
        }
    }
}

/// A refusal, as the host is told it, with what it is about as `what`
/// where it names that. Its message names a header at most, and never a
/// value that was presented.
#[must_use]
fn refusal(refused: &Refused) -> Failure {
    let failure = Failure::new(refused.kind(), refused);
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
    text.parse()
        .map_err(|_| Failure::new(Failure::REQUEST, "the time is not written in RFC 3339"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{asked, done};

    const NOW: &str = "2026-01-01T00:00:00Z";

    /// The key every delivery here is verified with, lent at place 0.
    fn key() -> Secret {
        Secret::new(b"key", None)
    }

    /// `request` verified with [`key`].
    fn verified(request: &str, body: &[u8]) -> Result<Verified, Failure> {
        verify(request, body, &[&key()])
    }

    fn request(fields: &Value) -> String {
        let mut request = json!({ "headers": [], "keys": [{ "secret": 0 }], "now": NOW });
        for (name, value) in fields.as_object().unwrap() {
            request[name] = value.clone();
        }
        request.to_string()
    }

    fn kind(fields: &Value, body: &[u8]) -> &'static str {
        verified(&request(fields), body).unwrap_err().kind
    }

    #[test]
    fn the_catalogue_is_named() {
        let names: Vec<String> = serde_json::from_str(&vendors()).unwrap();
        assert_eq!(names.len(), catalogue::ALL.len());
        assert!(names.contains(&"stripe".to_owned()));
    }

    #[test]
    fn a_vendor_or_a_scheme_is_named_and_never_both_or_neither() {
        let stamped = json!({ "kind": "stamped", "header": "x" });
        assert_eq!(kind(&json!({ "vendor": "github" }), b""), "missing");
        assert_eq!(kind(&json!({ "scheme": stamped }), b""), "missing");
        assert_eq!(kind(&json!({ "vendor": "acme" }), b""), "request");
        assert_eq!(kind(&json!({}), b""), "request");
        assert_eq!(
            kind(&json!({ "vendor": "github", "scheme": stamped }), b""),
            "request"
        );
        assert_eq!(
            kind(&json!({ "vendor": "github", "more": 1 }), b""),
            "request"
        );
    }

    #[test]
    fn a_scheme_of_ones_own_is_read_as_given() {
        let body = |hash: &str, encoding: &str| json!({ "scheme": { "kind": "body", "header": "x-sig", "prefix": "", "hash": hash, "encoding": encoding } });
        // HMAC-SHA256 and HMAC-SHA1 of "a" under "key".
        let sha256 = "780c3db4ce3de5b9e55816fba98f590631d96c075271b26976238d5f4444219b";
        let sha1 = "0db21f05052f323e714ef9bf1f7b000ffe97e8a0";
        for (fields, signature) in [
            (body("sha256", "hex"), sha256.to_owned()),
            (body("sha1", "hex"), sha1.to_owned()),
            (
                body("sha256", "base64"),
                "eAw9tM495bnlWBb7qY9ZBjHZbAdScbJpdiONX0REIZs=".to_owned(),
            ),
            (
                body("sha1", "base64"),
                "DbIfBQUvMj5xTvm/H3sAD/6X6KA=".to_owned(),
            ),
        ] {
            let mut request: Value = serde_json::from_str(&request(&fields)).unwrap();
            request["headers"] = json!([["x-sig", signature]]);
            let verified = verified(&request.to_string(), b"a").unwrap();
            let proven: Value = serde_json::from_str(&verified.proven()).unwrap();
            assert_eq!(
                (&proven["scheme"], &proven["proof"]),
                (&json!("x-sig"), &json!("signed"))
            );
        }
        let token = json!({ "scheme": { "kind": "token", "header": "x-token" } });
        let mut request: Value = serde_json::from_str(&request(&token)).unwrap();
        request["headers"] = json!([["x-token", "key"]]);
        assert_eq!(
            verified(&request.to_string(), b"").unwrap().proven(),
            r#"{"id":null,"proof":"presented","scheme":"x-token","until":null}"#
        );
        // The token presented in a header is lent as a handle as well.
        request["headers"] = json!([["x-token", [{ "secret": 0 }]]]);
        assert!(verified(&request.to_string(), b"").is_ok());
        request["headers"] = json!([["x-token", [{ "secret": 1 }]]]);
        assert_eq!(
            verified(&request.to_string(), b"").unwrap_err().kind,
            "request"
        );
    }

    #[test]
    fn a_signed_time_says_until_when_it_is_accepted() {
        let until = |fields: &Value, header: [&str; 2]| {
            let mut delivery: Value = serde_json::from_str(&request(fields)).unwrap();
            delivery["headers"] = json!([header]);
            let verified = verified(&delivery.to_string(), b"a").unwrap();
            serde_json::from_str::<Value>(&verified.proven()).unwrap()["until"].clone()
        };
        // HMAC-SHA256 of "1767225600.a" under "key", as Stripe signs it.
        let stamped = [
            "stripe-signature",
            "t=1767225600,v1=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f",
        ];
        assert_eq!(
            until(&json!({ "vendor": "stripe" }), stamped),
            "2026-01-01T00:05:00Z"
        );
        let unsigned = json!({ "scheme": { "kind": "body", "header": "x-sig", "prefix": "", "hash": "sha1", "encoding": "hex" } });
        let signed = ["x-sig", "0db21f05052f323e714ef9bf1f7b000ffe97e8a0"];
        assert_eq!(until(&unsigned, signed), Value::Null);
    }

    #[test]
    fn a_stamped_scheme_reads_the_label_it_is_given() {
        // The same signature as Stripe's above, named `sha256`.
        let labelled = |label: Value| {
            let mut request: Value = serde_json::from_str(&request(&json!({
                "scheme": { "kind": "stamped", "header": "x-sig", "label": label }
            })))
            .unwrap();
            request["headers"] = json!([[
                "x-sig",
                "t=1767225600,sha256=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f"
            ]]);
            verified(&request.to_string(), b"a").map(|verified| verified.proven())
        };
        assert!(labelled(json!("sha256")).is_ok());
        assert_eq!(labelled(json!("v1")).unwrap_err().kind, "malformed");
        assert_eq!(labelled(Value::Null).unwrap_err().kind, "malformed");
        assert_eq!(labelled(json!("t")).unwrap_err().kind, "malformed");
        assert_eq!(labelled(json!(1)).unwrap_err().kind, "request");
    }

    #[test]
    fn a_key_with_an_id_and_an_address_are_handed_on() {
        let fields = json!({
            "vendor": "twilio",
            "keys": [{ "secret": 0, "id": "one" }],
            "method": "POST",
            "url": "https://example.com/hook",
        });
        assert_eq!(kind(&fields, b""), "missing");
        assert_eq!(kind(&json!({ "vendor": "twilio" }), b""), "unaddressed");
        // A key is a handle, and one the call was not handed is refused.
        let unhanded = request(&json!({ "vendor": "twilio", "keys": [{ "secret": 1 }] }));
        assert_eq!(verified(&unhanded, b"").unwrap_err().kind, "request");
        let written = request(&json!({ "vendor": "twilio", "keys": [{ "secret": "key" }] }));
        assert_eq!(verified(&written, b"").unwrap_err().kind, "request");
    }

    #[test]
    fn a_token_is_read_with_the_issuers_keys() {
        let pushed = |jwks: Value| {
            json!({ "headers": [["authorization", "Bearer a.b.c"]], "jwks": jwks, "audience": "a", "email": "e", "now": NOW })
                .to_string()
        };
        assert_eq!(
            verify_token(&pushed(json!({ "keys": [] })), &[])
                .unwrap_err()
                .kind,
            "malformed"
        );
        assert_eq!(
            verify_token(&pushed(json!([])), &[]).unwrap_err().kind,
            "unusable_key"
        );
        assert_eq!(verify_token("{}", &[]).unwrap_err().kind, "request");
        // A token from an issuer of one's own is read against its names.
        let issued = |issuers: Value| {
            let mut request: Value = serde_json::from_str(&pushed(json!({ "keys": [] }))).unwrap();
            request["issuers"] = issuers;
            verify_token(&request.to_string(), &[]).unwrap_err().kind
        };
        assert_eq!(issued(json!(["https://issuer.example"])), "malformed");
        assert_eq!(issued(json!("one")), "request");
    }

    #[test]
    fn a_refusal_says_what_it_is_about_and_the_issuers_keys_are_checked_alone() {
        let missing = verified(&request(&json!({ "vendor": "github" })), b"").unwrap_err();
        assert_eq!(missing.kind, "missing");
        assert!(missing.detail["what"].is_string());
        let late = refusal(&Refused::Unidentified);
        assert!(late.detail.is_empty());
        assert_eq!(check_jwks(br#"{ "keys": [] }"#), Ok(()));
        assert_eq!(check_jwks(b"[]").unwrap_err().kind, "unusable_key");
    }

    #[test]
    fn a_future_that_waits_is_a_failure_of_its_own() {
        let told = |kind: &'static str| Failure::new(kind, "refused");
        assert_eq!(at_once(std::future::ready(Ok::<_, &str>(1)), told), Ok(1));
        let refused = at_once(std::future::ready(Err::<(), _>("bad_key")), told);
        assert_eq!(refused.unwrap_err().kind, "bad_key");
        let failure = at_once(std::future::pending::<Result<(), &str>>(), told).unwrap_err();
        assert_eq!(failure.kind, "unanswered");
    }

    #[test]
    fn an_instant_is_written_in_rfc_3339() {
        assert_eq!(instant(NOW).unwrap().as_second(), 1_767_225_600);
        assert_eq!(instant("yesterday").unwrap_err().kind, "request");
    }

    /// A delivery Stripe signed, which is identified and accepted until
    /// five minutes past its signed time.
    fn stripe() -> Verified {
        let mut request: Value =
            serde_json::from_str(&request(&json!({ "vendor": "stripe" }))).unwrap();
        request["headers"] = json!([[
            "stripe-signature",
            "t=1767225600,v1=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f"
        ]]);
        verified(&request.to_string(), b"a").unwrap()
    }

    #[test]
    fn a_delivery_is_accepted_once_as_the_hosts_store_answers() {
        let verified = stripe();
        let task = asked(verified.once("2026-01-01T00:00:00Z"));
        let question: Value = serde_json::from_str(task.question()).unwrap();
        let id = verified.0.id().unwrap();
        assert_eq!(
            question,
            json!({ "port": "seen", "call": "insert", "id": id, "until": "2026-01-01T00:05:00Z" })
        );
        assert_eq!(done(task.answer(r#"{ "ok": true }"#)), Ok(verified.clone()));
        // Asked to be remembered longer, it is remembered for as long.
        let later = asked(verified.once("2026-01-02T00:00:00Z"));
        assert!(later.question().contains("2026-01-02T00:00:00Z"));
        let replayed = done(later.answer(r#"{ "ok": false }"#)).unwrap_err();
        assert_eq!(replayed.kind, "replayed");
    }

    #[test]
    fn a_store_that_fails_is_never_quoted_and_one_that_cannot_be_read_is_the_hosts_mistake() {
        let task = asked(stripe().once(NOW));
        let unkept = done(task.answer(r#"{ "error": "unreachable" }"#)).unwrap_err();
        assert_eq!(
            (unkept.kind, unkept.message.as_str()),
            (
                "unkept",
                "whether the delivery was accepted before could not be kept: the store did not answer"
            )
        );
        assert_eq!(unkept.detail["what"], "the store did not answer");
        let task = asked(stripe().once(NOW));
        let unread = done(task.answer(r#"{ "ok": "yes" }"#)).unwrap_err();
        assert_eq!(unread.kind, "request");
        assert_eq!(
            done(stripe().once("yesterday")).unwrap_err().kind,
            "request"
        );
    }

    #[test]
    fn a_delivery_nothing_identifies_is_refused_before_the_store_is_asked() {
        let token = json!({ "scheme": { "kind": "token", "header": "x-token" } });
        let mut request: Value = serde_json::from_str(&request(&token)).unwrap();
        request["headers"] = json!([["x-token", "key"]]);
        let presented = verified(&request.to_string(), b"").unwrap();
        assert_eq!(done(presented.once(NOW)).unwrap_err().kind, "unidentified");
    }

    #[test]
    fn a_refusal_a_host_makes_is_the_one_the_engine_tells() {
        let what = || "x-signature".to_owned();
        let every = [
            ("missing", Refused::Missing { what: what() }),
            ("repeated", Refused::Repeated { what: what() }),
            ("malformed", Refused::Malformed { what: what() }),
            ("wrong_signature", Refused::WrongSignature),
            (
                "outside_tolerance",
                Refused::OutsideTolerance {
                    timing: Timing::NotYet,
                },
            ),
            ("replayed", Refused::Replayed),
            ("unidentified", Refused::Unidentified),
            (
                "unkept",
                Refused::Unkept {
                    reason: SeenError::new(what()),
                },
            ),
            ("no_key", Refused::NoKey),
            ("unusable_key", Refused::UnusableKey),
            ("unknown_key", Refused::UnknownKey),
            ("unaddressed", Refused::Unaddressed),
            ("algorithm", Refused::Algorithm),
            ("critical", Refused::Critical),
            ("unfit_key", Refused::UnfitKey),
            ("wrong_issuer", Refused::WrongIssuer),
            ("wrong_audience", Refused::WrongAudience),
            ("wrong_account", Refused::WrongAccount),
            ("wrong_nonce", Refused::WrongNonce),
            ("stale_sign_in", Refused::StaleSignIn),
            ("wrong_claim", Refused::WrongClaim { what: what() }),
        ];
        let about = json!({ "what": what(), "timing": "not_yet" }).to_string();
        for (kind, engine) in every {
            let made = refused(kind, &about).unwrap();
            assert_eq!(made, refusal(&engine), "{kind}");
            assert_eq!(made.kind, kind);
        }
    }

    #[test]
    fn a_refusal_a_host_makes_names_what_it_is_given_and_no_more() {
        let missing = refused("missing", "{}").unwrap();
        assert_eq!(missing.message, "the delivery carries no ");
        assert_eq!(missing.detail["what"], "");
        let expired = refused("outside_tolerance", "{}").unwrap();
        assert_eq!(
            expired,
            refusal(&Refused::OutsideTolerance {
                timing: Timing::Expired
            })
        );
        let unkept = refused("unkept", r#"{ "what": "redis://:hunter2@cache" }"#).unwrap();
        assert!(!unkept.message.contains("hunter2"), "{}", unkept.message);
        assert!(!unkept.detail["what"].to_string().contains("hunter2"));
        for (kind, about) in [
            ("acme", "{}"),
            ("missing", "[]"),
            ("missing", r#"{ "who": "x" }"#),
            ("outside_tolerance", r#"{ "timing": "soon" }"#),
        ] {
            assert_eq!(refused(kind, about).unwrap_err().kind, "request");
        }
    }

    #[test]
    fn a_time_says_what_the_engine_says_of_it() {
        for timing in Timing::ALL {
            assert_eq!(super::timing(timing.name()).unwrap(), timing.to_string());
        }
        assert_eq!(super::timing("soon").unwrap_err().kind, "request");
    }
}
