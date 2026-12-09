//! Verifying a delivery, described as JSON, with its body as bytes.
//!
//! ```text
//! { "vendor": "stripe",
//!   "headers": [["stripe-signature", "t=…,v1=…"]],
//!   "keys": [{ "secret": "whsec_…", "id": "2026" }],
//!   "now": "2026-01-01T00:00:00Z",
//!   "method": "POST", "url": "https://example.com/hook" }
//! ```
//!
//! `scheme` stands in place of `vendor` for a scheme of one's own:
//! `{ "kind": "body", "header", "prefix", "hash": "sha1" | "sha256",
//! "encoding": "hex" | "base64" }`, `{ "kind": "stamped", "header",
//! "label" }`, its signatures named `label`, or `v1` where it is left out,
//! or `{ "kind": "token", "header" }`. `method` and `url` are what the
//! delivery was sent to, for a vendor that signs them too. A pushed token is described as
//! `{ "headers", "jwks", "audience", "email", "issuers", "now" }`, with the
//! issuer's keys as it publishes them, and `issuers` the names the issuer
//! calls itself by, Google's where it is left out.
//!
//! Signing a delivery is `sign`'s, a module of its own in a build with
//! `webhook-sign`.
//!
//! The engine takes the ports of `crypto`, and the module hands it the pure
//! implementation of them, which answers at once: each engine's future is
//! polled once, and is ready.

#[cfg(feature = "webhook-sign")]
pub mod sign;

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_webhook::{
    Encoding, Hash, Key, Keys, Refused, Scheme, Sent, Verified, openid, vendors, verify_sent,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};

/// The kind of a failure where an engine waited, which the pure
/// implementation of the ports never makes it do.
const UNANSWERED: &str = "unanswered";

/// What every signature is checked with: the pure implementation of the
/// ports, taking an RSA key from the size every implementation of the
/// engine takes one.
pub(crate) fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS)
}

/// What `future` answers when it is polled once. The module waits for
/// nothing, so a future that is not ready then would wait for ever, and is
/// answered as a failure of its own.
///
/// # Errors
///
/// A [`Failure`] of kind `unanswered`, where the future waits.
pub(crate) fn at_once<T>(future: impl Future<Output = T>) -> Result<T, Failure> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Ok(answer),
        Poll::Pending => Err(Failure::new(
            UNANSWERED,
            "the engine waited for an answer the module never gives",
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
    headers: Vec<(String, String)>,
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

/// A key, held as a secret as soon as it is read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    secret: String,
    id: Option<String>,
}

/// A pushed token, as JSON describes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pushed {
    #[serde(default)]
    headers: Vec<(String, String)>,
    jwks: Value,
    audience: String,
    email: String,
    issuers: Option<Vec<String>>,
    now: Timestamp,
}

/// The names of the vendors in the catalogue, as JSON.
#[must_use]
pub fn names() -> String {
    written(&vendors::ALL.iter().map(Scheme::name).collect::<Vec<_>>())
}

/// Verifies the delivery `request` describes, whose body is `body`.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// `request` cannot be read, names no vendor there is, or names none.
pub fn verify(request: &str, body: &[u8]) -> Result<Verified, Failure> {
    let delivery: Delivery = read(request)?;
    let scheme = chosen(delivery.vendor.as_deref(), delivery.scheme.as_ref())?;
    let headers = Headers::received(delivery.headers);
    let keys: Keys = delivery
        .keys
        .into_iter()
        .map(|Given { secret, id }| {
            let key = Key::new(Secret::new(secret));
            match id {
                Some(id) => key.with_id(id),
                None => key,
            }
        })
        .collect();
    let verifier = verifier();
    let verified = match delivery.method.as_deref().zip(delivery.url.as_deref()) {
        Some((method, url)) => {
            let sent = Sent::new(method, url);
            at_once(verify_sent(
                &verifier,
                &scheme,
                sent,
                &headers,
                body,
                &keys,
                delivery.now,
            ))
        }
        None => at_once(lunarlight_webhook::verify(
            &verifier,
            &scheme,
            &headers,
            body,
            &keys,
            delivery.now,
        )),
    }?;
    verified.map_err(|refused| refusal(&refused))
}

