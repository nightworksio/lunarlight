use std::error::Error as _;

use lunarlight_said::Says as _;

use super::*;

const KINDS: [(Kind, &str); 31] = [
    (Kind::TrustedRoot, "trusted_root"),
    (Kind::Rule, "rule"),
    (Kind::Bundle, "bundle"),
    (Kind::MediaType, "media_type"),
    (Kind::NoCertificate, "no_certificate"),
    (Kind::Certificate, "certificate"),
    (Kind::Content, "content"),
    (Kind::Version, "version"),
    (Kind::NoEntry, "no_entry"),
    (Kind::Timestamp, "timestamp"),
    (Kind::Log, "log"),
    (Kind::Promise, "promise"),
    (Kind::NoProof, "no_proof"),
    (Kind::Checkpoint, "checkpoint"),
    (Kind::Proof, "proof"),
    (Kind::NoTime, "no_time"),
    (Kind::Ahead, "ahead"),
    (Kind::Chain, "chain"),
    (Kind::Unlisted, "unlisted"),
    (Kind::Identity, "identity"),
    (Kind::Issuer, "issuer"),
    (Kind::Subject, "subject"),
    (Kind::Claim, "claim"),
    (Kind::Entry, "entry"),
    (Kind::EntryKind, "entry_kind"),
    (Kind::Signature, "signature"),
    (Kind::Digest, "digest"),
    (Kind::PayloadType, "payload_type"),
    (Kind::Statement, "statement"),
    (Kind::Artifact, "artifact"),
    (Kind::Unverifiable, "unverifiable"),
];

#[test]
fn each_kind_has_a_name_and_a_sentence_of_its_own() {
    let mut said: Vec<String> = KINDS
        .iter()
        .map(|(kind, name)| {
            let error = Error::from(*kind);
            assert_eq!(error.kind(), *name);
            assert_eq!(error.reason(), *kind);
            assert_eq!(error.to_string(), kind.to_string());
            assert_eq!(error.said().id(), format!("sigstore.kind.{name}"));
            assert!(error.source().is_none(), "{name}");
            assert_eq!(error.identity(), None, "{name}");
            error.to_string()
        })
        .collect();
    assert!(said.iter().all(|sentence| sentence.contains(' ')));
    said.sort();
    said.dedup();
    assert_eq!(said.len(), KINDS.len());
}

#[test]
fn a_chain_and_a_verifier_say_why_they_refused() {
    let chain = Error::chain(ChainError::OutOfDate);
    assert_eq!(chain.reason(), Kind::Chain);
    assert_eq!(chain.chain_error(), Some(ChainError::OutOfDate));
    assert_eq!(chain.crypto(), None);
    assert_eq!(
        chain.to_string(),
        format!("{}: {}", Kind::Chain, ChainError::OutOfDate)
    );
    let beneath = chain.source().and_then(|source| source.downcast_ref());
    assert_eq!(beneath, Some(&ChainError::OutOfDate));

    assert_eq!(chain.said().id(), "said.joined.because");

    let why = CryptoError::Refused { name: None };
    let refused = Error::unverifiable(why.clone());
    assert_eq!(refused.reason(), Kind::Unverifiable);
    assert_eq!(refused.crypto(), Some(&why));
    let beneath = refused.source().and_then(|source| source.downcast_ref());
    assert_eq!(beneath, Some(&why));
    assert_eq!(refused.chain_error(), None);
    assert_eq!(
        refused.to_string(),
        format!("{}: {why}", Kind::Unverifiable)
    );
}
