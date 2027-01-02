use std::error::Error as _;

use lunarlight_crypto::x509::{Certificate, ChainError, X509Error};
use lunarlight_crypto::{Algorithm, PublicKey, Reason};
use lunarlight_said::Argument;

use super::*;

/// Every kind, in the order a ceremony is checked in.
const KINDS: [(Kind, &str); 67] = [
    (Kind::Configuration, "configuration"),
    (Kind::RpId, "rp_id"),
    (Kind::AppId, "app_id"),
    (Kind::AndroidApps, "android_apps"),
    (Kind::Origins, "origins"),
    (Kind::TopOrigins, "top_origins"),
    (Kind::Algorithms, "algorithms"),
    (Kind::Formats, "formats"),
    (Kind::Roots, "roots"),
    (Kind::StatusList, "status_list"),
    (Kind::Models, "models"),
    (Kind::Lifetime, "lifetime"),
    (Kind::User, "user"),
    (Kind::Listed, "listed"),
    (Kind::Random, "random"),
    (Kind::Record, "record"),
    (Kind::AppKey, "app_key"),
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
    (Kind::Assertion, "assertion"),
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
    (Kind::Certificate, "certificate"),
    (Kind::AttestationCertificate, "attestation_certificate"),
    (Kind::Aaguid, "aaguid"),
    (Kind::Environment, "environment"),
    (Kind::AttestationAlgorithm, "attestation_algorithm"),
    (Kind::PubArea, "pub_area"),
    (Kind::AttestedKey, "attested_key"),
    (Kind::KeyId, "key_id"),
    (Kind::CertInfo, "cert_info"),
    (Kind::Nonce, "nonce"),
    (Kind::KeyDescription, "key_description"),
    (Kind::Software, "software"),
    (Kind::SecurityLevel, "security_level"),
    (Kind::RootOfTrust, "root_of_trust"),
    (Kind::AndroidApp, "android_app"),
    (Kind::AttestationSignature, "attestation_signature"),
    (Kind::Revoked, "revoked"),
    (Kind::ModelsExpired, "models_expired"),
    (Kind::Model, "model"),
    (Kind::ModelStatus, "model_status"),
    (Kind::Chain, "chain"),
    (Kind::NoRoot, "no_root"),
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
        assert_eq!(
            (error.certificate_error(), error.chain_error()),
            (None, None)
        );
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

#[test]
fn a_certificate_or_a_chain_that_was_refused_says_its_own_reason() {
    let unread = Certificate::read(&[0x30, 0x00]).unwrap_err();
    let error = Error::certificate(unread);
    assert_eq!(error.reason(), Kind::Certificate);
    assert_eq!(error.certificate_error(), Some(unread));
    assert_eq!(
        (error.key_error(), error.crypto(), error.chain_error()),
        (None, None, None)
    );
    assert_eq!(
        error.to_string(),
        format!("{}: {unread}", Kind::Certificate)
    );
    assert_eq!(error.source().unwrap().to_string(), unread.to_string());
    assert_eq!(unread, X509Error::Malformed);
    let error = Error::chain(ChainError::Unsigned);
    assert_eq!(error.reason(), Kind::Chain);
    assert_eq!(error.chain_error(), Some(ChainError::Unsigned));
    assert_eq!(error.certificate_error(), None);
    assert_eq!(
        error.to_string(),
        format!("{}: {}", Kind::Chain, ChainError::Unsigned)
    );
    assert_eq!(
        error.source().unwrap().to_string(),
        ChainError::Unsigned.to_string()
    );
}

/// What a key, a certificate or the verifier said is a message of its own
/// for the log, and in nothing that leaves for whoever sent the passkey.
#[test]
fn each_kind_says_its_id_and_the_refusal_passed_on_is_private() {
    for (kind, name) in KINDS {
        assert_eq!(kind.said().id(), format!("webauthn.kind.{name}"));
        assert_eq!(Error::new(kind).said().id(), kind.said().id());
    }
    assert_eq!(
        Error::chain(ChainError::Unsigned).said().json(),
        r#"{"id":"said.joined.because_withheld","arguments":{"what":{"id":"webauthn.kind.chain","arguments":{}},"reason":null}}"#
    );
    let unread = KeyError::from(Reason::Invalid);
    let refused = CryptoError::Refused { name: None };
    for (error, reason) in [
        (Error::chain(ChainError::Unsigned), "crypto.chain.unsigned"),
        (
            Error::certificate(X509Error::Malformed),
            "crypto.certificate.malformed",
        ),
        (Error::key(unread), "crypto.unread"),
        (Error::unverifiable(refused), "crypto.failure.refused"),
    ] {
        let said = error.said();
        assert_eq!(said.id(), "said.joined.because_withheld");
        let within = said.arguments()[1].argument();
        assert!(
            matches!(within, Argument::Said(within) if within.id() == reason),
            "{reason}"
        );
    }
}
