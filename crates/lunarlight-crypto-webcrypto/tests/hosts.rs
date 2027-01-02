//! What each port answers on a host whose WebCrypto lacks what it is asked
//! for, in Node: a host without WebCrypto at all, one without Ed25519, and
//! one that refuses an Ed25519 point. Node's own `crypto` is set aside for
//! a test and put back after it, so each test here sees the host it names.

// A `wasm_bindgen_test` is a test that clippy does not tell from other code,
// so the crate says it is one.
#![cfg(test)]
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

use lunarlight_crypto::{
    AgreementPrivateKey, Algorithm, AuthSecret, Coding, CryptoError, KeyAgreement as _, KeyKind,
    PrivateKey, PushSealer as _, Sealer as _, Sealing, SharedKey, Signer as _, SigningKey,
    Subscription, Verifier as _, VerifyingKey,
};
use lunarlight_crypto_webcrypto::WebCrypto;
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen(inline_js = r#"
// The bytes a call was handed, as they were then and as they are now.
const handed = [];

// Sets Node's `crypto` aside for a host that `kind` names, and answers what
// puts it back: `none`, no WebCrypto at all; `without-ed25519`, one whose
// importKey does not carry Ed25519; `refusing-ed25519`, one whose importKey
// refuses every Ed25519 key; `keeping`, Node's own, which keeps the bytes
// importKey, sign and encrypt are handed, for `kept` to answer.
export function host(kind) {
  const kept = Object.getOwnPropertyDescriptor(globalThis, "crypto");
  const real = globalThis.crypto;
  let crypto;
  if (kind === "none") {
    crypto = undefined;
  } else {
    const named = kind === "without-ed25519" ? "NotSupportedError" : "DataError";
    const keep = (bytes) => {
      if (kind === "keeping") handed.push([bytes.slice(), bytes]);
    };
    const subtle = {};
    for (const name of ["exportKey", "verify", "decrypt", "deriveBits", "deriveKey"]) {
      subtle[name] = (...given) => real.subtle[name](...given);
    }
    for (const name of ["sign", "encrypt"]) {
      subtle[name] = (algorithm, key, data) => {
        keep(data);
        return real.subtle[name](algorithm, key, data);
      };
    }
    subtle.importKey = (format, data, algorithm, ...rest) => {
      const name = typeof algorithm === "string" ? algorithm : algorithm.name;
      if (name === "Ed25519" && kind !== "keeping") {
        return Promise.reject(new DOMException("asked of a test's host", named));
      }
      keep(data);
      return real.subtle.importKey(format, data, algorithm, ...rest);
    };
    crypto = { subtle };
  }
  Object.defineProperty(globalThis, "crypto", { value: crypto, configurable: true, writable: true });
  return () => Object.defineProperty(globalThis, "crypto", kept);
}

// Whether the host kept bytes, each of which held something when it was
// handed over and is all zero now.
export function wiped() {
  return handed.length > 0 && handed.every(([then, now]) => then.some((byte) => byte !== 0) && now.every((byte) => byte === 0));
}
"#)]
extern "C" {
    fn host(kind: &str) -> js_sys::Function;
    fn wiped() -> bool;
}

/// Node's own `crypto`, put back when this is dropped.
struct Host(js_sys::Function);

impl Host {
    /// The host `kind` names, in place of Node's own.
    fn of(kind: &str) -> Self {
        Self(host(kind))
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        assert!(self.0.call0(&JsValue::NULL).is_ok());
    }
}

/// An Ed25519 key of the seed 3 repeated.
fn ed25519() -> PrivateKey {
    PrivateKey::from_ed25519(&Secret::new(vec![3; 32])).unwrap()
}

/// A key of HMAC and of sealing.
fn shared() -> SharedKey {
    SharedKey::new(Secret::new(vec![7; 32])).unwrap()
}

/// `plain` sealed in the earlier form under [`shared`] for `p`, bound to
/// `b`, by Node's OpenSSL.
const EARLIER: [u8; 33] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x1e, 0xca, 0xe2, 0x57,
    0xa8, 0x35, 0xcc, 0xfe, 0x30, 0x0f, 0xd5, 0x2a, 0xef, 0x20, 0x7b, 0x28, 0xaa, 0x94, 0xdf, 0x1b,
    0xc5,
];

/// A private key of agreement.
fn agreeing() -> AgreementPrivateKey {
    AgreementPrivateKey::new(&Secret::new(vec![1; 32])).unwrap()
}

/// The `auth` secret of a push subscription.
fn auth() -> AuthSecret {
    AuthSecret::new(&Secret::new(vec![9; 16])).unwrap()
}

