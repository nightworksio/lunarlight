//! Signing a delivery, described as JSON, with its body as bytes, as its
//! vendor would.
//!
//! ```text
//! { "vendor" | "scheme", "key", "at", "id", "method", "url" }
//! ```
//!
//! `key` is `{ "secret", "id" }`, a shared key as the scheme writes its keys,
//! or `{ "pem", "id" }`, the PEM of a private key, each the place of a
//! secret handle among those the call is handed, as the `secret` module
//! says, so no key crosses as text; `at` is when it is signed,
//! and `id` the delivery's own, for a scheme that signs one. The headers that
//! sign it come back as a list of `[name, value]`.
//!
//! It is the `webhook-sign` feature, apart from `webhook`, so that a build
//! that only verifies carries no signer and no reader of private keys.

use lunarlight_crypto::PrivateKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_rand::{Random, RandomError};
use lunarlight_webhook::{Key, Outgoing, SendingKey, Sent, Unsigned, sign as signed};
use serde::Deserialize;

use super::{Own, at_once, chosen};
use crate::failure::{Failure, Kinded, read, written};
use crate::given::never_null;
use crate::secret::{Secret, whole};

/// A delivery to sign, as JSON describes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signing {
    #[serde(default, deserialize_with = "never_null")]
    vendor: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    scheme: Option<Own>,
    key: Sending,
    at: super::At,
    #[serde(default, deserialize_with = "never_null")]
    id: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    method: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    url: Option<String>,
}

/// The key a delivery is signed with: the place of its secret among those
/// the call is handed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, untagged)]
enum Sending {
    Shared {
        secret: usize,
        #[serde(default, deserialize_with = "never_null")]
        id: Option<String>,
    },
    Private {
        pem: usize,
        #[serde(default, deserialize_with = "never_null")]
        id: Option<String>,
    },
}

/// The headers that sign the delivery `request` describes, whose body is
/// `body`, with the key at its place in `secrets`, as a list of
/// `[name, value]` in JSON.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal to sign, or of kind `request`
/// where `request` cannot be read, names no vendor there is, names none,
/// or names a key it was not handed or one whose value is not UTF-8.
pub fn sign(request: &str, body: &[u8], secrets: &[&Secret]) -> Result<String, Failure> {
    let signing: Signing = read(request)?;
    let scheme = chosen(signing.vendor.as_deref(), signing.scheme.as_ref())?;
    let mut outgoing = Outgoing::new(body, signing.at.0);
    if let Some(id) = &signing.id {
        outgoing = outgoing.id(id);
    }
    if let Some((method, url)) = signing.method.as_deref().zip(signing.url.as_deref()) {
        outgoing = outgoing.sent(Sent::new(method, url));
    }
    let signer = RustCrypto::new(Unneeded);
    let headers = match signing.key {
        Sending::Shared { secret, id } => {
            let key = Key::new(whole(secrets, secret)?);
            let key = match id {
                Some(id) => key.with_id(id),
                None => key,
            };
            at_once(
                signed(&signer, &scheme, SendingKey::Shared(&key), &outgoing),
                unsigned,
            )
        }
        Sending::Private { pem, id } => {
            let private = readable(&whole(secrets, pem)?)?;
            at_once(
                signed(
                    &signer,
                    &scheme,
                    SendingKey::Private(&private, id.as_deref()),
                    &outgoing,
                ),
                unsigned,
            )
        }
    };
    headers.map(|headers| written(&headers.headers()))
}

/// Checks that `pem` is the PEM of a private key that can be read, for a
/// host that refuses a key as it is made, and not first when it signs.
///
/// # Errors
///
/// A [`Failure`] of kind `unusable_key` where it cannot be read, and of
/// kind `request` where it is not UTF-8.
pub fn check_private_key(pem: &Secret) -> Result<(), Failure> {
    readable(&pem.text()?).map(drop)
}

/// The private key `pem` writes. A key that cannot be read signs nothing,
/// as the packages' own code says of it, and the refusal names no part of
/// it.
fn readable(pem: &lunarlight_secret::Secret<String>) -> Result<PrivateKey, Failure> {
    PrivateKey::from_pem(pem).map_err(|_| unsigned(Unsigned::UnusableKey))
}

/// The refusal to sign of `kind`, as the engine tells it, for a host that
/// makes one itself, as a PHP caller constructs one.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the engine has no refusal to sign
/// of `kind`.
pub fn refused_to_sign(kind: &str) -> Result<Failure, Failure> {
    let refused = match kind {
        "presented" => Unsigned::Presented,
        "wrong_key" => Unsigned::WrongKey,
        "unusable_key" => Unsigned::UnusableKey,
        "unaddressed" => Unsigned::Unaddressed,
        "no_id" => Unsigned::NoId,
        "no_key_id" => Unsigned::NoKeyId,
        "time" => Unsigned::Time,
        "encoding" => Unsigned::Encoding,
        "label" => Unsigned::Label,
        "unwritable" => Unsigned::Unwritable,
        _ => {
            return Err(Failure::new(
                Failure::REQUEST,
                "the engine refuses to sign for no reason of that name",
            ));
        }
    };
    Ok(unsigned(refused))
}

impl Kinded for Unsigned {
    fn kind(&self) -> &'static str {
        Unsigned::kind(*self)
    }
}

/// A refusal to sign, as the host is told it. Its message names no key.
fn unsigned(unsigned: Unsigned) -> Failure {
    Failure::of(&unsigned)
        .explained_by(&unsigned)
        .said_by(&unsigned)
}

/// The source of random bytes of a signer that draws none: an Ed25519
/// signature, the one a private key signs a delivery with, is made from the
/// key and the message alone. So the bridge carries no source of them.
struct Unneeded;

impl Random for Unneeded {
    fn fill(&self, _: &mut [u8]) -> Result<(), RandomError> {
        Err(RandomError::Unavailable {
            detail: "an Ed25519 signature draws no random bytes".to_owned(),
        })
    }
}

#[cfg(test)]
mod tests;
