use std::error::Error as _;

use lunarlight_crypto::{AgreementPublicKey, Reason};
use lunarlight_said::Says as _;

use super::*;

#[test]
fn each_kind_has_its_name_and_says_what_is_wrong() {
    let cases = [
        (Kind::Endpoint, "endpoint", "2048 bytes"),
        (Kind::Service, "service", "push service"),
        (Kind::Subscription, "subscription", "4096 bytes"),
        (Kind::Keys, "keys", "p256dh or auth"),
        (Kind::Topic, "topic", "1 to 32"),
        (Kind::Ttl, "ttl", "2147483648 seconds"),
        (Kind::TooLong, "too_long", "3993 bytes"),
        (Kind::Lifetime, "lifetime", "24 hours"),
        (Kind::Sealing, "sealing", "sealed"),
        (Kind::Signing, "signing", "signed"),
    ];
    for (kind, name, says) in cases {
        let error = Error::new(kind);
        assert_eq!(error.reason(), kind);
        assert_eq!(error.kind(), name);
        assert!(error.to_string().contains(says), "{error}");
        assert_eq!(error.to_string(), kind.to_string());
        assert_eq!(error.said().id(), format!("webpush.kind.{name}"));
        assert!(error.source().is_none());
        assert_eq!((error.key(), error.crypto()), (None, None));
    }
}

#[test]
fn a_refusal_of_a_key_or_a_port_says_its_own_reason() {
    let key = AgreementPublicKey::new(&[4; 3]).unwrap_err();
    assert_eq!(key.reason(), Reason::Invalid);
    let error = Error::keys(key.clone());
    assert_eq!(error.key(), Some(&key));
    assert_eq!(error.to_string(), format!("{}: {key}", Kind::Keys));
    assert_eq!(error.source().unwrap().to_string(), key.to_string());
    let refused = CryptoError::Refused { name: None };
    let error = Error::refused(Kind::Signing, refused.clone());
    assert_eq!(error.crypto(), Some(&refused));
    assert_eq!(error.said().id(), "said.joined.because");
    assert_eq!(error.to_string(), format!("{}: {refused}", Kind::Signing));
    assert_eq!(error.source().unwrap().to_string(), refused.to_string());
}