#[wasm_bindgen_test]
async fn a_host_without_webcrypto_signs_checks_seals_and_agrees_nothing() {
    let crypto = WebCrypto::new(FakeRandom::seeded(5));
    let point = crypto.agreement_public(&agreeing()).await.unwrap();
    let subscription = Subscription::new(point, auth());
    let sealed = crypto
        .seal(&shared(), Sealing::new("p", b"b"), b"plain")
        .await
        .unwrap();
    let pushed = crypto.seal_push(&subscription, b"plain", 0).await.unwrap();
    let coded = crypto
        .seal_coded(&shared(), Coding::new(4096, b""), b"plain")
        .await
        .unwrap();
    let earlier = crypto
        .open_earlier(&shared(), Sealing::new("p", b"b"), &EARLIER)
        .await
        .unwrap();
    assert_eq!(earlier.expose().as_slice(), b"plain");
    let _none = Host::of("none");
    let hmac = Algorithm::HmacSha256;
    let key = shared();
    assert_eq!(
        crypto.sign(hmac, SigningKey::Shared(&key), b"m").await,
        Err(CryptoError::Unsupported { algorithm: hmac })
    );
    assert_eq!(
        crypto
            .verify(hmac, VerifyingKey::Shared(&key), b"m", &[0; 32])
            .await,
        Err(CryptoError::Unsupported { algorithm: hmac })
    );
    assert!(matches!(
        crypto.public(&ed25519()).await,
        Err(CryptoError::UnsupportedKey {
            kind: KeyKind::Ed25519,
            ..
        })
    ));
    let sealing = Sealing::new("p", b"b");
    assert!(matches!(
        crypto.seal(&key, sealing, b"plain").await,
        Err(CryptoError::Unsealable { .. })
    ));
    assert!(matches!(
        crypto.open(&key, sealing, &sealed).await,
        Err(CryptoError::Unsealed { .. })
    ));
    assert!(matches!(
        crypto.open_earlier(&key, sealing, &EARLIER).await,
        Err(CryptoError::Unsealed { .. })
    ));
    assert!(matches!(
        crypto.agree(&agreeing(), &point).await,
        Err(CryptoError::Refused { .. })
    ));
    assert!(matches!(
        crypto.seal_push(&subscription, b"plain", 0).await,
        Err(CryptoError::Unsealable { .. })
    ));
    assert!(matches!(
        crypto.open_push(&agreeing(), &auth(), &pushed).await,
        Err(CryptoError::Unsealed { .. })
    ));
    assert!(matches!(
        crypto
            .seal_coded(&key, Coding::new(4096, b""), b"plain")
            .await,
        Err(CryptoError::Unsealable { .. })
    ));
    assert!(matches!(
        crypto.open_coded(&key, &coded).await,
        Err(CryptoError::Unsealed { .. })
    ));
}

#[wasm_bindgen_test]
async fn a_host_without_ed25519_answers_it_as_unsupported() {
    let crypto = WebCrypto::verifying();
    let key = ed25519();
    let signature = crypto
        .sign(Algorithm::Ed25519, SigningKey::Private(&key), b"m")
        .await
        .unwrap();
    let half = crypto.public(&key).await.unwrap();
    let _without = Host::of("without-ed25519");
    let unsupported = Err(CryptoError::Unsupported {
        algorithm: Algorithm::Ed25519,
    });
    assert_eq!(
        crypto
            .verify(Algorithm::Ed25519, (&half).into(), b"m", &signature)
            .await,
        unsupported
    );
    assert_eq!(
        crypto
            .sign(Algorithm::Ed25519, SigningKey::Private(&key), b"m")
            .await,
        Err(CryptoError::Unsupported {
            algorithm: Algorithm::Ed25519
        })
    );
    assert!(matches!(
        crypto.public(&key).await,
        Err(CryptoError::UnsupportedKey {
            kind: KeyKind::Ed25519,
            ..
        })
    ));
}

#[wasm_bindgen_test]
async fn a_point_the_host_refuses_signed_nothing() {
    let crypto = WebCrypto::verifying();
    let key = ed25519();
    let signature = crypto
        .sign(Algorithm::Ed25519, SigningKey::Private(&key), b"m")
        .await
        .unwrap();
    let half = crypto.public(&key).await.unwrap();
    let _refusing = Host::of("refusing-ed25519");
    assert_eq!(
        crypto
            .verify(Algorithm::Ed25519, (&half).into(), b"m", &signature)
            .await,
        Ok(false)
    );
    assert!(matches!(
        crypto
            .sign(Algorithm::Ed25519, SigningKey::Private(&key), b"m")
            .await,
        Err(CryptoError::Refused { .. })
    ));
}

#[wasm_bindgen_test]
async fn the_host_s_copy_of_a_secret_is_zeroed_once_it_has_taken_it() {
    let crypto = WebCrypto::new(FakeRandom::seeded(5));
    let key = shared();
    let _keeping = Host::of("keeping");
    let sealed = crypto.seal(&key, Sealing::new("p", b"b"), b"plain").await;
    let signed = crypto
        .sign(Algorithm::HmacSha256, SigningKey::Shared(&key), b"m")
        .await;
    let ed25519 = ed25519();
    let made = crypto
        .sign(Algorithm::Ed25519, SigningKey::Private(&ed25519), b"m")
        .await;
    assert!(sealed.is_ok() && signed.is_ok() && made.is_ok());
    assert!(wiped());
}
