use lunarlight_crypto::{Cipher, Material};

use super::*;
use crate::testing::finished;

/// The Ed25519 key of RFC 8037 as PKCS#8.
const ED: &str = include_str!("../../fixtures/rfc8037-a-pkcs8.b64");
/// The EC key of RFC 7515 A.3, on P-256, as PKCS#8.
const EC: &str = include_str!("../../fixtures/rfc7515-a3-pkcs8.b64");
/// The RSA key of RFC 7515 A.2 as PKCS#8.
const RSA: &str = include_str!("../../fixtures/rfc7515-a2-pkcs8.b64");
/// The public half the Ed25519 key has outside a test.
const ED_PUBLIC: &str = include_str!("../../fixtures/rfc8037-a-spki.pem");

const MESSAGE: &[u8] = b"what is signed";

fn private(name: &str, body: &str) -> PrivateKey {
    let block = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        body.trim()
    );
    PrivateKey::from_pem(&Secret::named(name, block)).unwrap()
}

fn shared(byte: u8) -> SharedKey {
    SharedKey::new(Secret::named("SHARED", vec![byte; 32])).unwrap()
}

fn sign(crypto: &FakeCrypto, algorithm: Algorithm, key: SigningKey<'_>) -> Vec<u8> {
    finished(crypto.sign(algorithm, key, MESSAGE)).unwrap()
}

fn holds(algorithm: Algorithm, key: VerifyingKey<'_>, message: &[u8], signature: &[u8]) -> bool {
    finished(FakeCrypto::new().verify(algorithm, key, message, signature)).unwrap()
}

#[test]
fn a_signature_is_as_long_as_the_algorithm_makes_it() {
    let lengths: Vec<usize> = Algorithm::ALL.into_iter().map(signature_length).collect();
    assert_eq!(
        lengths,
        [
            32, 48, 64, 256, 256, 256, 256, 256, 256, 256, 64, 64, 96, 96, 64, 2420, 3309, 4627
        ]
    );
    let crypto = FakeCrypto::new();
    let key = shared(1);
    for algorithm in [Algorithm::HmacSha256, Algorithm::HmacSha384] {
        let signature = sign(&crypto, algorithm, SigningKey::from(&key));
        assert_eq!(signature.len(), signature_length(algorithm));
    }
}

#[test]
fn a_shared_key_checks_what_it_signed_and_nothing_else() {
    let crypto = FakeCrypto::new();
    let key = shared(1);
    let algorithm = Algorithm::HmacSha256;
    let signature = sign(&crypto, algorithm, SigningKey::from(&key));
    assert_eq!(signature, sign(&crypto, algorithm, SigningKey::from(&key)));
    assert!(holds(
        algorithm,
        VerifyingKey::from(&key),
        MESSAGE,
        &signature
    ));

    let other = shared(2);
    assert!(!holds(
        algorithm,
        VerifyingKey::from(&other),
        MESSAGE,
        &signature
    ));
    assert!(!holds(
        algorithm,
        VerifyingKey::from(&key),
        b"what is signed.",
        &signature
    ));
    assert!(!holds(algorithm, VerifyingKey::from(&key), MESSAGE, &[]));
    let mut changed = signature.clone();
    *changed.last_mut().unwrap() ^= 1;
    assert!(!holds(
        algorithm,
        VerifyingKey::from(&key),
        MESSAGE,
        &changed
    ));
    let longer = sign(&crypto, Algorithm::HmacSha512, SigningKey::from(&key));
    assert!(
        !longer.starts_with(&signature),
        "the algorithm is signed too"
    );
    assert!(!holds(
        Algorithm::HmacSha512,
        VerifyingKey::from(&key),
        MESSAGE,
        &signature
    ));
}

