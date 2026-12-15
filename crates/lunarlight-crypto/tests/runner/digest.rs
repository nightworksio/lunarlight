//! What `parts/`, `digest/`, `hash/`, `hmac/` and `hmac-holds/` answer, as
//! the head of the runner writes each.

use lunarlight_crypto::{Digest, Framing, Hash, Parts, SharedKey};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::{hex, text, unhex};

/// The digest of `parts/`, whole and half.
pub(super) fn parts(input: &Value) -> Value {
    let framing = Framing::named(text(&input["framing"])).unwrap();
    let mut parts = match input["tag"].as_str() {
        Some(tag) => Parts::new(framing, tag),
        None => Parts::untagged(framing),
    };
    for part in input["parts"].as_array().unwrap() {
        parts.push(text(part));
    }
    written(&parts.digest())
}

/// The digest of `digest/`.
pub(super) fn of_bytes(input: &Value) -> Value {
    let digest = match input.get("hex") {
        Some(written) => Digest::of(unhex(written)),
        None => Digest::of(text(&input["text"])),
    };
    written(&digest)
}

/// The digest of `hash/`, by the hash it names, or nothing where no hash
/// has the name.
pub(super) fn hashed(input: &Value) -> Value {
    let Some(hash) = Hash::named(text(&input["hash"])) else {
        return Value::Null;
    };
    let bytes = match input.get("hex") {
        Some(written) => unhex(written),
        None => text(&input["text"]).as_bytes().to_vec(),
    };
    json!(hex(&hash.digest(&bytes)))
}

/// The hash, the key and the message of `hmac/` and `hmac-holds/`, or the
/// kind of the refusal of the key.
fn keyed(input: &Value) -> Result<(Hash, SharedKey, Vec<u8>), &'static str> {
    let hash = Hash::named(text(&input["hash"])).unwrap();
    let key = SharedKey::new(Secret::new(unhex(&input["key"]))).map_err(|error| error.kind())?;
    let message = match input.get("hex") {
        Some(written) => unhex(written),
        None => text(&input["text"]).as_bytes().to_vec(),
    };
    Ok((hash, key, message))
}

/// The HMAC of `hmac/`, cut to `length` bytes where the vector says so.
pub(super) fn hmac(input: &Value) -> Result<Value, &'static str> {
    let (hash, key, message) = keyed(input)?;
    let mut tag = lunarlight_crypto::hmac(&key, hash, &message);
    assert_eq!(tag.len(), hash.length());
    if let Some(length) = input.get("length") {
        tag.truncate(usize::try_from(length.as_u64().unwrap()).unwrap());
    }
    Ok(json!(hex(&tag)))
}

/// Whether the tag of `hmac-holds/` is the HMAC.
pub(super) fn hmac_holds(input: &Value) -> Result<Value, &'static str> {
    let (hash, key, message) = keyed(input)?;
    let tag = unhex(&input["tag"]);
    Ok(json!(lunarlight_crypto::hmac_holds(
        &key, hash, &message, &tag
    )))
}

/// A digest as `parts/` and `digest/` write one, whole and half.
fn written(digest: &Digest) -> Value {
    json!({ "hex": digest.hex(), "half": digest.half_hex() })
}
