use std::error::Error as _;

use lunarlight_schema::Schema;
use lunarlight_typed::Described;

use super::*;

#[test]
fn each_kind_has_its_name_and_its_sentence() {
    let named: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        named,
        [
            "unrouted",
            "repeated",
            "name",
            "template",
            "status",
            "parameter",
            "conflict",
            "reference",
            "schema",
            "shape",
            "unread",
            "namespace",
            "body",
            "collided",
            "language",
            "header",
            "version",
            "too_large",
            "media",
            "format",
            "rule",
            "retirement",
            "idempotency_key",
            "admitted_first",
        ]
    );
    let said: Vec<String> = Kind::ALL.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "the operation names no route of the application",
            "the operation is in the contract already",
            "the name is not one every client can write",
            "the template is not a path template",
            "the status is not one the operation can answer on",
            "the parameter is named as another is, or as its route's is not",
            "two of one name, types or refusals, are described otherwise",
            "the reference names no type of the contract",
            "the schema is not one that reads as types",
            "the type of a body or an answer is not an object",
            "the document is not one this contract writes",
            "the namespace is not written as PHP writes one",
            "the method or the status carries no body",
            "two names are written alike",
            "no client is written in the language",
            "the header is not one a credential can be sent in",
            "the document is of no version of OpenAPI that is read",
            "the document holds more than is read",
            "the content type is not one a file is answered with",
            "the format is not one the contract knows",
            "the kind of the rule is not a word of its own",
            "the operation goes otherwise than its route says",
            "the operation is asked with a key otherwise than its route",
            "the refusal of whom the application admits first is not named, or it admits nobody",
        ]
    );
}

#[test]
fn what_a_document_s_writer_chose_is_shown_whole_and_kept_apart() {
    for kind in Kind::ALL {
        let id = format!("contract.kind.{}", kind.name());
        assert_eq!(kind.said().id(), id);
    }
    let error = Error::new(Kind::Name, "a\u{1b}[2J");
    assert_eq!(error.at(), "a\u{1b}[2J");
    assert_eq!(
        error.to_string(),
        "the name is not one every client can write: a\\u{1b}[2J"
    );
    assert_eq!(
        error.said().json(),
        concat!(
            r#"{"id":"contract.part.at","arguments":{"what":"#,
            r#"{"id":"contract.kind.name","arguments":{}},"where":null}}"#
        )
    );
    let schema = r#"{"properties": {"mail": {"type": "string", "format": "emali"}}}"#;
    let unknown = Error::unknown(Unknown::find("Contact", schema).unwrap());
    let said = unknown.said();
    assert!(!said.json().contains("emali"), "{}", said.json());
}

#[test]
fn an_error_says_its_kind_and_where() {
    let error = Error::new(Kind::Unrouted, "GET /notes");
    assert_eq!(error.reason(), Kind::Unrouted);
    assert_eq!(error.kind(), "unrouted");
    assert_eq!(error.at(), "GET /notes");
    assert_eq!(
        error.to_string(),
        "the operation names no route of the application: GET /notes"
    );
    assert!(error.schema_error().is_none());
    assert!(error.format().is_none());
    assert!(error.source().is_none());
}

#[test]
fn a_format_no_one_knows_is_said_with_where_it_is() {
    let schema = r#"{"properties": {"mail": {"type": "string", "format": "emali"}}}"#;
    let unknown = Unknown::find("Contact", schema).unwrap();
    let error = Error::unknown(unknown.clone());
    assert_eq!(error.reason(), Kind::Format);
    assert_eq!(error.kind(), "format");
    assert_eq!(error.at(), "Contact");
    assert_eq!(error.format(), Some(&unknown));
    assert_eq!(
        error.to_string(),
        "the format is not one the contract knows: `emali` at `/properties/mail/format` of \
         `Contact`; did you mean `email`?"
    );
    assert!(error.schema_error().is_none());
    assert!(error.source().is_none());
    assert_ne!(error, Error::new(Kind::Format, "Contact"));
}

#[test]
fn a_schema_refused_is_kept_as_the_source() {
    let refused = Schema::read(r#"{"minimun": 0}"#).unwrap_err();
    let error = Error::schema("Note", refused.clone());
    assert_eq!(error.reason(), Kind::Schema);
    assert_eq!(error.at(), "Note");
    assert_eq!(error.schema_error(), Some(&refused));
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(refused.to_string())
    );
}

#[test]
fn a_type_s_own_document_is_refused_as_the_contract_refuses_the_type() {
    let refused = |described: &Described| -> Error { described.document().unwrap_err().into() };
    let note = Described::new("Note", r#"{"type":"object"}"#);
    let other = Described::new("Note", r#"{"type":"object","properties":{}}"#);
    let conflict = refused(&note.using(&other));
    assert_eq!((conflict.reason(), conflict.at()), (Kind::Conflict, "Note"));
    let shape = refused(&Described::new("Note", "{}"));
    assert_eq!((shape.reason(), shape.at()), (Kind::Shape, "Note"));
    assert!(shape.format().is_none());
    let schema = r#"{"type":"object","properties":{"at":{"type":"string","format":"emali"}}}"#;
    let format = refused(&Described::new("Note", schema));
    assert_eq!(format.reason(), Kind::Format);
    assert_eq!(format.format().and_then(Unknown::meant), Some("email"));
    let schema = refused(&Described::new("Note", r#"{"type":"object","minimun":1}"#));
    assert_eq!(schema.reason(), Kind::Schema);
    assert!(schema.schema_error().is_some());
}
