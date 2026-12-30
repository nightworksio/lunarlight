//! An AAGUID as the text of a UUID in lower case, and the JSON every text
//! of the crate is read from. Bytes in Web Authentication's JSON are
//! written in base64url without padding by
//! `lunarlight_encoding::encode_base64url`, and read back by
//! `lunarlight_encoding::decode_base64url`, in that one spelling alone.

use lunarlight_http::idempotency::{uuid_bytes, uuid_text};
use lunarlight_json::strict::{self, Mark};
use serde_json::Value;

use crate::party::MOST_CONFIGURATION_BYTES;

/// The AAGUID the text of a UUID in lower case writes: the one spelling
/// `lunarlight-http`'s `uuid_text` writes it in, so that no AAGUID is
/// kept as two texts.
pub(crate) fn from_uuid(text: &str) -> Option<[u8; 16]> {
    uuid_bytes(text).filter(|bytes| uuid_text(bytes) == text)
}

/// The JSON value `bytes` hold, read by `json`'s reader of a stranger's
/// text: a browser's client data, a response, a ceremony, a record and a
/// configuration alike.
///
/// Nothing where an object in it names a member twice, however deep and
/// however the name is escaped: `serde_json` keeps the later of the two and
/// other readers the first, so `{"origin":"https://evil","origin":"https://good"}`
/// would be one origin here and another to a reader beside it. Each caller
/// bounds the bytes by its own limit first and says why it refused them,
/// none more than a configuration's, so they are read within that, and as
/// deep as `serde_json` reads.
pub(crate) fn json(bytes: &[u8]) -> Option<Value> {
    let within = lunarlight_json::Limits::new().bytes(MOST_CONFIGURATION_BYTES);
    strict::unique(std::str::from_utf8(bytes).ok()?, within, Mark::Refused).ok()
}

#[cfg(test)]
mod tests;
