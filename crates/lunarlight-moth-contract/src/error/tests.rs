use std::error::Error as _;

use lunarlight_schema::Schema;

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
            "header",
            "version",
            "too_large",
            "media",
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
            "the status is not a success",
            "the parameter is named as another is, or as its route's is not",
            "two of one name, types or refusals, are described otherwise",
            "the reference names no type of the contract",
            "the schema is not one that reads as types",
            "the type of a body or an answer is not an object",
            "the document is not one this contract writes",
            "the namespace is not written as PHP writes one",
            "the method or the status carries no body",
            "two names are written alike",
            "the header is not one a credential can be sent in",
            "the document is of no version of OpenAPI that is read",
            "the document holds more than is read",
            "the content type is not one a file is answered with",
        ]
    );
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
    assert!(error.source().is_none());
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
