use lunarlight_secret::Secret;

use super::*;
use crate::algorithm::Curve;
use crate::private::{PrivateKey, SharedKey};

#[test]
fn a_key_that_cannot_be_read_says_why_and_names_its_secret() {
    let cases = [
        (
            Reason::Armour,
            "armour",
            "it is not one PEM block of a key, with nothing around it but whitespace",
        ),
        (
            Reason::Encoding,
            "encoding",
            "its bytes are not written as the structure of a key is",
        ),
        (
            Reason::Json,
            "json",
            "it is not a JWK of a key type with every member that type needs",
        ),
        (
            Reason::Unsupported,
            "unsupported",
            "it is of an algorithm, a curve or a type that is not read here",
        ),
        (
            Reason::Invalid,
            "invalid",
            "a value in it has a length or a size that no key of its type has",
        ),
        (
            Reason::TooLarge,
            "too_large",
            "it is larger than a key is read",
        ),
    ];
    for (reason, kind, says) in cases {
        let error = KeyError::from(reason);
        assert_eq!(error.reason(), reason);
        assert_eq!(error.kind(), kind);
        assert_eq!(error.name(), None);
        assert_eq!(error.to_string(), format!("the key cannot be read: {says}"));
        let named = error.named(Some("SIGNING_KEY"));
        assert_eq!(named.name(), Some("SIGNING_KEY"));
        assert_eq!(
            named.to_string(),
            format!("the key SIGNING_KEY cannot be read: {says}")
        );
        assert_eq!(
            lunarlight_said::Says::said(&named).json(),
            format!(
                r#"{{"id":"crypto.unread","arguments":{{"key":{{"id":"crypto.key.named","arguments":{{"name":"SIGNING_KEY"}}}},"reason":{{"id":"crypto.reason.{kind}","arguments":{{}}}}}}}}"#
            )
        );
        assert_eq!(named.named(None).name(), None);
    }
}

#[test]
fn each_crypto_error_reads_as_a_sentence() {
    let name = || Some("APP_KEY".to_owned());
    assert_eq!(
        CryptoError::WrongKey {
            algorithm: Algorithm::RsaPkcs1Sha256,
            name: name()
        }
        .to_string(),
        "the key APP_KEY is not a key RS256 signs or verifies with; give an RSA key"
    );
    assert_eq!(
        CryptoError::WrongKey {
            algorithm: Algorithm::HmacSha256,
            name: None
        }
        .to_string(),
        "the key is not a key HS256 signs or verifies with; give a shared secret"
    );
    assert_eq!(
        CryptoError::Refused { name: name() }.to_string(),
        "the key APP_KEY is refused here: its size, or a number in it, is not one this implementation signs, verifies, agrees or seals with"
    );
    assert_eq!(
        CryptoError::Unsupported {
            algorithm: Algorithm::RsaPssSha384
        }
        .to_string(),
        "no signature of PS384 is made or checked here"
    );
    assert_eq!(
        CryptoError::Unsealable { name: None }.to_string(),
        "nothing can be sealed under the key here"
    );
    assert_eq!(
        CryptoError::Unsealed { name: name() }.to_string(),
        "what was sealed under the key APP_KEY cannot be opened: it was sealed under another key, for another purpose or bound to other data, or changed since"
    );
    assert_eq!(
        CryptoError::TooLong { limit: 3993 }.to_string(),
        "the value is longer than the 3993 bytes it may have to be sealed"
    );
    assert_eq!(
        CryptoError::Uncodable.to_string(),
        "a body is coded in records of at least 18 bytes, under a key id of at most 255 bytes"
    );
    assert_eq!(
        CryptoError::UnsupportedKey {
            kind: KeyKind::Ec(Curve::P256),
            name: None
        }
        .to_string(),
        "no public key of an EC key on P-256 is given here"
    );
    assert_eq!(
        CryptoError::UnsupportedKey {
            kind: KeyKind::Ed25519,
            name: name()
        }
        .to_string(),
        "no public key of the key APP_KEY, an Ed25519 key, is given here"
    );
}

/// A key that cannot be read is a crypto error that says what the key
/// error says, by the secret's name, and nothing the key holds.
#[test]
fn a_key_that_cannot_be_read_is_a_crypto_error() {
    let secret = Secret::named(
        "SIGNING_KEY",
        "-----BEGIN PRIVATE KEY-----\nhunter2".to_owned(),
    );
    let unread = PrivateKey::from_pem(&secret).unwrap_err();
    let error = CryptoError::from(unread.clone());
    assert_eq!(error, CryptoError::Unread(unread.clone()));
    assert_eq!(error.to_string(), unread.to_string());
    assert_eq!(
        error.to_string(),
        "the key SIGNING_KEY cannot be read: it is not one PEM block of a key, with nothing around it but whitespace"
    );
    assert!(!format!("{error:?}").contains("hunter2"));
    let read = || -> Result<SharedKey, CryptoError> {
        Ok(SharedKey::from_text(&Secret::new(String::new()))?)
    };
    assert_eq!(read().unwrap_err().kind(), "unread");
}

#[test]
fn each_crypto_error_names_its_kind() {
    let name = || Some("APP_KEY".to_owned());
    let algorithm = Algorithm::HmacSha256;
    assert_eq!(
        [
            CryptoError::WrongKey {
                algorithm,
                name: name()
            },
            CryptoError::Refused { name: name() },
            CryptoError::Unsupported { algorithm },
            CryptoError::Unsealable { name: name() },
            CryptoError::Unsealed { name: name() },
            CryptoError::TooLong { limit: 1 },
            CryptoError::Uncodable,
            CryptoError::UnsupportedKey {
                kind: KeyKind::Rsa,
                name: name(),
            },
            CryptoError::Unread(KeyError::from(Reason::Armour)),
        ]
        .map(|error| error.kind()),
        [
            "wrong_key",
            "refused",
            "unsupported",
            "unsealable",
            "unsealed",
            "too_long",
            "uncodable",
            "unsupported_key",
            "unread"
        ]
    );
}

#[test]
fn both_errors_are_errors() {
    fn error<E: std::error::Error>(_: &E) {}
    error(&KeyError::from(Reason::Json));
    error(&CryptoError::Unsealed { name: None });
}