#[test]
fn a_private_key_signs_for_the_public_key_the_fake_answers() {
    let crypto = FakeCrypto::new();
    let cases = [
        (private("ED", ED), Algorithm::Ed25519, 64),
        (private("EC", EC), Algorithm::EcdsaP256Sha256, 64),
        (private("RSA", RSA), Algorithm::RsaPssSha512, 256),
        (private("RSA", RSA), Algorithm::RsaPkcs1Sha256, 256),
    ];
    let mut signatures = Vec::new();
    for (key, algorithm, length) in &cases {
        let public = finished(crypto.public(key)).unwrap();
        assert_eq!(public.kind(), key.kind());
        assert_eq!(finished(crypto.public(key)).unwrap(), public);
        let signature = sign(&crypto, *algorithm, SigningKey::from(key));
        assert_eq!(signature.len(), *length);
        assert!(holds(
            *algorithm,
            VerifyingKey::from(&public),
            MESSAGE,
            &signature
        ));
        assert!(!holds(
            *algorithm,
            VerifyingKey::from(&public),
            b"another",
            &signature
        ));
        signatures.push(signature);
    }
    signatures.sort();
    signatures.dedup();
    assert_eq!(
        signatures.len(),
        cases.len(),
        "each key and algorithm signs apart"
    );
}

#[test]
fn the_public_half_is_a_stand_in_of_the_right_shape() {
    let crypto = FakeCrypto::new();
    let ed = finished(crypto.public(&private("ED", ED))).unwrap();
    assert_ne!(
        ed,
        PublicKey::from_pem(ED_PUBLIC).unwrap(),
        "it is no real half"
    );
    let signature = sign(
        &crypto,
        Algorithm::Ed25519,
        SigningKey::from(&private("ED", ED)),
    );
    let real = PublicKey::from_pem(ED_PUBLIC).unwrap();
    assert!(!holds(
        Algorithm::Ed25519,
        VerifyingKey::from(&real),
        MESSAGE,
        &signature
    ));

    let ec = finished(crypto.public(&private("EC", EC))).unwrap();
    let Material::Ec { point, .. } = ec.material() else {
        panic!("the stand-in of an EC key is an EC key");
    };
    assert_eq!((point.len(), point.first()), (65, Some(&0x04)));

    let rsa = finished(crypto.public(&private("RSA", RSA))).unwrap();
    let Material::Rsa { modulus, exponent } = rsa.material() else {
        panic!("the stand-in of an RSA key is an RSA key");
    };
    assert_eq!(modulus.len(), 256);
    assert!(modulus.first().is_some_and(|first| *first >= 0x80));
    // The stand-in is the same in every run: the bytes of the mix, the
    // first with its top bit set and the rest of its bits kept.
    assert_eq!(modulus[..4], [0x87, 0xfb, 0x37, 0x9b]);
    assert_eq!(exponent, [1, 0, 1]);
    assert_eq!(rsa.bits(), 2048);
}

#[test]
fn a_key_of_another_kind_than_the_algorithm_takes_is_the_wrong_key() {
    let crypto = FakeCrypto::new();
    let key = shared(1);
    let wrong = |algorithm| CryptoError::WrongKey {
        algorithm,
        name: Some("SHARED".to_owned()),
    };
    assert_eq!(
        finished(crypto.sign(Algorithm::Ed25519, SigningKey::from(&key), MESSAGE)),
        Err(wrong(Algorithm::Ed25519))
    );
    assert_eq!(
        finished(crypto.verify(
            Algorithm::RsaPssSha256,
            VerifyingKey::from(&key),
            MESSAGE,
            &[]
        )),
        Err(wrong(Algorithm::RsaPssSha256))
    );
    let ed = private("ED", ED);
    assert_eq!(
        finished(crypto.sign(Algorithm::HmacSha256, SigningKey::from(&ed), MESSAGE)),
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::HmacSha256,
            name: Some("ED".to_owned()),
        })
    );
}

const SEALING: Sealing<'static> = Sealing::new("sessions", b"record 7");
const PLAIN: &[u8] = b"what the application keeps, longer than one word";

/// The salt and the nonce of the `count`th value a fake seals.
fn counted(count: u8) -> Vec<u8> {
    let mut drawn = vec![0; DRAWN];
    drawn[SEALED_SALT_LENGTH - 1] = count;
    drawn[DRAWN - 1] = count;
    drawn
}

fn seal(crypto: &FakeCrypto, key: &SharedKey) -> Vec<u8> {
    finished(crypto.seal(key, SEALING, PLAIN)).unwrap()
}

fn seal_with(key: &SharedKey, sealing: Sealing<'_>) -> Vec<u8> {
    finished(FakeCrypto::new().seal(key, sealing, PLAIN)).unwrap()
}

fn open(key: &SharedKey, sealing: Sealing<'_>, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    finished(FakeCrypto::new().open(key, sealing, sealed)).map(|opened| opened.expose().clone())
}

