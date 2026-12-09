//! The claims of a JWT, read without its signature checked.
//!
//! What reads them here only learns what the token says of itself, to
//! check an ID token names the audience asked or to find the run a runtime
//! token is for. Whether to trust it is the party's that takes it.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Map, Value};

/// The claims of `token`, where it is a compact JWS of three parts in
/// base64url without padding, whose header and claims are JSON objects and
/// whose signature is not empty.
pub(crate) fn of(token: &str) -> Option<Map<String, Value>> {
    let mut parts = token.split('.');
    let (Some(header), Some(claims), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let object = |part: &str| match URL_SAFE_NO_PAD
        .decode(part)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    {
        Some(Value::Object(object)) => Some(object),
        _ => None,
    };
    object(header)?;
    let signed = !signature.is_empty() && URL_SAFE_NO_PAD.decode(signature).is_ok();
    object(claims).filter(|_| signed)
}
