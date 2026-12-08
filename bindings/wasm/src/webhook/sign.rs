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
mod tests;