/// The scheme a request names, as `vendor`, or describes, as `scheme`.
fn chosen<'a>(vendor: Option<&str>, own: Option<&'a Own>) -> Result<Scheme<'a>, Failure> {
    match (vendor, own) {
        (Some(name), None) => vendors::named(name).ok_or_else(|| {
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

/// Verifies the token pushed with the delivery `request` describes.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// `request` cannot be read.
pub fn verify_token(request: &str) -> Result<Verified, Failure> {
    let pushed: Pushed = read(request)?;
    let headers = Headers::received(pushed.headers);
    let keys = openid::Jwks::read(pushed.jwks.to_string().as_bytes())
        .map_err(|refused| refusal(&refused))?;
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
    let verifier = verifier();
    at_once(openid::verify(
        &verifier, &headers, &keys, &expected, pushed.now,
    ))?
    .map_err(|refused| refusal(&refused))
}

/// What was proven, as JSON: `{ "proof": "signed" | "presented", "id",
/// "until" }`, with `until` in RFC 3339, or `null` where nothing signed a
/// time.
#[must_use]
pub fn proven(verified: &Verified) -> String {
    let until = verified.until().map(|until| until.to_string());
    written(&json!({ "proof": verified.proof().name(), "id": verified.id(), "until": until }))
}

/// A refusal, as the host is told it. Its message names a header at most,
/// and never a value that was presented.
#[must_use]
pub fn refusal(refused: &Refused) -> Failure {
    Failure::new(refused.kind(), refused)
}

/// The instant `text` writes in RFC 3339.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it writes none.
pub fn instant(text: &str) -> Result<Timestamp, Failure> {
    text.parse()
        .map_err(|_| Failure::new(Failure::REQUEST, "the time is not written in RFC 3339"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-01-01T00:00:00Z";

    fn request(fields: &Value) -> String {
        let mut request = json!({ "headers": [], "keys": [{ "secret": "key" }], "now": NOW });
        for (name, value) in fields.as_object().unwrap() {
            request[name] = value.clone();
        }
        request.to_string()
    }

    fn kind(fields: &Value, body: &[u8]) -> &'static str {
        verify(&request(fields), body).unwrap_err().kind
    }

    #[test]
    fn the_catalogue_is_named() {
        let names: Vec<String> = serde_json::from_str(&names()).unwrap();
        assert_eq!(names.len(), vendors::ALL.len());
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
            let verified = verify(&request.to_string(), b"a").unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&proven(&verified)).unwrap()["proof"],
                "signed"
            );
        }
        let token = json!({ "scheme": { "kind": "token", "header": "x-token" } });
        let mut request: Value = serde_json::from_str(&request(&token)).unwrap();
        request["headers"] = json!([["x-token", "key"]]);
        assert_eq!(
            proven(&verify(&request.to_string(), b"").unwrap()),
            r#"{"id":null,"proof":"presented","until":null}"#
        );
    }

    #[test]
    fn a_signed_time_says_until_when_it_is_accepted() {
        let until = |fields: &Value, header: [&str; 2]| {
            let mut delivery: Value = serde_json::from_str(&request(fields)).unwrap();
            delivery["headers"] = json!([header]);
            let verified = verify(&delivery.to_string(), b"a").unwrap();
            serde_json::from_str::<Value>(&proven(&verified)).unwrap()["until"].clone()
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
            verify(&request.to_string(), b"a").map(|verified| proven(&verified))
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
            "keys": [{ "secret": "key", "id": "one" }],
            "method": "POST",
            "url": "https://example.com/hook",
        });
        assert_eq!(kind(&fields, b""), "missing");
        assert_eq!(kind(&json!({ "vendor": "twilio" }), b""), "unaddressed");
    }

    #[test]
    fn a_token_is_read_with_the_issuers_keys() {
        let pushed = |jwks: Value| {
            json!({ "headers": [["authorization", "Bearer a.b.c"]], "jwks": jwks, "audience": "a", "email": "e", "now": NOW })
                .to_string()
        };
        assert_eq!(
            verify_token(&pushed(json!({ "keys": [] })))
                .unwrap_err()
                .kind,
            "malformed"
        );
        assert_eq!(
            verify_token(&pushed(json!([]))).unwrap_err().kind,
            "unusable_key"
        );
        assert_eq!(verify_token("{}").unwrap_err().kind, "request");
        // A token from an issuer of one's own is read against its names.
        let issued = |issuers: Value| {
            let mut request: Value = serde_json::from_str(&pushed(json!({ "keys": [] }))).unwrap();
            request["issuers"] = issuers;
            verify_token(&request.to_string()).unwrap_err().kind
        };
        assert_eq!(issued(json!(["https://issuer.example"])), "malformed");
        assert_eq!(issued(json!("one")), "request");
    }

    #[test]
    fn a_future_that_waits_is_a_failure_of_its_own() {
        assert_eq!(at_once(std::future::ready(1)), Ok(1));
        let failure = at_once(std::future::pending::<()>()).unwrap_err();
        assert_eq!(failure.kind, "unanswered");
    }

    #[test]
    fn an_instant_is_written_in_rfc_3339() {
        assert_eq!(instant(NOW).unwrap().as_second(), 1_767_225_600);
        assert_eq!(instant("yesterday").unwrap_err().kind, "request");
    }
}
