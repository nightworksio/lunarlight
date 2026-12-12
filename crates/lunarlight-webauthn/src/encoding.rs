//! An AAGUID as the text of a UUID in lower case. Bytes in Web
//! Authentication's JSON are written in base64url without padding by
//! `lunarlight_crypto::encode_base64url`, and read back by
//! `lunarlight_crypto::decode_base64url`, in that one spelling alone.

use lunarlight_http::idempotency::{uuid_bytes, uuid_text};

/// The AAGUID the text of a UUID in lower case writes: the one spelling
/// `lunarlight-http`'s `uuid_text` writes it in, so that no AAGUID is
/// kept as two texts.
pub(crate) fn from_uuid(text: &str) -> Option<[u8; 16]> {
    uuid_bytes(text).filter(|bytes| uuid_text(bytes) == text)
}

#[cfg(test)]
mod tests;
