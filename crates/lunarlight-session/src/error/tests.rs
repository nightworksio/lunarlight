use std::collections::BTreeSet;
use std::error::Error as _;

use lunarlight_rand::RandomError;
use lunarlight_said::Says as _;

use super::*;
use crate::KINDS;

#[test]
fn each_kind_has_a_name_and_a_sentence_of_its_own() {
    let names: BTreeSet<&str> = KINDS.iter().map(|kind| kind.name()).collect();
    let said: BTreeSet<String> = KINDS.iter().map(ToString::to_string).collect();
    assert_eq!((names.len(), said.len()), (KINDS.len(), KINDS.len()));
    for name in names {
        assert!(
            name.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
            "{name}"
        );
    }
}

#[test]
fn the_first_two_refuse_a_request_and_the_rest_are_the_callers() {
    let refused: Vec<Kind> = KINDS.into_iter().filter(|kind| kind.refused()).collect();
    assert_eq!(refused, KINDS[..2]);
}

#[test]
fn an_error_is_its_kind_and_says_what_the_source_said() {
    let error = Error::from(Kind::CrossOrigin);
    assert_eq!(error.reason(), Kind::CrossOrigin);
    assert_eq!(error.kind(), "cross_origin");
    assert_eq!(
        error.to_string(),
        "the request was sent by another site's page"
    );
    assert!(error.source().is_none());
    let unavailable = RandomError::unavailable("no entropy");
    let error = Error::random(unavailable.clone());
    assert_eq!(error.kind(), "unrandom");
    assert_eq!(
        error.to_string(),
        format!("no random bytes could be drawn: {unavailable}")
    );
    assert_eq!(error.source().unwrap().to_string(), unavailable.to_string());
}

/// What the source of random bytes said is a message of its own for the log,
/// and in nothing that leaves for whoever sent the request.
#[test]
fn what_an_error_says_is_an_id_and_the_sources_words_are_private() {
    let error = Error::random(RandomError::unavailable("no entropy"));
    assert_eq!(
        error.said().json(),
        r#"{"id":"said.unrandom.because","arguments":{"reason":null}}"#
    );
    assert!(matches!(
        error.said().arguments()[0].argument(),
        lunarlight_said::Argument::Said(why) if why.id() == "rand.unavailable"
    ));
    for kind in KINDS {
        let group = if kind.refused() { "refused" } else { "unmade" };
        // Missing random bytes are said as every crate says them.
        let id = match kind {
            Kind::Unrandom => "said.refused.unrandom".to_owned(),
            _ => format!("session.{group}.{}", kind.name()),
        };
        assert_eq!(kind.said().id(), id);
        assert_eq!(Error::new(kind).said().id(), id);
    }
}
