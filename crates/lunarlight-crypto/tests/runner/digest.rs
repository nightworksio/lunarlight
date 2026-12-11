//! What `parts/`, `digest/` and `hash/` answer, as the head of the runner
//! writes each.

use lunarlight_crypto::{Digest, Framing, Hash, Parts};
use serde_json::{Value, json};

use super::{hex, text, unhex};

/// The digest of `parts/`, whole and half.
pub(super) fn parts(input: &Value) -> Value {
    let framing = Framing::from_name(text(&input["framing"])).unwrap();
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

/// The digest of `hash/`, by the hash it names.
pub(super) fn hashed(input: &Value) -> Value {
    let hash = Hash::from_name(text(&input["hash"])).unwrap();
    let bytes = match input.get("hex") {
        Some(written) => unhex(written),
        None => text(&input["text"]).as_bytes().to_vec(),
    };
    json!(hex(&hash.digest(&bytes)))
}

/// A digest as `parts/` and `digest/` write one, whole and half.
fn written(digest: &Digest) -> Value {
    json!({ "hex": digest.hex(), "half": digest.half_hex() })
}
