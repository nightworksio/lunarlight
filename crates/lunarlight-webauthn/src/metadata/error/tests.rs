use std::error::Error as _;
use std::time::Duration;

use lunarlight_http::HttpError;
use lunarlight_secret::SecretText;

use super::*;

/// Every kind and its name, in the order metadata is checked in.
const KINDS: [(MetadataKind, &str); 11] = [
    (
        MetadataKind::Unanswered(UnansweredKind::TimedOut),
        "unanswered",
    ),
    (MetadataKind::Answered, "answered"),
    (MetadataKind::TooLong, "too_long"),
    (MetadataKind::Unreadable, "unreadable"),
    (MetadataKind::Algorithm, "algorithm"),
    (MetadataKind::Chain, "chain"),
    (MetadataKind::Signature, "signature"),
    (MetadataKind::Signer, "signer"),
    (MetadataKind::Contents, "contents"),
    (MetadataKind::Older, "older"),
    (MetadataKind::Expired, "expired"),
];

#[test]
fn each_kind_has_its_own_name_and_says_what_is_wrong() {
    let mut said = Vec::new();
    for (kind, name) in KINDS {
        let error = MetadataError::new(kind);
        assert_eq!((error.reason(), error.kind()), (kind, name));
        assert_eq!(error.to_string(), kind.to_string());
        assert!(error.source().is_none());
        assert_eq!(error.chain_error(), None);
        assert!(!said.contains(&kind.to_string()), "{name}");
        said.push(kind.to_string());
    }
}

#[test]
fn a_chain_or_a_service_that_refused_says_its_own_reason() {
    let error = MetadataError::chain(ChainError::RevocationUnknown);
    assert_eq!(error.reason(), MetadataKind::Chain);
    assert_eq!(error.chain_error(), Some(ChainError::RevocationUnknown));
    let said = ChainError::RevocationUnknown.to_string();
    assert_eq!(
        error.to_string(),
        format!("{}: {said}", MetadataKind::Chain)
    );
    assert_eq!(error.source().unwrap().to_string(), said);
    let wait = Some(Duration::from_secs(60));
    let error = MetadataError::answered(ServiceAnswer::of(429).waiting(wait));
    assert_eq!(error.reason(), MetadataKind::Answered);
    assert_eq!((error.status(), error.retry_after()), (Some(429), wait));
    assert!(error.to_string().ends_with(" (429)"), "{error}");
    let url = SecretText::plain("https://mds.example/");
    let silent = HttpError::new(UnansweredKind::TimedOut, &url, "no answer");
    let error = MetadataError::from(silent.clone());
    let timed_out = MetadataKind::Unanswered(UnansweredKind::TimedOut);
    assert_eq!(error.reason(), timed_out);
    assert_eq!(error.unanswered_by(), Some(&silent));
    assert_eq!(error.source().unwrap().to_string(), silent.to_string());
}
