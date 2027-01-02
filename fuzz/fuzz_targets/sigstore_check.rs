//! `lunarlight_sigstore` reads any trusted root, bundle and annotation, and
//! checks any bundle made of them, without ever stopping the process.
//!
//! The verifier takes every signature, so a check goes as far as the bytes
//! let it. The same bytes are a bundle and a root of their own, and stand in
//! a published bundle in turn as each part that is not JSON: its
//! certificate, its timestamp, its log's entry, the entry's checkpoint and
//! what was signed. What is taken was signed by the identity expected, at a
//! time that is known and not after now.

#![no_main]

use std::collections::BTreeMap;
use std::future::{Future, ready};

use jiff::Timestamp;
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};
use lunarlight_encoding::encode_base64;
use lunarlight_sigstore::{Artifact, Bundle, Check, Expected, Rule, TrustedRoot, Verified};
use lunarlight_testkit::answered;
use serde_json::{Value, json};

/// The trusted root of Sigstore's public instance, and a bundle its logs
/// and authorities vouch for.
const ROOT: &str =
    include_str!("../../crates/lunarlight-sigstore/tests/fixtures/public-good.root.json");
const BUNDLE: &str = include_str!(
    "../../crates/lunarlight-sigstore/tests/fixtures/provenance-rekor-v2.sigstore.json"
);

/// Who signed that bundle.
const ISSUER: &str = "https://accounts.google.com";
const SUBJECT: &str = "untrusted-sa@sigstore-conformance.iam.gserviceaccount.com";

/// Where the published bundle holds bytes in base64.
const BYTES: [&str; 5] = [
    "/verificationMaterial/certificate/rawBytes",
    "/verificationMaterial/timestampVerificationData/rfc3161Timestamps/0/signedTimestamp",
    "/verificationMaterial/tlogEntries/0/canonicalizedBody",
    "/dsseEnvelope/payload",
    "/dsseEnvelope/signatures/0/sig",
];

/// Where it holds the checkpoint, a text.
const CHECKPOINT: &str = "/verificationMaterial/tlogEntries/0/inclusionProof/checkpoint/envelope";

/// A verifier that takes every signature.
struct Taking;

impl Verifier for Taking {
    fn verify(
        &self,
        _: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Ok(true))
    }
}

/// `bundle` checked against `root` in every way there is.
fn check(root: &TrustedRoot, bundle: &Bundle, data: &[u8]) {
    let expected = Expected::new(Rule::exactly(ISSUER), Rule::exactly(SUBJECT));
    let now = Timestamp::from_second(1_800_000_000).expect("a time");
    let strict = Check::new(root, &expected, now);
    let lenient = strict.without_a_log().without_certificate_transparency();
    let artifact = Artifact::of(data);
    let held = |verified: &Verified| {
        assert_eq!(verified.identity().issuer(), ISSUER);
        assert_eq!(verified.identity().subject(), SUBJECT);
        assert!(!verified.times().is_empty());
        assert!(verified.times().iter().all(|at| *at <= now));
    };
    for check in [strict, lenient] {
        let message = answered(check.message(&Taking, bundle, data)).expect("nothing waits");
        if let Ok(verified) = message {
            held(&verified);
        }
        let image = answered(check.image(&Taking, bundle, data, &artifact));
        if let Ok(verified) = image.expect("nothing waits") {
            held(&verified);
        }
        let statement = answered(check.statement(&Taking, bundle, &artifact));
        if let Ok(attested) = statement.expect("nothing waits") {
            held(attested.verified());
            let _ = attested.statement().provenance();
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let root = TrustedRoot::from_json(ROOT.as_bytes()).expect("the published root");
    let published: Value = serde_json::from_str(BUNDLE).expect("the published bundle");
    if let Ok(own) = TrustedRoot::from_json(data) {
        let bundle = Bundle::from_json(BUNDLE.as_bytes()).expect("the published bundle");
        check(&own, &bundle, data);
    }
    if let Ok(bundle) = Bundle::from_json(data) {
        check(&root, &bundle, data);
    }
    let text = String::from_utf8_lossy(data);
    let places = BYTES.map(|place| (place, json!(encode_base64(data))));
    for (place, held) in places.into_iter().chain([(CHECKPOINT, json!(text))]) {
        let mut bundle = published.clone();
        *bundle.pointer_mut(place).expect("a part of the bundle") = held;
        let bundle = serde_json::to_vec(&bundle).expect("JSON");
        if let Ok(bundle) = Bundle::from_json(&bundle) {
            check(&root, &bundle, data);
        }
    }
    if let Ok(annotations) = serde_json::from_slice::<BTreeMap<String, String>>(data) {
        let read = [
            Bundle::from_cosign_signature(&annotations),
            Bundle::from_cosign_attestation(&annotations, data),
        ];
        for bundle in read.into_iter().flatten() {
            check(&root, &bundle, data);
        }
    }
    let _ = Rule::like(&text).map(|rule| rule.takes(&text));
});