fn unsealed() -> CryptoError {
    CryptoError::Unsealed {
        name: Some("SHARED".to_owned()),
    }
}

#[test]
fn what_is_sealed_opens_again_and_does_not_show_what_it_holds() {
    let crypto = FakeCrypto::new();
    let key = shared(1);
    let sealed = seal(&crypto, &key);
    assert_eq!(DRAWN, SEALED_SALT_LENGTH + NONCE_LENGTH);
    assert_eq!(sealed.len(), DRAWN + PLAIN.len() + TAG_LENGTH);
    assert_eq!(sealed.get(..DRAWN).unwrap(), counted(1));
    assert!(
        !sealed
            .windows(8)
            .any(|window| PLAIN.windows(8).any(|plain| plain == window))
    );
    assert_eq!(open(&key, SEALING, &sealed), Ok(PLAIN.to_vec()));

    let again = seal(&crypto, &key);
    assert_eq!(again.get(..DRAWN).unwrap(), counted(2));
    assert_ne!(again.get(DRAWN..), sealed.get(DRAWN..));
    assert_eq!(open(&key, SEALING, &again), Ok(PLAIN.to_vec()));

    let empty = finished(crypto.seal(&key, SEALING, b"")).unwrap();
    assert_eq!(empty.len(), DRAWN + TAG_LENGTH);
    assert_eq!(open(&key, SEALING, &empty), Ok(Vec::new()));
}

#[test]
fn what_is_opened_is_a_secret_with_no_name() {
    let crypto = FakeCrypto::new();
    let key = shared(1);
    let opened = finished(crypto.open(&key, SEALING, &seal(&crypto, &key))).unwrap();
    assert_eq!(opened.name(), None);
    assert!(!format!("{opened:?}").contains("application"));
}

#[test]
fn a_sealed_value_opens_only_as_it_was_sealed() {
    let key = shared(1);
    let sealed = seal(&FakeCrypto::new(), &key);
    assert_eq!(open(&shared(2), SEALING, &sealed), Err(unsealed()));
    let purpose = Sealing::new("tokens", SEALING.bound);
    assert_eq!(open(&key, purpose, &sealed), Err(unsealed()));
    let bound = Sealing::new(SEALING.purpose, b"record 8");
    assert_eq!(open(&key, bound, &sealed), Err(unsealed()));
    // A purpose and bound data that run together to the same bytes.
    let run_together = Sealing::new("sessionsrecord", b" 7");
    assert_eq!(open(&key, run_together, &sealed), Err(unsealed()));
    let cipher = SEALING.with_cipher(Cipher::ChaCha20Poly1305);
    assert_eq!(open(&key, cipher, &sealed), Err(unsealed()));
    let other = seal_with(&key, cipher);
    assert_eq!(open(&key, cipher, &other), Ok(PLAIN.to_vec()));
    assert_eq!(open(&key, SEALING, &other), Err(unsealed()));
    // The mask is the cipher's own too, so the same salt and nonce under
    // another cipher hide the value another way.
    assert_ne!(other.get(DRAWN..), sealed.get(DRAWN..));

    for at in [
        0,
        SEALED_SALT_LENGTH,
        DRAWN - 1,
        DRAWN,
        sealed.len() - TAG_LENGTH,
        sealed.len() - 1,
    ] {
        let mut changed = sealed.clone();
        *changed.get_mut(at).unwrap() ^= 1;
        assert_eq!(
            open(&key, SEALING, &changed),
            Err(unsealed()),
            "changed at {at}"
        );
    }
}

