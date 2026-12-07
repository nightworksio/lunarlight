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
//! A delivery to sign is described as
//! `{ "vendor" | "scheme", "key", "at", "id", "method", "url" }`, with its
//! body as bytes: `key` is `{ "secret", "id" }`, a shared key as the scheme
//! writes its keys, or `{ "pem", "id" }`, the PEM of a private key, `at` is
//! when it is signed, and `id` the delivery's own, for a scheme that signs
//! one. The headers that sign it come back as a list of `[name, value]`.

use jiff::Timestamp;
use lunarlight_crypto::PrivateKey;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_webhook::{
    Encoding, Hash, Key, Keys, Outgoing, Refused, Scheme, SendingKey, Sent, Unsigned, Verified,
    openid, sign as signed, vendors, verify_sent,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};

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

/// A delivery to sign, as JSON describes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signing {
    vendor: Option<String>,
    scheme: Option<Own>,
    key: Sending,
    at: Timestamp,
    id: Option<String>,
    method: Option<String>,
    url: Option<String>,
}

/// The key a delivery is signed with, held as a secret as soon as it is
/// read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, untagged)]
enum Sending {
    Shared { secret: String, id: Option<String> },
    Private { pem: String, id: Option<String> },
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
    let verified = match delivery.method.as_deref().zip(delivery.url.as_deref()) {
        Some((method, url)) => {
            let sent = Sent::new(method, url);
            verify_sent(&scheme, sent, &headers, body, &keys, delivery.now)
        }
        None => lunarlight_webhook::verify(&scheme, &headers, body, &keys, delivery.now),
    };
    verified.map_err(|refused| refusal(&refused))
}

/// The headers that sign the delivery `request` describes, whose body is
/// `body`, as a list of `[name, value]` in JSON.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal to sign, or of kind `request`
/// where `request` cannot be read, names no vendor there is, or names none.
pub fn sign(request: &str, body: &[u8]) -> Result<String, Failure> {
    let signing: Signing = read(request)?;
    let scheme = chosen(signing.vendor.as_deref(), signing.scheme.as_ref())?;
    let mut outgoing = Outgoing::new(body, signing.at);
    if let Some(id) = &signing.id {
        outgoing = outgoing.id(id);
    }
    if let Some((method, url)) = signing.method.as_deref().zip(signing.url.as_deref()) {
        outgoing = outgoing.sent(Sent::new(method, url));
    }
    let headers = match signing.key {
        Sending::Shared { secret, id } => {
            let key = Key::new(Secret::new(secret));
            let key = match id {
                Some(id) => key.with_id(id),
                None => key,
            };
            signed(&scheme, SendingKey::Shared(&key), &outgoing)
        }
        Sending::Private { pem, id } => {
            // A key that cannot be read signs nothing, as the packages' own
            // code says of it.
            let private = PrivateKey::from_pem(&Secret::new(pem))
                .map_err(|_| unsigned(Unsigned::UnusableKey))?;
            signed(
                &scheme,
                SendingKey::Private(&private, id.as_deref()),
                &outgoing,
            )
        }
    };
    headers
        .map(|headers| written(&headers.headers()))
        .map_err(unsigned)
}

