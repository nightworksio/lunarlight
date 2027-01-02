//! What `drawn/` answers, as the head of the runner writes it.

use lunarlight_crypto::{Algorithm, Curve, KeyKind, PrivateKey, SigningKey, VerifyingKey};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::{hex, kind_named, pure, seeded, text, unhex};

/// What `drawn/` answers: the key drawn and its public half, once the
/// key has signed a message its public half checks, and no other.
pub(super) fn drawn(input: &Value) -> Result<Value, &'static str> {
    if let Some(bits) = input.get("bits") {
        return rsa_drawn(usize::try_from(bits.as_u64().unwrap()).unwrap());
    }
    let kind = kind_named(text(&input["kind"]));
    let crypto = pure(unhex(&input["drawn"]));
    let key = crypto.drawn(kind).map_err(|error| error.kind())?;
    assert_eq!((key.kind(), key.name()), (kind, None));
    let public = crypto.public_half(&key).unwrap();
    let algorithm = match kind {
        KeyKind::Ec(Curve::P256) => Algorithm::EcdsaP256Sha256,
        KeyKind::Ec(_) => Algorithm::EcdsaP384Sha384,
        _ => Algorithm::Ed25519,
    };
    let message = b"a message a key drawn signs";
    let signature = crypto
        .signed(algorithm, SigningKey::Private(&key), message)
        .unwrap();
    let holds = |message: &[u8]| {
        crypto
            .verified(
                algorithm,
                VerifyingKey::Public(&public),
                message,
                &signature,
            )
            .unwrap()
    };
    assert!(holds(message));
    assert!(!holds(b"another message"));
    Ok(json!({
        "pkcs8": hex(key.pkcs8_der().expose()),
        "spki": hex(&public.to_spki()),
    }))
}

/// What `drawn/` answers for an RSA key: its size and its exponent,
/// once it is read back as itself and has signed a message its public
/// half checks, and no other.
fn rsa_drawn(bits: usize) -> Result<Value, &'static str> {
    let crypto = seeded();
    let key = crypto.drawn_rsa(bits).map_err(|error| error.kind())?;
    assert_eq!((key.kind(), key.name()), (KeyKind::Rsa, None));
    let der = key.pkcs8_der().expose();
    let again = PrivateKey::from_pkcs8(Secret::new(der.clone())).unwrap();
    assert_eq!(again.pkcs8_der().expose(), der);
    let read = PrivateKey::from_pem(&Secret::new(key.to_pem().expose().clone())).unwrap();
    assert_eq!(read.pkcs8_der().expose(), der);
    let public = crypto.public_half(&key).unwrap();
    assert_eq!(key.carried().as_ref(), Some(&public));
    assert!(public.takes());
    let message = b"a message a key drawn signs";
    for algorithm in [Algorithm::RsaPkcs1Sha256, Algorithm::RsaPssSha256] {
        let signature = crypto
            .signed(algorithm, SigningKey::Private(&key), message)
            .unwrap();
        let holds = |message: &[u8]| {
            crypto
                .verified(
                    algorithm,
                    VerifyingKey::Public(&public),
                    message,
                    &signature,
                )
                .unwrap()
        };
        assert!(holds(message), "{algorithm:?}");
        assert!(!holds(b"another message"), "{algorithm:?}");
    }
    let lunarlight_crypto::Material::Rsa { exponent, .. } = public.material() else {
        panic!("a key drawn as RSA has an RSA public half");
    };
    Ok(json!({ "bits": public.bits(), "exponent": hex(exponent) }))
}