#[test]
fn a_value_of_the_earlier_form_opens_by_name_alone_and_as_it_was_sealed() {
    let key = shared(1);
    let earlier = |key: &SharedKey, sealing, sealed: &[u8]| {
        finished(FakeCrypto::new().open_earlier(key, sealing, sealed))
            .map(|opened| opened.expose().clone())
    };
    let made = FakeCrypto::sealed_earlier(&key, SEALING, PLAIN);
    assert_eq!(made.len(), NONCE_LENGTH + PLAIN.len() + TAG_LENGTH);
    assert_eq!(earlier(&key, SEALING, &made), Ok(PLAIN.to_vec()));
    assert_eq!(open(&key, SEALING, &made), Err(unsealed()));
    let sealed = seal(&FakeCrypto::new(), &key);
    assert_eq!(earlier(&key, SEALING, &sealed), Err(unsealed()));
    assert_eq!(earlier(&shared(2), SEALING, &made), Err(unsealed()));
    for other in [
        Sealing::new("tokens", SEALING.bound),
        Sealing::new(SEALING.purpose, b"record 8"),
        SEALING.with_cipher(Cipher::ChaCha20Poly1305),
    ] {
        assert_eq!(earlier(&key, other, &made), Err(unsealed()));
    }
    for cut in [&made[..0], &made[..NONCE_LENGTH + TAG_LENGTH - 1]] {
        assert_eq!(earlier(&key, SEALING, cut), Err(unsealed()));
    }
}

#[test]
fn what_is_too_short_to_be_sealed_does_not_open() {
    let key = shared(1);
    let empty = finished(FakeCrypto::new().seal(&key, SEALING, b"")).unwrap();
    for length in [0, DRAWN - 1, DRAWN, empty.len() - 1] {
        let cut = empty.get(..length).unwrap();
        assert_eq!(open(&key, SEALING, cut), Err(unsealed()), "{length} bytes");
    }
    let unnamed = SharedKey::new(Secret::new(vec![1; 32])).unwrap();
    assert_eq!(
        open(&unnamed, SEALING, b""),
        Err(CryptoError::Unsealed { name: None })
    );
}

#[test]
fn a_call_that_is_told_to_fail_fails_once_and_does_nothing() {
    let crypto = FakeCrypto::new();
    let key = shared(1);
    let ed = private("ED", ED);
    let told = CryptoError::Unsupported {
        algorithm: Algorithm::Ed25519,
    };
    let algorithm = Algorithm::HmacSha256;

    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.sign(algorithm, SigningKey::from(&key), MESSAGE)),
        Err(told.clone())
    );
    let signature = sign(&crypto, algorithm, SigningKey::from(&key));

    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.verify(algorithm, VerifyingKey::from(&key), MESSAGE, &signature)),
        Err(told.clone())
    );
    assert_eq!(
        finished(crypto.verify(algorithm, VerifyingKey::from(&key), MESSAGE, &signature)),
        Ok(true)
    );

    crypto.fail_next(told.clone());
    assert_eq!(finished(crypto.public(&ed)), Err(told.clone()));
    assert!(finished(crypto.public(&ed)).is_ok());

    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.seal(&key, SEALING, PLAIN)),
        Err(told.clone())
    );
    let sealed = seal(&crypto, &key);
    assert_eq!(
        sealed.get(..DRAWN).unwrap(),
        counted(1),
        "a seal that failed drew no salt and no nonce"
    );

    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.open(&key, SEALING, &sealed)).map(|opened| opened.expose().clone()),
        Err(told)
    );
    assert_eq!(open(&key, SEALING, &sealed), Ok(PLAIN.to_vec()));
}

#[test]
fn a_call_nobody_waits_for_does_nothing() {
    let crypto = FakeCrypto::new();
    let key = shared(1);
    crypto.fail_next(unsealed());
    drop(crypto.seal(&key, SEALING, PLAIN));
    drop(crypto.sign(Algorithm::HmacSha256, SigningKey::from(&key), MESSAGE));
    assert_eq!(finished(crypto.seal(&key, SEALING, PLAIN)), Err(unsealed()));
    drop(crypto.seal(&key, SEALING, PLAIN));
    assert_eq!(seal(&crypto, &key).get(DRAWN - 1), Some(&1));
}

#[test]
fn it_shows_nothing_of_what_it_was_handed() {
    let crypto = FakeCrypto::new();
    crypto.fail_next(CryptoError::Refused {
        name: Some("SIGNING_KEY".to_owned()),
    });
    assert_eq!(format!("{crypto:?}"), "FakeCrypto(..)");
}