/// A refusal to sign, as the host is told it. Its message names no key.
fn unsigned(unsigned: Unsigned) -> Failure {
    Failure::new(unsigned.kind(), unsigned)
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
    openid::verify(&headers, &keys, &expected, pushed.now).map_err(|refused| refusal(&refused))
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

    /// The PEM of RFC 8032's first key, as PKCS#8.
    const PEM: &str = "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIJ1hsZ3v/VpguoRK9JLsLMREScVpezJpGXA7rAMcrn9g\n-----END PRIVATE KEY-----\n";

    fn signing(fields: &Value) -> String {
        let mut request = json!({ "key": { "secret": "key" }, "at": NOW });
        for (name, value) in fields.as_object().unwrap() {
            request[name] = value.clone();
        }
        request.to_string()
    }

    #[test]
    fn a_delivery_is_signed_as_its_vendor_signs_it_and_verified_back() {
        let written = sign(&signing(&json!({ "vendor": "stripe" })), b"a").unwrap();
        let headers: Value = serde_json::from_str(&written).unwrap();
        // HMAC-SHA256 of "1767225600.a" under "key", as the test above reads it.
        assert_eq!(
            headers,
            json!([[
                "stripe-signature",
                "t=1767225600,v1=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f"
            ]])
        );
        let labelled =
            json!({ "scheme": { "kind": "stamped", "header": "x-sig", "label": "sha256" } });
        let written = sign(&signing(&labelled), b"a").unwrap();
        assert!(written.contains("t=1767225600,sha256="), "{written}");
        let twilio = json!({
            "vendor": "twilio",
            "key": { "secret": "key", "id": "k1" },
            "method": "POST",
            "url": "https://hooks.example/a",
        });
        let written = sign(&signing(&twilio), b"a=1").unwrap();
        assert!(
            written.contains("key=k1,algorithm=HMAC_SHA256"),
            "{written}"
        );
        let standard = json!({ "vendor": "standard_webhooks", "key": { "secret": "whsec_a2V5" }, "id": "msg_1" });
        let written = sign(&signing(&standard), b"a").unwrap();
        assert!(written.contains(r#"["webhook-id","msg_1"]"#), "{written}");
    }

    #[test]
    fn a_private_key_is_read_from_its_pem() {
        let discord = json!({ "vendor": "discord", "key": { "pem": PEM } });
        let written: Value =
            serde_json::from_str(&sign(&signing(&discord), b"a").unwrap()).unwrap();
        assert_eq!(written[1], json!(["x-signature-timestamp", "1767225600"]));
        let unreadable =
            json!({ "vendor": "discord", "key": { "pem": "-----BEGIN PRIVATE KEY-----" } });
        let failure = sign(&signing(&unreadable), b"a").unwrap_err();
        assert_eq!(failure.kind, "unusable_key");
        assert!(!failure.message.contains("PRIVATE"));
        let asymmetric = json!({
            "vendor": "standard_webhooks_asymmetric",
            "key": { "pem": PEM, "id": "ep_1" },
            "id": "msg_1",
        });
        assert!(sign(&signing(&asymmetric), b"a").is_ok());
    }

    #[test]
    fn a_refusal_to_sign_has_the_kind_of_the_engine() {
        let kind = |fields: &Value| sign(&signing(fields), b"a").unwrap_err().kind;
        assert_eq!(kind(&json!({ "vendor": "gitlab_token" })), "presented");
        assert_eq!(kind(&json!({ "vendor": "twilio" })), "unaddressed");
        assert_eq!(kind(&json!({ "vendor": "standard_webhooks" })), "no_id");
        assert_eq!(kind(&json!({ "vendor": "discord" })), "wrong_key");
        assert_eq!(
            kind(&json!({ "vendor": "github", "key": { "pem": PEM } })),
            "wrong_key"
        );
        assert_eq!(
            kind(&json!({ "vendor": "github", "key": { "secret": "" } })),
            "unusable_key"
        );
        assert_eq!(
            kind(&json!({ "vendor": "stripe", "at": "1969-12-31T23:59:59Z" })),
            "time"
        );
        let label = json!({ "scheme": { "kind": "stamped", "header": "x", "label": "t" } });
        assert_eq!(kind(&label), "label");
        assert_eq!(kind(&json!({ "vendor": "acme" })), "request");
        assert_eq!(kind(&json!({})), "request");
        assert_eq!(
            kind(&json!({ "vendor": "github", "key": { "other": "k" } })),
            "request"
        );
        let both = json!({ "vendor": "github", "scheme": { "kind": "token", "header": "x" } });
        assert_eq!(kind(&both), "request");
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
    fn an_instant_is_written_in_rfc_3339() {
        assert_eq!(instant(NOW).unwrap().as_second(), 1_767_225_600);
        assert_eq!(instant("yesterday").unwrap_err().kind, "request");
    }
}
