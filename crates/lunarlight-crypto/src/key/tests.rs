use super::*;
use crate::Signer;
use crate::algorithm::Curve;
use crate::error::{CryptoError, Reason};
use crate::testing::{Constant, EC_PKCS8, ED_PKCS8, armoured_secret, ready};

/// What `algorithm` reads `text` as, from a secret named `KEY`.
fn read(algorithm: Algorithm, text: &str) -> Result<Key, KeyError> {
    Key::read(algorithm, &Secret::named("KEY", text.to_owned()))
}

#[test]
fn an_hmac_reads_the_text_as_its_secret_and_any_other_a_pem_block() {
    let shared = read(Algorithm::HmacSha256, "hunter2").unwrap();
    assert_eq!(shared.kind(), KeyKind::Shared);
    assert_eq!(shared.name(), Some("KEY"));
    let Key::Shared(held) = &shared else {
        panic!("{shared:?}");
    };
    assert_eq!(held.secret().expose().as_slice(), b"hunter2");
    let private = Key::read(
        Algorithm::EcdsaP256Sha256,
        &armoured_secret("APP_KEY", "PRIVATE KEY", EC_PKCS8),
    )
    .unwrap();
    assert_eq!(private.kind(), KeyKind::Ec(Curve::P256));
    assert_eq!(private.name(), Some("APP_KEY"));
    assert_eq!(private.signing().kind(), KeyKind::Ec(Curve::P256));
    assert!(matches!(
        SigningKey::from(&private),
        SigningKey::Private(key) if key.kind() == KeyKind::Ec(Curve::P256)
    ));
}

#[test]
fn a_text_that_is_no_key_of_its_algorithm_is_refused_by_the_secret_s_name() {
    let refused = |algorithm, text| read(algorithm, text).unwrap_err();
    assert_eq!(refused(Algorithm::HmacSha512, "").reason(), Reason::Invalid);
    let unarmoured = refused(Algorithm::Ed25519, "hunter2");
    assert_eq!(unarmoured.reason(), Reason::Armour);
    assert_eq!(unarmoured.name(), Some("KEY"));
}

/// The algorithm says which the text is, and where the key is of another
/// kind, it is refused where it signs, by both their names.
#[test]
fn a_private_key_of_another_kind_is_refused_where_it_signs() {
    let key = Key::read(
        Algorithm::RsaPkcs1Sha256,
        &armoured_secret("APP_KEY", "PRIVATE KEY", ED_PKCS8),
    )
    .unwrap();
    assert_eq!(key.kind(), KeyKind::Ed25519);
    assert_eq!(
        ready(Constant.sign(Algorithm::RsaPkcs1Sha256, key.signing(), b"m")),
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::RsaPkcs1Sha256,
            name: Some("APP_KEY".to_owned()),
        })
    );
}

/// A key read and signed with in one step answers why it could not be
/// read as a crypto error.
#[test]
fn a_key_read_and_signed_with_in_one_step_answers_one_error() {
    let signed = |text: &str| -> Result<Vec<u8>, CryptoError> {
        let key = read(Algorithm::HmacSha256, text)?;
        ready(Constant.sign(Algorithm::HmacSha256, key.signing(), b"m"))
    };
    assert_eq!(signed("hunter2"), Ok(b"signed:m".to_vec()));
    assert_eq!(
        signed(""),
        Err(CryptoError::Unread(
            KeyError::new(Reason::Invalid).named(Some("KEY"))
        ))
    );
}

#[test]
fn a_key_shows_its_kind_and_its_secret_s_name_and_never_its_bytes() {
    let shared = read(Algorithm::HmacSha256, "hunter2").unwrap();
    assert_eq!(format!("{shared:?}"), "Shared(SharedKey([REDACTED:KEY]))");
    assert_eq!(shared.to_string(), "[REDACTED:KEY]");
    let private = Key::from(
        PrivateKey::from_pem(&armoured_secret("APP_KEY", "PRIVATE KEY", EC_PKCS8)).unwrap(),
    );
    assert_eq!(
        format!("{private:?}"),
        "Private(PrivateKey { kind: Ec(P256), der: [REDACTED:APP_KEY] })"
    );
    assert_eq!(private.to_string(), "[REDACTED:APP_KEY]");
    let shared = Key::from(SharedKey::from_text(&Secret::new("hunter2".to_owned())).unwrap());
    assert_eq!(shared.name(), None);
}
