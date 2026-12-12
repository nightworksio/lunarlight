//! Bytes in base64url without padding, the one way Web Authentication's
//! JSON writes them, and an AAGUID as the text of a UUID in lower case.
//! The bytes are read back by `lunarlight_crypto::decode_base64url`, in
//! that one spelling alone.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lunarlight_http::idempotency::{uuid_bytes, uuid_text};

/// `bytes` in base64url without padding.
pub(crate) fn encoded(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// The AAGUID the text of a UUID in lower case writes: the one spelling
/// `lunarlight-http`'s `uuid_text` writes it in, so that no AAGUID is
/// kept as two texts.
pub(crate) fn from_uuid(text: &str) -> Option<[u8; 16]> {
    uuid_bytes(text).filter(|bytes| uuid_text(bytes) == text)
}

#[cfg(test)]
mod tests;
