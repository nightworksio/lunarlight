use std::error::Error as _;

use lunarlight_crypto::Algorithm;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_said::Says;
use lunarlight_secret::SecretText;

use super::*;

#[test]
fn every_kind_has_its_name_and_its_sentence() {
    let kinds = [
        (Kind::BadUrl, "bad_url"),
        (Kind::Malformed, "malformed"),
        (Kind::SpecVersion, "spec_version"),
        (Kind::KeyId, "key_id"),
        (Kind::Signature, "signature"),
        (Kind::Unverifiable, "unverifiable"),
        (Kind::Rollback, "rollback"),
        (Kind::Freeze, "freeze"),
        (Kind::Mix, "mix"),
        (Kind::TooLong, "too_long"),
        (Kind::TooManyRoots, "too_many_roots"),
        (Kind::TooManyRoles, "too_many_roles"),
        (Kind::BadPath, "bad_path"),
        (Kind::NoTarget, "no_target"),
        (Kind::WrongTarget, "wrong_target"),
        (Kind::UnknownHash, "unknown_hash"),
        (Kind::Answered, "answered"),
        (Kind::Unanswered(UnansweredKind::TimedOut), "unanswered"),
        (Kind::Store, "store"),
    ];
    let mut sentences: Vec<String> = kinds.iter().map(|(kind, _)| kind.to_string()).collect();
    for (kind, name) in kinds {
        let error = Error::from(kind);
        assert_eq!((error.reason(), error.kind()), (kind, name));
        assert_eq!(error.to_string(), kind.to_string());
        assert_eq!(error.file(), None);
        assert!(error.source().is_none());
    }
    sentences.sort();
    sentences.dedup();
    assert_eq!(sentences.len(), kinds.len());
    assert!(sentences.iter().all(|sentence| sentence.len() > 10));
}

#[test]
fn every_file_has_its_name_and_its_words() {
    for (file, name, words) in [
        (File::Root, "root", "the root"),
        (File::Timestamp, "timestamp", "the timestamp"),
        (File::Snapshot, "snapshot", "the snapshot"),
        (File::Targets, "targets", "the targets file"),
        (File::Delegated, "delegated", "a delegated targets file"),
        (File::Target, "target", "the target"),
    ] {
        assert_eq!((file.name(), file.to_string()), (name, words.to_owned()));
        let error = Error::from(Kind::Freeze).about(file);
        assert_eq!(error.to_string(), format!("{words}: it has expired"));
        // What it is about is said once, by whoever is nearest.
        assert_eq!(error.about(File::Target).file(), Some(file));
    }
}

#[test]
fn what_the_repository_answered_is_said() {
    let error = Error::status_of(503).about(File::Snapshot);
    assert_eq!((error.kind(), error.status()), ("answered", Some(503)));
    let said = "the snapshot: the repository answered with a status that is no file (503)";
    assert_eq!(error.to_string(), said);

    let address = SecretText::plain("https://tuf.example/timestamp.json");
    let away = HttpError::new(UnansweredKind::TimedOut, &address, "it is slow");
    let error = Error::from(away.clone());
    assert_eq!(error.reason(), Kind::Unanswered(UnansweredKind::TimedOut));
    assert_eq!(error.unanswered_by(), Some(&away));
    assert_eq!(error.to_string(), format!("nothing answered: {away}"));
    assert_eq!(error.source().unwrap().to_string(), away.to_string());
}

#[test]
fn what_the_verifier_or_the_store_said_is_beneath() {
    let algorithm = Algorithm::MlDsa44;
    let crypto = CryptoError::Unsupported { algorithm };
    let error = Error::unverifiable(crypto.clone());
    assert_eq!((error.crypto(), error.store()), (Some(&crypto), None));
    let said = format!("one of its signatures could not be checked: {crypto}");
    assert_eq!(error.to_string(), said);
    assert_eq!(error.source().unwrap().to_string(), crypto.to_string());

    let store = StoreError::unavailable("it is away");
    let error = Error::from(store.clone());
    assert_eq!((error.crypto(), error.store()), (None, Some(&store)));
    let said = format!("the store did not do what it was asked: {store}");
    assert_eq!(error.to_string(), said);
    assert_eq!(error.source().unwrap().to_string(), store.to_string());
}

#[test]
fn what_is_said_has_an_id() {
    assert_eq!(Kind::Freeze.said().id(), "tuf.kind.freeze");
    assert_eq!(File::Delegated.said().id(), "tuf.file.delegated");

    let expired = Error::from(Kind::Freeze);
    assert_eq!(expired.said().id(), "tuf.kind.freeze");
    assert_eq!(expired.about(File::Root).said().id(), "tuf.of_file");
    assert_eq!(Error::status_of(503).said().id(), "http.answer.status");
    let store = Error::from(StoreError::unavailable("it is away"));
    assert_eq!(store.about(File::Root).said().id(), "tuf.because");
}
