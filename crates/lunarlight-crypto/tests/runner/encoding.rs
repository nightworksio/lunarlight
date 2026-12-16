//! What `base64/`, `base64url/` and `hex/` answer, as the head of the runner
//! writes each.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::{bytes, nothing_or, text, unhex};

/// The base64 of `base64/encode/`.
pub(super) fn base64(input: &Value) -> Value {
    json!(lunarlight_crypto::encode_base64(&unhex(&input["hex"])))
}

/// The bytes of `base64/decode/`, in hex.
pub(super) fn from_base64(input: &Value) -> Value {
    let read = lunarlight_crypto::decode_base64(text(&input["text"]));
    nothing_or(read.map(|bytes| super::hex(&bytes)))
}

/// The bytes of `base64/decode-into/`, in hex.
pub(super) fn into_base64(input: &Value) -> Value {
    into(input, lunarlight_crypto::decode_base64_into)
}

/// The bytes of `base64url/decode-into/`, in hex.
pub(super) fn into_base64url(input: &Value) -> Value {
    into(input, lunarlight_crypto::decode_base64url_into)
}

/// What `decode` writes into the bytes of room a `decode-into/` case gives
/// it, in hex, or `null` where it writes nothing. The room is filled with a
/// byte no case expects first, so a length answered past what was written
/// shows.
fn into(input: &Value, decode: fn(&str, &mut [u8]) -> Option<usize>) -> Value {
    let room = usize::try_from(input["room"].as_u64().unwrap()).unwrap();
    let mut room = vec![0xa5; room];
    let read = decode(text(&input["text"]), &mut room);
    nothing_or(read.map(|length| super::hex(&room[..length])))
}

/// The hex of `hex/encode/`.
pub(super) fn hex(input: &Value) -> Value {
    json!(lunarlight_crypto::encode_hex(&bytes(&input["base64"])))
}

/// The bytes of `hex/decode/`, in base64.
pub(super) fn from_hex(input: &Value) -> Value {
    let read = lunarlight_crypto::decode_hex(text(&input["text"]));
    nothing_or(read.map(|bytes| STANDARD.encode(bytes)))
}

/// Whether `hex/lower/`'s text is lower-case hex alone.
pub(super) fn lower_hex(input: &Value) -> Value {
    json!(lunarlight_crypto::is_lower_hex(text(&input["text"])))
}
