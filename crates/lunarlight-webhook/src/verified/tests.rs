//! A token `lunarlight-openid` checked, taken once as a delivery is,
//! through a store of the test's own, and released.

use std::future::{Future, ready};
use std::sync::Mutex;

use lunarlight_crypto::{JwkSet, PrivateKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::encode_base64url;
use lunarlight_openid::{IdToken, Rules};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered};
use serde_json::{Value, json};

use super::*;

const NOW: i64 = 1_800_000_000;

/// A store that remembers every id it is told, for as long as the test.
#[derive(Default)]
struct Remembered(Mutex<Vec<String>>);

impl Seen for Remembered {
    fn insert(
        &self,
        id: &str,
        _until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        let mut held = self.0.lock().unwrap();
        let new = !held.iter().any(|known| known == id);
        held.push(id.to_owned());
        ready(Ok(new))
    }

    fn release(&self, id: &str) -> impl Future<Output = Result<(), SeenError>> + Send {
        self.0.lock().unwrap().retain(|known| known != id);
        ready(Ok(()))
    }
}

/// A token whose claims are `claims`, signed with the Ed25519 key whose
/// seed is 32 sevens, and checked by rules that take it with that key.
fn checked(claims: &Value) -> IdToken {
    let mut der = vec![
        0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20,
    ];
    der.extend([7; 32]);
    let private = PrivateKey::from_pkcs8(Secret::new(der)).unwrap();
    let signer = RustCrypto::new(FakeRandom::seeded(7));
    let public = match signer.public_half(&private).unwrap().material() {
        lunarlight_crypto::Material::Ed25519(key) => key.to_vec(),
        _ => unreachable!("the key is an Ed25519 key"),
    };
    let part = |value: &Value| encode_base64url(&serde_json::to_vec(value).unwrap());
    let head = json!({ "alg": "EdDSA", "kid": "one" });
    let signed = format!("{}.{}", part(&head), part(claims));
    let signature = signer
        .signed(
            lunarlight_crypto::Algorithm::Ed25519,
            SigningKey::Private(&private),
            signed.as_bytes(),
        )
        .unwrap();
    let token = format!("{signed}.{}", encode_base64url(&signature));
    let key =
        json!({ "kty": "OKP", "crv": "Ed25519", "x": encode_base64url(&public), "kid": "one" });
    let keys = JwkSet::read(json!({ "keys": [key] }).to_string().as_bytes()).unwrap();
    let rules = Rules::new("https://token.actions.example", "https://hooks.example");
    let clock = StoppedClock::at(Timestamp::from_second(NOW).unwrap());
    let verifier = RustCrypto::verifying();
    answered(rules.check(&verifier, &token, &keys, &clock))
        .unwrap()
        .unwrap()
}

fn claims() -> Value {
    json!({
        "iss": "https://token.actions.example",
        "sub": "repo:org/plugin",
        "aud": "https://hooks.example",
        "exp": NOW + 300,
        "iat": NOW - 10,
    })
}

#[test]
fn a_token_is_a_delivery_presented_until_it_expires() {
    let token = checked(&claims());
    let verified = Verified::from(&token);
    assert_eq!(verified.scheme(), "openid");
    assert_eq!(verified.proof(), ProofKind::Presented);
    assert_eq!(verified.id(), Some(token.id()));
    assert!(token.id().starts_with("openid:"));
    assert_eq!(verified.until, Some(token.until()));
    // A token covers no body, and is checked with a key set.
    assert_eq!((verified.digest(), verified.key()), (None, None));
    assert!(!verified.vouches_for(b""));
}

#[test]
fn a_token_taken_once_is_refused_the_second_time() {
    let seen = Remembered::default();
    let now = Timestamp::from_second(NOW).unwrap();
    let once = Verified::from(&checked(&claims()));
    let kept = answered(once.clone().once(&seen, now)).unwrap().unwrap();
    assert_eq!(kept, once);
    let again = Verified::from(&checked(&claims()));
    assert_eq!(
        answered(again.clone().once(&seen, now)).unwrap().err(),
        Some(Refused::Replayed)
    );
    // Released, as a token whose handling failed is, it is taken again.
    answered(kept.release(&seen)).unwrap().unwrap();
    assert!(answered(again.once(&seen, now)).unwrap().is_ok());
    // Another token is another delivery.
    let other = checked(
        &json!({ "iss": "https://token.actions.example", "sub": "repo:org/other", "aud": "https://hooks.example", "exp": NOW + 300, "iat": NOW - 10 }),
    );
    assert!(
        answered(Verified::from(&other).once(&seen, now))
            .unwrap()
            .is_ok()
    );
}
