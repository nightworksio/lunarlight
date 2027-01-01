//! The suites every implementation of the crypto ports passes, and every
//! case of crypto's vectors of the ports, in Node, whose `crypto.subtle` is
//! a WebCrypto: what the module for a Worker runs inside workerd, run by
//! wasm-bindgen-test-runner. Mutation testing runs each mutant of the
//! crate's calls into WebCrypto against these (.cargo/mutants-wasm.toml),
//! as it cannot run each inside workerd in its time.
//!
//! Node reads the vectors from the files, as the script that starts workerd
//! does, so a vector added since the last build is answered with the others.

// A `wasm_bindgen_test` is a test that clippy does not tell from other code,
// so the crate says it is one.
#![cfg(test)]
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

#[path = "../examples/webcrypto_worker.rs"]
mod example;

use js_sys::{Array, Object, Reflect};
use lunarlight_crypto::{
    AgreementPrivateKey, Curve, KeyAgreement as _, P256_UNPAIRED_PKCS8_PREFIX, PrivateKey,
    PublicKey, Signer as _,
};
use lunarlight_crypto_webcrypto::WebCrypto;
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;
use lunarlight_testkit::hosted::CONFORMS;
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// The directories of crypto's vectors the ports answer, as the module
/// for a Worker reads them.
const PORTS: [&str; 11] = [
    "sign",
    "verify",
    "seal",
    "open",
    "agree",
    "agreement-public",
    "push-seal",
    "push-open",
    "coded-seal",
    "coded-open",
    "open-earlier",
];

#[wasm_bindgen]
extern "C" {
    /// Node's `fs`, as `process.getBuiltinModule` hands it out.
    type Fs;

    #[wasm_bindgen(js_namespace = process, js_name = getBuiltinModule)]
    fn builtin(name: &str) -> Fs;

    #[wasm_bindgen(method, catch, js_name = readdirSync)]
    fn read_dir(this: &Fs, path: &str, options: &Object) -> Result<Array, JsValue>;

    #[wasm_bindgen(method, catch, js_name = readFileSync)]
    fn read_file(this: &Fs, path: &str, encoding: &str) -> Result<String, JsValue>;
}

/// Every file under each directory of [`PORTS`], as its case and its
/// text, sorted as the script that starts workerd sorts them, written as
/// the JSON the module for a Worker reads.
fn cases() -> String {
    let fs = builtin("node:fs");
    let recursive = Object::new();
    assert!(Reflect::set(&recursive, &"recursive".into(), &true.into()).is_ok());
    let vectors = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/crypto");
    let mut cases = Vec::new();
    for port in PORTS {
        let directory = format!("{vectors}/{port}");
        let listed = fs.read_dir(&directory, &recursive);
        let mut names: Vec<String> = listed
            .map(|names| names.iter().filter_map(|name| name.as_string()).collect())
            .unwrap_or_default();
        names.sort();
        for name in names {
            let hidden = name.split('/').any(|part| part.starts_with('.'));
            let Some(case) = name.strip_suffix(".json").filter(|_| !hidden) else {
                continue;
            };
            let text = fs.read_file(&format!("{directory}/{name}"), "utf8");
            cases.push((format!("{port}/{case}"), text.unwrap_or_default()));
        }
    }
    serde_json::to_string(&cases).unwrap_or_default()
}

#[wasm_bindgen_test]
async fn webcrypto_passes_the_suites_and_the_vectors_in_node() {
    let said = example::worker::conformance(cases()).await;
    assert_eq!(said, CONFORMS);
}

#[wasm_bindgen_test]
fn webcrypto_shows_what_it_is_and_nothing_of_its_source() {
    let crypto = WebCrypto::new(FakeRandom::of(b"drawn".to_vec()));
    assert_eq!(format!("{crypto:?}"), "WebCrypto { .. }");
}

#[wasm_bindgen_test]
async fn the_public_half_of_a_p256_key_that_carries_none_is_read_from_its_jwk() {
    let crypto = WebCrypto::verifying();
    let scalar = [1; 32];
    let der = [P256_UNPAIRED_PKCS8_PREFIX.as_slice(), &scalar].concat();
    let key = PrivateKey::from_pkcs8(Secret::new(der)).unwrap();
    assert_eq!(key.carried(), None);
    let point = AgreementPrivateKey::new(&Secret::new(scalar.to_vec())).unwrap();
    let point = crypto.agreement_public(&point).await.unwrap();
    let expected = PublicKey::ec(Curve::P256, point.as_bytes()).unwrap();
    assert_eq!(crypto.public(&key).await, Ok(expected));
}
