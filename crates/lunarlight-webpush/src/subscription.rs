//! A push subscription: where a browser takes its pushes, and the keys a
//! push to it is sealed for.

use lunarlight_crypto::{AgreementPublicKey, AuthSecret};
use lunarlight_json::strict::{self, Mark};
use lunarlight_secret::Secret;
use serde_json::{Map, Value};

use crate::endpoint::Endpoint;
use crate::error::{Error, Kind};

/// The most bytes of a subscription's JSON: room for the longest endpoint
/// read, the two keys, an expiry and the white space a writer puts between
/// them.
pub const MOST_SUBSCRIPTION_BYTES: usize = 4096;

/// The name the browser's `auth` secret is held under, which an error
/// about it names.
const AUTH: &str = "auth";

/// One browser's push subscription: the endpoint the push service gave it,
/// and its keys, the `p256dh` point a push is sealed for and the `auth`
/// secret mixed into the seal.
///
/// Its `Debug` shows the endpoint's origin and the public key, never the
/// endpoint's path or the secret.
#[derive(Debug, Clone)]
pub struct Subscription {
    endpoint: Endpoint,
    keys: lunarlight_crypto::Subscription,
}

impl Subscription {
    /// The subscription of `endpoint` and `keys`.
    #[must_use]
    pub const fn new(endpoint: Endpoint, keys: lunarlight_crypto::Subscription) -> Self {
        Self { endpoint, keys }
    }

    /// The subscription of the three values a browser's
    /// `PushSubscription` hands out: the endpoint, and the keys `p256dh`
    /// and `auth` in base64url.
    ///
    /// A key is read without its padding where it was written with it, as
    /// some stores write it back: the bytes are the same.
    ///
    /// # Errors
    ///
    /// [`Kind::Endpoint`] where the endpoint is not one, and then
    /// [`Kind::Keys`] where `p256dh` is not an uncompressed point or `auth`
    /// not 16 bytes, each in base64url.
    pub fn from_base64url(
        endpoint: &str,
        p256dh: &str,
        auth: &Secret<String>,
    ) -> Result<Self, Error> {
        let endpoint = Endpoint::new(endpoint)?;
        let public = AgreementPublicKey::from_base64url(unpadded(p256dh)).map_err(Error::keys)?;
        // The bare text is moved into a secret of its own, which zeroes it.
        let bare = unpadded(auth.expose()).to_owned();
        let bare: Secret<String> = auth.derived(bare);
        let auth = AuthSecret::from_base64url(&bare).map_err(Error::keys)?;
        Ok(Self::new(
            endpoint,
            lunarlight_crypto::Subscription::new(public, auth),
        ))
    }

    /// The subscription a browser's `PushSubscription.toJSON()` writes:
    /// an object whose `endpoint` is the endpoint and whose `keys` hold
    /// `p256dh` and `auth`. Every other member, such as `expirationTime`,
    /// is passed over. The secret is held under the name `auth`.
    ///
    /// # Errors
    ///
    /// [`Kind::Subscription`] where the JSON is longer than
    /// [`MOST_SUBSCRIPTION_BYTES`], is not an object, names a member twice
    /// at any depth, or has no `endpoint`, `keys.p256dh` or `keys.auth` as
    /// text, and then the errors of [`from_base64url`](Self::from_base64url).
    ///
    /// It is read by `json`'s reader of a stranger's text: of two members
    /// with one name `serde_json` keeps the later and other readers the
    /// first, so a subscription that has one would be sent to one endpoint
    /// here and to another by a reader beside it.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        let refused = || Error::new(Kind::Subscription);
        if json.len() > MOST_SUBSCRIPTION_BYTES {
            return Err(refused());
        }
        let written = std::str::from_utf8(json).map_err(|_| refused())?;
        let within = lunarlight_json::Limits::new().bytes(MOST_SUBSCRIPTION_BYTES);
        let Ok(Value::Object(mut object)) = strict::unique::<Value>(written, within, Mark::Refused)
        else {
            return Err(refused());
        };
        let endpoint = text(&mut object, "endpoint").ok_or_else(refused)?;
        let Some(Value::Object(mut keys)) = object.remove("keys") else {
            return Err(refused());
        };
        let p256dh = text(&mut keys, "p256dh").ok_or_else(refused)?;
        let auth = text(&mut keys, AUTH).ok_or_else(refused)?;
        Self::from_base64url(&endpoint, &p256dh, &Secret::named(AUTH, auth))
    }

    /// The same subscription, where its endpoint is at one of the push
    /// services browsers subscribe through, as
    /// [`Endpoint::service`] says. An endpoint comes from a stranger, and
    /// the application posts to it for as long as the subscription lives,
    /// so one at any other host is refused before it is stored.
    ///
    /// # Errors
    ///
    /// [`Kind::Service`] where the endpoint is at no push service that is
    /// known.
    pub fn known(self) -> Result<Self, Error> {
        match self.endpoint.service() {
            Some(_) => Ok(self),
            None => Err(Error::new(Kind::Service)),
        }
    }

    /// Where the browser takes its pushes.
    #[must_use]
    pub const fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    /// The keys a push to it is sealed for.
    #[must_use]
    pub const fn keys(&self) -> &lunarlight_crypto::Subscription {
        &self.keys
    }
}

/// The text of the member `name`, taken out of `object`, where it is text.
fn text(object: &mut Map<String, Value>, name: &str) -> Option<String> {
    match object.remove(name) {
        Some(Value::String(text)) => Some(text),
        _ => None,
    }
}

/// `text` without the one or two `=` that pad base64 at its end. Base64
/// pads with no more, so a third is no padding, and is left for the key to
/// be refused by.
fn unpadded(text: &str) -> &str {
    let once = text.strip_suffix('=').unwrap_or(text);
    once.strip_suffix('=').unwrap_or(once)
}

#[cfg(test)]
mod tests;
