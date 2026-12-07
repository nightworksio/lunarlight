//! Signing a delivery, described as JSON, with its body as bytes, as its
//! vendor would.
//!
//! ```text
//! { "vendor" | "scheme", "key", "at", "id", "method", "url" }
//! ```
//!
//! `key` is `{ "secret", "id" }`, a shared key as the scheme writes its keys,
//! or `{ "pem", "id" }`, the PEM of a private key, `at` is when it is signed,
//! and `id` the delivery's own, for a scheme that signs one. The headers that
//! sign it come back as a list of `[name, value]`.
//!
//! It is the `webhook-sign` feature, apart from `webhook`, so that a Worker
//! that only verifies carries no signer and no reader of private keys.

use jiff::Timestamp;
use lunarlight_crypto::PrivateKey;
use lunarlight_secret::Secret;
use lunarlight_webhook::{Key, Outgoing, SendingKey, Sent, Unsigned, sign as signed};
use serde::Deserialize;

use super::{Own, chosen};
use crate::failure::{Failure, read, written};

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

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const NOW: &str = "2026-01-01T00:00:00Z";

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
        // HMAC-SHA256 of "1767225600.a" under "key", as the verifier's test
        // reads it.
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
}
