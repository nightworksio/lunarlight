//! Proofs signed and verified through the ports by a library, held to the
//! proof the W3C publishes for the cryptosuite.

use std::future::ready;

use lunarlight_crypto::{Jwk, PrivateKey, PublicKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_json::Limits;
use lunarlight_testkit::FakeRandom;
use lunarlight_testkit::vectors::unhex;

use super::*;
use crate::proof::tests::{METHOD_ID, SIGNATURE_HEX, SIGNED, UNSIGNED, options};
use crate::proof::{shown, unproved};
use crate::testing::now;

/// The key pair of the W3C's test vectors, which they write as Multikeys.
fn pair() -> Jwk {
    Jwk::read(
        br#"{"kty":"OKP","crv":"Ed25519","x":"sA2Nk45_dz1RVlqtNqYj9TRPf10ZYPnPPo4SYg6igQ8","d":"yW756hDF5BTEcXI6_53nLDX6W3D66X6IMuysfS4rjtY"}"#,
    )
    .unwrap()
}

/// Another key pair: RFC 8037's.
fn other() -> Jwk {
    Jwk::read(
        br#"{"kty":"OKP","crv":"Ed25519","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo","d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A"}"#,
    )
    .unwrap()
}

#[test]
fn the_w3c_s_key_signs_the_w3c_s_document_as_the_w3c_does() {
    let pair = pair();
    let ready = unproved(UNSIGNED, &options(METHOD_ID), Limits::default()).unwrap();
    let proved = now(ready.sign(
        &RustCrypto::new(FakeRandom::seeded(7)),
        pair.signing().unwrap(),
    ))
    .unwrap();
    assert_eq!(proved, ready.proved(&unhex(SIGNATURE_HEX).unwrap()));
    let shown = shown(&proved, Limits::default()).unwrap();
    assert_eq!(
        now(shown.verify(&RustCrypto::new(FakeRandom::seeded(7)), pair.verifying())),
        Ok(true)
    );
}

#[test]
fn the_w3c_s_proof_holds_by_its_key_and_by_no_other() {
    let read = shown(SIGNED, Limits::default()).unwrap();
    let pure = RustCrypto::new(FakeRandom::seeded(7));
    assert_eq!(now(read.verify(&pure, pair().verifying())), Ok(true));
    assert_eq!(now(read.verify(&pure, other().verifying())), Ok(false));
    // A document changed after it was proved is not the one the key
    // signed.
    let changed = SIGNED.replace("Alumni Credential", "Alumna Credential");
    let read = shown(&changed, Limits::default()).unwrap();
    assert_eq!(now(read.verify(&pure, pair().verifying())), Ok(false));
    // And neither is a proof whose options changed.
    let changed = SIGNED.replace("assertionMethod", "authentication");
    let read = shown(&changed, Limits::default()).unwrap();
    assert_eq!(now(read.verify(&pure, pair().verifying())), Ok(false));
}

/// A signer that answers what it is told to, whatever it is asked.
struct Answers(Result<Vec<u8>, CryptoError>);

impl Signer for Answers {
    fn sign(
        &self,
        algorithm: Algorithm,
        _key: SigningKey<'_>,
        _message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        assert_eq!(algorithm, Algorithm::Ed25519);
        ready(self.0.clone())
    }

    fn public(
        &self,
        _key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(Err(CryptoError::Refused { name: None }))
    }
}

#[test]
fn a_signer_s_refusal_and_a_signature_of_another_length_are_no_proof() {
    let pair = pair();
    let key = pair.signing().unwrap();
    let ready = unproved("{}", &options(METHOD_ID), Limits::default()).unwrap();
    let unsupported = CryptoError::Unsupported {
        algorithm: Algorithm::Ed25519,
    };
    assert_eq!(
        now(ready.sign(&Answers(Err(unsupported.clone())), key)),
        Err(unsupported)
    );
    for length in [0, 63, 65] {
        assert_eq!(
            now(ready.sign(&Answers(Ok(vec![7; length])), key)),
            Err(CryptoError::Refused { name: None }),
            "{length}"
        );
    }
    assert_eq!(
        now(ready.sign(&Answers(Ok(vec![7; 64])), key)),
        Ok(ready.proved(&[7; 64]))
    );
    // The refusal names the secret the key was read from.
    let named = lunarlight_secret::Secret::named(
        "PROOF_KEY",
        r#"{"kty":"OKP","crv":"Ed25519","x":"sA2Nk45_dz1RVlqtNqYj9TRPf10ZYPnPPo4SYg6igQ8","d":"yW756hDF5BTEcXI6_53nLDX6W3D66X6IMuysfS4rjtY"}"#.to_owned(),
    );
    let named = Jwk::read_secret(&named).unwrap();
    assert_eq!(
        now(ready.sign(&Answers(Ok(Vec::new())), named.signing().unwrap())),
        Err(CryptoError::Refused {
            name: Some("PROOF_KEY".to_owned())
        })
    );
}

#[test]
fn a_key_of_another_kind_is_refused_by_the_verifier() {
    let read = shown(SIGNED, Limits::default()).unwrap();
    let shared = lunarlight_crypto::SharedKey::new(lunarlight_secret::Secret::new(vec![1; 32]));
    let shared = shared.unwrap();
    assert!(matches!(
        now(read.verify(
            &RustCrypto::new(FakeRandom::seeded(7)),
            VerifyingKey::Shared(&shared)
        )),
        Err(CryptoError::WrongKey { .. })
    ));
}
