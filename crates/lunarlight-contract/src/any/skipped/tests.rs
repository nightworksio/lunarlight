use lunarlight_said::Says as _;

use super::*;
use crate::error::Kind;

#[test]
fn each_reason_has_its_name_and_its_sentence() {
    let named: Vec<&str> = Reason::ALL.iter().map(|reason| reason.name()).collect();
    assert_eq!(
        named,
        [
            "unheld",
            "operation",
            "parameter",
            "parameter_schema",
            "optional_body",
            "media_type",
            "sent_as_json",
            "response",
            "security",
            "reference",
            "keyword",
            "schema",
            "unsaid",
        ]
    );
    let said: Vec<String> = Reason::ALL.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "a contract holds no such part",
            "the operation is not one a contract holds",
            "the parameter is of no path and no query",
            "the parameter is kept as text",
            "the body is kept as one every request sends",
            "the media type is not the one read",
            "the media type is sent and asked for as application/json",
            "the response names no problem by its code",
            "the security is not one credential of a contract",
            "the reference is not followed",
            "the keyword is none of JSON Schema 2020-12",
            "the schema is not one that reads as types",
            "the version of OpenAPI has no word for it",
        ]
    );
}

#[test]
fn a_reason_narrows_where_a_client_calls_otherwise_than_the_document_says() {
    let narrowing: Vec<Reason> = Reason::ALL
        .into_iter()
        .filter(|reason| reason.narrows())
        .collect();
    assert_eq!(
        narrowing,
        [
            Reason::Operation,
            Reason::Parameter,
            Reason::SentAsJson,
            Reason::Security,
            Reason::Reference,
            Reason::Schema,
        ]
    );
}

#[test]
fn a_part_skipped_says_where_and_why() {
    let skipped = Skipped::new(Reason::MediaType, "/paths/~1notes".to_owned());
    assert_eq!(skipped.at(), "/paths/~1notes");
    assert_eq!(skipped.reason(), Reason::MediaType);
    assert_eq!(skipped.kind(), "media_type");
    assert!(skipped.error().is_none());
    assert_eq!(
        skipped.to_string(),
        "the media type is not the one read: /paths/~1notes"
    );
    assert_eq!(
        skipped.said().json(),
        concat!(
            r#"{"id":"contract.part.at","arguments":{"what":"#,
            r#"{"id":"contract.reason.media_type","arguments":{}},"where":null}}"#
        )
    );
}

#[test]
fn a_part_refused_keeps_what_the_contract_said_of_it() {
    let error = Error::new(Kind::Shape, "Notes");
    let skipped = Skipped::with(
        Reason::Operation,
        "/paths/~1notes/get".to_owned(),
        error.clone(),
    );
    assert_eq!(skipped.error(), Some(&error));
    assert_eq!(skipped.kind(), "operation");
}
