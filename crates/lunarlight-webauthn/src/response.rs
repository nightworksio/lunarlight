//! What a browser hands back: the JSON its `PublicKeyCredential.toJSON()`
//! writes, or the same parts given one by one.

use lunarlight_crypto::decode_base64url;
use serde_json::{Map, Value};

use crate::error::{Error, Kind};
use crate::record::{MOST_TRANSPORTS, is_transport};

/// The most bytes of a response's JSON read: an attestation with its
/// certificates, in base64url, with room to spare.
pub const MOST_RESPONSE_BYTES: usize = 128 * 1024;

/// A browser's answer to a registration: the passkey's id, the client
/// data, the attestation object, and what the browser said of the passkey
/// beside them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationResponse {
    pub(crate) id: Vec<u8>,
    pub(crate) client_data: Vec<u8>,
    pub(crate) attestation_object: Vec<u8>,
    pub(crate) transports: Vec<String>,
    pub(crate) discoverable: Option<bool>,
}

/// A browser's answer to an authentication: the passkey's id, the client
/// data, the authenticator data, the signature over both, and the user's
/// handle where the authenticator gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticationResponse {
    pub(crate) id: Vec<u8>,
    pub(crate) client_data: Vec<u8>,
    pub(crate) authenticator_data: Vec<u8>,
    pub(crate) signature: Vec<u8>,
    pub(crate) user_handle: Option<Vec<u8>>,
}

/// The members every response shares, read.
struct Shared<'a> {
    id: Vec<u8>,
    response: &'a Map<String, Value>,
    extensions: Option<&'a Map<String, Value>>,
}

/// The object `json` holds, where it is one of at most
/// [`MOST_RESPONSE_BYTES`].
fn object(json: &[u8]) -> Option<Value> {
    if json.len() > MOST_RESPONSE_BYTES {
        return None;
    }
    serde_json::from_slice::<Value>(json)
        .ok()
        .filter(Value::is_object)
}

/// What every response holds: `type`, which is `public-key`, `id` and
/// `rawId`, the same base64url, and `response`, an object; and
/// `clientExtensionResults`, where it is written, an object.
fn shared(value: &Value) -> Option<Shared<'_>> {
    let members = value.as_object()?;
    let id = members.get("id")?.as_str()?;
    if members.get("type")?.as_str()? != "public-key" || members.get("rawId")?.as_str()? != id {
        return None;
    }
    let extensions = match members.get("clientExtensionResults") {
        None => None,
        Some(results) => Some(results.as_object()?),
    };
    Some(Shared {
        id: decode_base64url(id).filter(|id| !id.is_empty())?,
        response: members.get("response")?.as_object()?,
        extensions,
    })
}

/// The bytes of the base64url member `name`.
fn bytes(members: &Map<String, Value>, name: &str) -> Option<Vec<u8>> {
    decode_base64url(members.get(name)?.as_str()?)
}

impl RegistrationResponse {
    /// The response a browser's `PublicKeyCredential.toJSON()` writes for a
    /// registration. Of what it says beside the passkey, the transports
    /// written as a transport's name is are kept, none twice and at most
    /// [`MOST_TRANSPORTS`], and whether the passkey can be found with no id
    /// named, from the `credProps` extension; every other member is passed
    /// over.
    ///
    /// # Errors
    ///
    /// [`Kind::Response`] where the JSON is longer than
    /// [`MOST_RESPONSE_BYTES`] or is not such a response: its `type` is not
    /// `public-key`, `id` and `rawId` differ, or a member is missing or is
    /// not of its type, bytes not in base64url without padding.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        Self::read(json).ok_or_else(|| Kind::Response.into())
    }

    /// The response `json` holds, where it holds one.
    fn read(json: &[u8]) -> Option<Self> {
        let value = object(json)?;
        let shared = shared(&value)?;
        let transports = match shared.response.get("transports") {
            None => Vec::new(),
            Some(listed) => kept(listed.as_array()?)?,
        };
        let discoverable = match shared
            .extensions
            .and_then(|results| results.get("credProps"))
        {
            None => None,
            Some(properties) => match properties.as_object()?.get("rk") {
                None => None,
                Some(rk) => Some(rk.as_bool()?),
            },
        };
        Some(Self {
            id: shared.id,
            client_data: bytes(shared.response, "clientDataJSON")?,
            attestation_object: bytes(shared.response, "attestationObject")?,
            transports,
            discoverable,
        })
    }

    /// The response of a passkey whose id is `id`, with this client data
    /// and attestation object, and nothing said beside them.
    #[must_use]
    pub fn new(id: &[u8], client_data: &[u8], attestation_object: &[u8]) -> Self {
        Self {
            id: id.to_vec(),
            client_data: client_data.to_vec(),
            attestation_object: attestation_object.to_vec(),
            transports: Vec::new(),
            discoverable: None,
        }
    }

    /// The passkey's id.
    #[must_use]
    pub fn id(&self) -> &[u8] {
        &self.id
    }
}

/// The transports of `listed` that are kept: each a text, those written
/// as a transport's name is, none twice, the first [`MOST_TRANSPORTS`].
fn kept(listed: &[Value]) -> Option<Vec<String>> {
    let mut kept: Vec<String> = Vec::new();
    for name in listed {
        let name = name.as_str()?;
        if is_transport(name) && kept.len() < MOST_TRANSPORTS && !kept.iter().any(|one| one == name)
        {
            kept.push(name.to_owned());
        }
    }
    Some(kept)
}

impl AuthenticationResponse {
    /// The response a browser's `PublicKeyCredential.toJSON()` writes for
    /// an authentication. A user handle that is `null` or empty is none, as
    /// an authenticator that keeps none writes it.
    ///
    /// # Errors
    ///
    /// [`Kind::Response`], as [`RegistrationResponse::from_json`] has it.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        Self::read(json).ok_or_else(|| Kind::Response.into())
    }

    /// The response `json` holds, where it holds one.
    fn read(json: &[u8]) -> Option<Self> {
        let value = object(json)?;
        let shared = shared(&value)?;
        let user_handle = match shared.response.get("userHandle") {
            None | Some(Value::Null) => None,
            Some(handle) => {
                Some(decode_base64url(handle.as_str()?)?).filter(|handle| !handle.is_empty())
            }
        };
        Some(Self {
            id: shared.id,
            client_data: bytes(shared.response, "clientDataJSON")?,
            authenticator_data: bytes(shared.response, "authenticatorData")?,
            signature: bytes(shared.response, "signature")?,
            user_handle,
        })
    }

    /// The response of a passkey whose id is `id`, with these parts, and a
    /// user handle where the authenticator gave one.
    #[must_use]
    pub fn new(
        id: &[u8],
        client_data: &[u8],
        authenticator_data: &[u8],
        signature: &[u8],
        user_handle: Option<&[u8]>,
    ) -> Self {
        Self {
            id: id.to_vec(),
            client_data: client_data.to_vec(),
            authenticator_data: authenticator_data.to_vec(),
            signature: signature.to_vec(),
            user_handle: user_handle
                .filter(|handle| !handle.is_empty())
                .map(<[u8]>::to_vec),
        }
    }

    /// The passkey's id, which its record is looked up by.
    #[must_use]
    pub fn id(&self) -> &[u8] {
        &self.id
    }

    /// The handle of the user the passkey says it belongs to, where it
    /// says, which a sign-in that named no passkey looks the user up by.
    #[must_use]
    pub fn user_handle(&self) -> Option<&[u8]> {
        self.user_handle.as_deref()
    }
}

#[cfg(test)]
mod tests;
