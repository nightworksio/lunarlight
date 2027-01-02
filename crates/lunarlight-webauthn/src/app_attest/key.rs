//! What a server keeps of an app's key once App Attest vouched for it.

use lunarlight_crypto::{Curve, Digest, PublicKey};
use lunarlight_encoding::{decode_base64url, encode_base64url};
use serde_json::{Map, Value, json};

use super::{Environment, is_app_id};
use crate::error::{Error, Kind};
use crate::record::MOST_RECORD_BYTES;

/// An app's key as a server keeps it: its id, the SHA-256 of its point;
/// the key itself, a P-256 point; the App ID and the environment it was
/// attested for; and the counter as its last assertion left it.
///
/// It holds no secret: the private half never leaves the device's Secure
/// Enclave. It is written as JSON, the same in every language, by
/// [`AppKey::to_json`], and read back by [`AppKey::from_json`]; an
/// assertion answers it with its counter brought up to date, which the
/// caller keeps in its place. Apple asks a server to keep one key for
/// each device of each user, and to take no key that another user
/// already holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppKey {
    key_id: [u8; 32],
    point: Vec<u8>,
    key: PublicKey,
    app_id: String,
    environment: Environment,
    counter: u32,
}

impl AppKey {
    /// The key of `key_id` whose point is `point`, read as `key`, attested
    /// for `app_id` in `environment`, which has signed nothing yet.
    pub(super) fn new(
        key_id: [u8; 32],
        point: &[u8],
        key: PublicKey,
        app_id: &str,
        environment: Environment,
    ) -> Self {
        Self {
            key_id,
            point: point.to_vec(),
            key,
            app_id: app_id.to_owned(),
            environment,
            counter: 0,
        }
    }

    /// The same key, its counter at `counter`.
    pub(super) fn counted(&self, counter: u32) -> Self {
        Self {
            counter,
            ..self.clone()
        }
    }

    /// The key's id, which the app names it by: the SHA-256 of its point.
    #[must_use]
    pub const fn key_id(&self) -> &[u8; 32] {
        &self.key_id
    }

    /// The key, a P-256 point, which checks its assertions.
    #[must_use]
    pub const fn public_key(&self) -> &PublicKey {
        &self.key
    }

    /// The App ID of the app it was attested for.
    #[must_use]
    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    /// The environment it was attested in.
    #[must_use]
    pub const fn environment(&self) -> Environment {
        self.environment
    }

    /// The counter, as its last assertion left it, or 0 before any.
    #[must_use]
    pub const fn counter(&self) -> u32 {
        self.counter
    }

    /// The key as JSON: an object of its members by name, in the order of
    /// their names, its id and its point in base64url.
    #[must_use]
    pub fn to_json(&self) -> String {
        json!({
            "app_id": self.app_id,
            "counter": self.counter,
            "environment": self.environment.name(),
            "key": encode_base64url(&self.point),
            "key_id": encode_base64url(&self.key_id),
        })
        .to_string()
    }

    /// The key [`to_json`](Self::to_json) wrote. A member it does not
    /// write is passed over.
    ///
    /// # Errors
    ///
    /// [`Kind::AppKey`] where the JSON is longer than
    /// [`MOST_RECORD_BYTES`](crate::MOST_RECORD_BYTES), lacks a member or
    /// holds one that is not of its type, its App ID is not one, its
    /// environment is not one there is, its key is not a P-256 point
    /// written uncompressed, or its id is not the SHA-256 of that point.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        if json.len() > MOST_RECORD_BYTES {
            return Err(Kind::AppKey.into());
        }
        let value: Value = crate::encoding::json(json).ok_or(Kind::AppKey)?;
        let members = value.as_object().ok_or(Kind::AppKey)?;
        read(members).ok_or_else(|| Kind::AppKey.into())
    }
}

/// The key `members` write, where each is of its type and they agree.
fn read(members: &Map<String, Value>) -> Option<AppKey> {
    let app_id = members
        .get("app_id")?
        .as_str()
        .filter(|app_id| is_app_id(app_id))?;
    let counter = u32::try_from(members.get("counter")?.as_u64()?).ok()?;
    let environment = Environment::named(members.get("environment")?.as_str()?)?;
    let written = decode_base64url(members.get("key")?.as_str()?)?;
    let key = PublicKey::ec(Curve::P256, &written).ok()?;
    let key_id = decode_base64url(members.get("key_id")?.as_str()?)?;
    let key_id = <[u8; 32]>::try_from(key_id).ok()?;
    if key_id != *Digest::of(&written).as_bytes() {
        return None;
    }
    Some(AppKey {
        key_id,
        point: written,
        key,
        app_id: app_id.to_owned(),
        environment,
        counter,
    })
}
