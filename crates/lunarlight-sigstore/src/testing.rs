//! What the tests of several modules hold a bundle to.

use lunarlight_crypto_rustcrypto::RustCrypto;
use serde_json::Value;

/// A verifier of every algorithm a bundle is signed under.
pub(crate) fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying()
}

/// The trusted root of Sigstore's public instance.
pub(crate) const ROOT: &str = include_str!("../tests/fixtures/public-good.root.json");

/// A published bundle in Rekor v1, of version 0.3.
pub(crate) const BUNDLE: &str = include_str!("../tests/fixtures/message-p256.sigstore.json");

/// A published bundle in Rekor v2, with a timestamp.
pub(crate) const STAMPED: &str =
    include_str!("../tests/fixtures/provenance-rekor-v2.sigstore.json");

/// `json` with `edit` made to it.
pub(crate) fn edited(json: &str, edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value = serde_json::from_str(json).unwrap();
    edit(&mut value);
    serde_json::to_vec(&value).unwrap()
}
