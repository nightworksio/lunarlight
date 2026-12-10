use std::error::Error as _;

use lunarlight_crypto::{Algorithm, PublicKey, Reason};

use super::*;

/// Every kind, in the order a ceremony is checked in.
const KINDS: [(Kind, &str); 41] = [
    (Kind::Configuration, "configuration"),
    (Kind::RpId, "rp_id"),
    (Kind::Origins, "origins"),
    (Kind::TopOrigins, "top_origins"),
    (Kind::Algorithms, "algorithms"),
    (Kind::Formats, "formats"),
    (Kind::Lifetime, "lifetime"),
    (Kind::User, "user"),
    (Kind::Listed, "listed"),
    (Kind::Random, "random"),
    (Kind::Record, "record"),
    (Kind::Response, "response"),
    (Kind::Ceremony, "ceremony"),
    (Kind::Expired, "expired"),
    (Kind::NotAllowed, "not_allowed"),
    (Kind::UserHandle, "user_handle"),
    (Kind::ClientData, "client_data"),
    (Kind::Type, "type"),
    (Kind::Challenge, "challenge"),
    (Kind::Origin, "origin"),
    (Kind::CrossOrigin, "cross_origin"),
    (Kind::TopOrigin, "top_origin"),
    (Kind::AttestationObject, "attestation_object"),
    (Kind::AuthenticatorData, "authenticator_data"),
    (Kind::RpIdHash, "rp_id_hash"),
    (Kind::UserPresent, "user_present"),
    (Kind::UserVerified, "user_verified"),
    (Kind::BackupState, "backup_state"),
    (Kind::BackupEligible, "backup_eligible"),
    (Kind::Id, "id"),
    (Kind::Algorithm, "algorithm"),
    (Kind::PublicKey, "public_key"),
    (Kind::UnsupportedFormat, "unsupported_format"),
    (Kind::FormatNotAllowed, "format_not_allowed"),
    (Kind::AttestationStatement, "attestation_statement"),
    (Kind::AttestationAlgorithm, "attestation_algorithm"),
    (Kind::NoRoot, "no_root"),
    (Kind::AttestationSignature, "attestation_signature"),
    (Kind::Signature, "signature"),
    (Kind::Counter, "counter"),
    (Kind::Unverifiable, "unverifiable"),
];

#[test]
fn each_kind_has_its_own_name_and_says_what_is_wrong() {
    let mut said = Vec::new();
    for (kind, name) in KINDS {
        let error = Error::from(kind);
        assert_eq!(error.reason(), kind);
        assert_eq!(error.kind(), name);
        assert_eq!(error.to_string(), kind.to_string());
        assert!(error.source().is_none());
        assert_eq!((error.key_error(), error.crypto()), (None, None));
        assert!(!said.contains(&kind.to_string()), "{kind:?}");
        said.push(kind.to_string());
    }
    assert!(Kind::Lifetime.to_string().contains("30 seconds"));
    assert!(Kind::Id.to_string().contains("1023"));
}

#[test]
fn a_key_or_a_verifier_that_refused_says_its_own_reason() {
    let key = PublicKey::from_cose(&[0xa0]).unwrap_err();
    assert_eq!(key.reason(), Reason::Encoding);
    let error = Error::key(key.clone());
    assert_eq!(error.reason(), Kind::PublicKey);
    assert_eq!(error.key_error(), Some(&key));
    assert_eq!(error.to_string(), format!("{}: {key}", Kind::PublicKey));
    assert_eq!(error.source().unwrap().to_string(), key.to_string());
    let refused = CryptoError::Unsupported {
        algorithm: Algorithm::MlDsa44,
    };
    let error = Error::unverifiable(refused.clone());
    assert_eq!(error.reason(), Kind::Unverifiable);
    assert_eq!(error.crypto(), Some(&refused));
    assert_eq!(
        error.to_string(),
        format!("{}: {refused}", Kind::Unverifiable)
    );
    assert_eq!(error.source().unwrap().to_string(), refused.to_string());
}