#[test]
fn parts_are_mixed_apart_and_bytes_come_at_any_length() {
    let one = Mixed::of("test").part(b"ab").part(b"c").bytes(16);
    let other = Mixed::of("test").part(b"a").part(b"bc").bytes(16);
    assert_ne!(one, other);
    assert_ne!(Mixed::of("test").bytes(8), Mixed::of("tess").bytes(8));
    // A part longer than a word, and one that ends inside a word.
    let long = Mixed::of("test").part(b"123456789").bytes(8);
    assert_ne!(long, Mixed::of("test").part(b"12345678").bytes(8));
    assert_ne!(long, Mixed::of("test").part(b"123456780").bytes(8));
    assert_ne!(
        Mixed::of("test").part(b"1").bytes(8),
        Mixed::of("test").part(b"1\0").bytes(8),
        "a zero at the end is a byte too"
    );
    for length in [0, 1, 8, 9, 20] {
        let bytes = Mixed::of("test").bytes(length);
        assert_eq!(bytes.len(), length);
        assert!(Mixed::of("test").bytes(20).starts_with(&bytes));
    }
    assert_eq!(masked(&masked(b"abc", b"xyz"), b"xyz"), b"abc");
    assert_eq!(masked(b"abc", b"\0\0\0"), b"abc");
}

fn box_key(byte: u8) -> BoxPrivateKey {
    BoxPrivateKey::new(&Secret::named("BOX", vec![byte; BOX_KEY_LENGTH])).unwrap()
}

fn open_box(key: &BoxPrivateKey, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    finished(FakeCrypto::new().open_box(key, sealed)).map(|opened| opened.expose().clone())
}

#[test]
fn a_box_opens_under_the_private_half_of_its_key_alone_and_unchanged() {
    let crypto = FakeCrypto::new();
    let key = box_key(1);
    let to = finished(crypto.box_public(&key)).unwrap();
    assert_eq!(to, finished(crypto.box_public(&box_key(1))).unwrap());
    assert_ne!(to, finished(crypto.box_public(&box_key(2))).unwrap());
    let sealed = finished(crypto.seal_box(&to, PLAIN)).unwrap();
    assert_eq!(sealed.len(), PLAIN.len() + BOX_SEAL_BYTES);
    let mut first = [0; BOX_KEY_LENGTH];
    first[BOX_KEY_LENGTH - 1] = 1;
    assert_eq!(sealed.get(..BOX_KEY_LENGTH).unwrap(), first);
    assert!(
        !sealed
            .windows(8)
            .any(|window| PLAIN.windows(8).any(|plain| plain == window))
    );
    assert_eq!(open_box(&key, &sealed), Ok(PLAIN.to_vec()));
    let again = finished(crypto.seal_box(&to, PLAIN)).unwrap();
    assert_eq!(again.get(BOX_KEY_LENGTH - 1), Some(&2));
    assert_eq!(open_box(&key, &again), Ok(PLAIN.to_vec()));

    let refused = Err(CryptoError::Unsealed {
        name: Some("BOX".to_owned()),
    });
    assert_eq!(open_box(&box_key(2), &sealed), refused);
    for at in [0, BOX_KEY_LENGTH, BOX_SEAL_BYTES, sealed.len() - 1] {
        let mut changed = sealed.clone();
        changed[at] ^= 1;
        assert_eq!(open_box(&key, &changed), refused, "{at}");
    }
    assert_eq!(open_box(&key, &sealed[..BOX_SEAL_BYTES - 1]), refused);
    assert_eq!(open_box(&key, &sealed[..BOX_KEY_LENGTH - 1]), refused);

    let empty = finished(crypto.seal_box(&to, b"")).unwrap();
    assert_eq!(empty.len(), BOX_SEAL_BYTES);
    assert_eq!(open_box(&key, &empty), Ok(Vec::new()));
    let opened = finished(crypto.open_box(&key, &empty)).unwrap();
    assert_eq!(opened.name(), None);
}

#[test]
fn a_box_call_that_is_told_to_fail_fails_once_and_does_nothing() {
    let crypto = FakeCrypto::new();
    let key = box_key(1);
    let told = CryptoError::Refused { name: None };
    crypto.fail_next(told.clone());
    assert_eq!(finished(crypto.box_public(&key)), Err(told.clone()));
    let to = finished(crypto.box_public(&key)).unwrap();
    crypto.fail_next(told.clone());
    assert_eq!(finished(crypto.seal_box(&to, PLAIN)), Err(told.clone()));
    let sealed = finished(crypto.seal_box(&to, PLAIN)).unwrap();
    assert_eq!(
        sealed.get(BOX_KEY_LENGTH - 1),
        Some(&1),
        "a seal that failed counted nothing"
    );
    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.open_box(&key, &sealed)).map(|opened| opened.expose().clone()),
        Err(told)
    );
    assert_eq!(
        finished(crypto.open_box(&key, &sealed)).map(|opened| opened.expose().clone()),
        Ok(PLAIN.to_vec())
    );
}

#[test]
fn an_algorithm_that_is_checked_and_never_made_is_checked_and_not_signed_with() {
    let crypto = FakeCrypto::new();
    let key = private("RSA_KEY", RSA);
    assert_eq!(
        finished(crypto.sign(Algorithm::RsaPkcs1Sha1, SigningKey::from(&key), MESSAGE)),
        Err(CryptoError::Unsupported {
            algorithm: Algorithm::RsaPkcs1Sha1
        })
    );
    let public = finished(crypto.public(&key)).unwrap();
    let signature = FakeCrypto::signature_of(Algorithm::RsaPkcs1Sha1, &public, MESSAGE);
    assert_eq!(signature.len(), 256);
    let checked = VerifyingKey::from(&public);
    assert!(holds(Algorithm::RsaPkcs1Sha1, checked, MESSAGE, &signature));
    assert!(!holds(
        Algorithm::RsaPkcs1Sha256,
        checked,
        MESSAGE,
        &signature
    ));
    assert!(!holds(
        Algorithm::RsaPkcs1Sha1,
        checked,
        b"another",
        &signature
    ));
    let ml_dsa = PublicKey::ml_dsa(KeyKind::MlDsa44, &[7; 1312]).unwrap();
    let signature = FakeCrypto::signature_of(Algorithm::MlDsa44, &ml_dsa, MESSAGE);
    assert_eq!(signature.len(), 2420);
    assert!(holds(
        Algorithm::MlDsa44,
        VerifyingKey::from(&ml_dsa),
        MESSAGE,
        &signature
    ));
}

#[test]
fn one_that_refuses_signs_checks_and_seals_nothing() {
    let (crypto, key, ed) = (FakeCrypto::refusing(), shared(1), private("ED", ED));
    let algorithm = Algorithm::HmacSha256;
    let unsupported = CryptoError::Unsupported { algorithm };
    let refused = CryptoError::Refused { name: None };
    // A key of the wrong kind is not looked at either.
    for key in [SigningKey::from(&key), SigningKey::from(&ed)] {
        let signed = finished(crypto.sign(algorithm, key, MESSAGE));
        assert_eq!(signed, Err(unsupported.clone()));
    }
    let checked = crypto.verify(algorithm, VerifyingKey::from(&key), MESSAGE, &[0; 32]);
    assert_eq!(finished(checked), Err(unsupported));
    assert_eq!(finished(crypto.public(&ed)), Err(refused.clone()));
    for _ in 0..2 {
        let sealed = finished(crypto.seal(&key, SEALING, PLAIN));
        assert_eq!(sealed, Err(refused.clone()));
    }
}

#[test]
fn one_told_its_signature_makes_it_of_every_message_and_holds_it_alone() {
    let (crypto, key, ed) = (
        FakeCrypto::answering(*b"said"),
        shared(1),
        private("ED", ED),
    );
    let public = finished(crypto.public(&ed)).unwrap();
    for (algorithm, key, checking) in [
        (
            Algorithm::HmacSha256,
            SigningKey::from(&key),
            VerifyingKey::from(&key),
        ),
        (
            Algorithm::Ed25519,
            SigningKey::from(&ed),
            VerifyingKey::from(&public),
        ),
    ] {
        assert_eq!(sign(&crypto, algorithm, key), b"said");
        for (given, held) in [(&b"said"[..], true), (b"unsaid", false)] {
            let checked = crypto.verify(algorithm, checking, b"another", given);
            assert_eq!(finished(checked), Ok(held));
        }
    }
    let wrong = finished(crypto.sign(Algorithm::Ed25519, SigningKey::from(&key), MESSAGE));
    assert!(matches!(wrong, Err(CryptoError::WrongKey { .. })));
    let told = CryptoError::Refused { name: None };
    crypto.fail_next(told.clone());
    let algorithm = Algorithm::HmacSha256;
    let failed = finished(crypto.sign(algorithm, SigningKey::from(&key), MESSAGE));
    assert_eq!(failed, Err(told));
}
