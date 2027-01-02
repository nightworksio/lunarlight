use super::*;
use crate::any::types::MOST_ROUNDS;

/// A response of JSON of the component `name`.
fn of(name: &str) -> String {
    format!(
        r##""responses": {{"200": {{"description": "It.", "content": {{"application/json": {{"schema": {{"$ref": "#/components/schemas/{name}"}}}}}}}}}}"##
    )
}

#[test]
fn a_type_whose_schema_does_not_read_is_left_out_with_each_type_that_names_it() {
    let components = r##"{"schemas": {
        "Bad": {"type": "nope"},
        "Good": {"type": "object"},
        "Holder": {"type": "object", "properties": {"bad": {"$ref": "#/components/schemas/Bad"}}},
        "Outer": {"type": "object", "properties": {"holder": {"$ref": "#/components/schemas/Holder"}, "good": {"$ref": "#/components/schemas/Good"}}}
    }}"##;
    let (contract, skipped) = read("get", &of("Outer"), components);
    assert_eq!(types(&contract), ["Good"]);
    assert_eq!(named(&contract), Vec::<&str>::new());
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get", "operation"),
            ("/components/schemas/Bad", "schema"),
            ("/components/schemas/Holder", "reference"),
            ("/components/schemas/Outer", "reference"),
        ]
    );
    let operation = skipped[0].error().unwrap();
    assert_eq!(
        (operation.reason(), operation.at()),
        (Kind::Reference, "Outer")
    );
    let schema = skipped[1].error().unwrap();
    assert_eq!((schema.reason(), schema.at()), (Kind::Schema, "Bad"));
    assert!(schema.schema_error().is_some());
    assert!(skipped[2].error().is_none());
}

#[test]
fn a_type_keeps_a_format_no_one_knows() {
    let components = r#"{"schemas": {
        "Call": {"type": "object", "properties": {"to": {"type": "string", "format": "phone"}}}
    }}"#;
    let (contract, skipped) = read("get", &of("Call"), components);
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(contract.operations().len(), 1);
    let held: Vec<(&str, &str)> = contract.types().collect();
    assert_eq!(
        held,
        [(
            "Call",
            r#"{"type":"object","properties":{"to":{"type":"string","format":"phone"}}}"#
        )]
    );
}

#[test]
fn a_type_that_names_no_type_of_the_document_is_left_out() {
    let components = r##"{"schemas": {
        "Away": {"type": "object", "properties": {"a": {"$ref": "https://notes.example/a.json"}}},
        "Lost": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/Missing"}}},
        "Kept": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/Kept"}}}
    }}"##;
    let (contract, skipped) = read("get", &of("Kept"), components);
    assert_eq!(types(&contract), ["Kept"]);
    assert_eq!(contract.operations().len(), 1);
    assert_eq!(
        places(&skipped),
        [
            ("/components/schemas/Away/properties/a/$ref", "reference"),
            ("/components/schemas/Lost", "reference"),
        ]
    );
}

#[test]
fn types_that_name_each_other_are_left_out_once_each() {
    let components = r##"{"schemas": {
        "A": {"type": "object", "properties": {"b": {"$ref": "#/components/schemas/B"}, "x": {"$ref": "x.json"}}},
        "B": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}, "y": {"$ref": "y.json"}}},
        "C": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}, "b": {"$ref": "#/components/schemas/B"}}}
    }}"##;
    let (contract, skipped) = read("get", GONE, components);
    assert_eq!(types(&contract), Vec::<&str>::new());
    assert_eq!(
        places(&skipped),
        [
            ("/components/schemas/A/properties/x/$ref", "reference"),
            ("/components/schemas/B/properties/y/$ref", "reference"),
            ("/components/schemas/C", "reference"),
        ]
    );
}

#[test]
fn an_operation_that_names_no_type_of_the_document_is_left_out() {
    let (contract, skipped) = read("get", &of("Missing"), "{}");
    assert_eq!(contract, Contract::new());
    assert_eq!(places(&skipped), [("/paths/~1notes/get", "operation")]);
    assert_eq!(refused(&skipped), (Kind::Reference, "Missing"));
}

#[test]
fn as_many_schemas_that_do_not_read_as_are_left_out_one_by_one_are_listed_and_one_more_is_refused()
{
    let components = |count: usize| {
        let each: Vec<String> = (0..count)
            .map(|at| format!(r#""Bad{at}": {{"type": "nope"}}"#))
            .collect();
        format!(
            r#"{{"schemas": {{"Good": {{"type": "object", "properties": {{"text": {{"type": "string"}}}}}}, {}}}}}"#,
            each.join(",")
        )
    };
    let (contract, skipped) = read("get", &of("Good"), &components(MOST_ROUNDS));
    assert_eq!(types(&contract), ["Good"]);
    assert_eq!(contract.operations().len(), 1);
    assert_eq!(skipped.len(), MOST_ROUNDS);
    assert!(skipped.iter().all(|part| part.reason() == Reason::Schema));

    let more = one(
        "get",
        &of("Good"),
        &components(MOST_ROUNDS.saturating_add(1)),
    );
    let error = Contract::read_any(&more).unwrap_err();
    assert_eq!(error.reason(), Kind::Schema);
    assert!(error.at().starts_with("Bad"));
}

/// A body of an object written in place, which each request sends, of an
/// operation that answers nothing: one the contract refuses of a `GET`,
/// which reads no body.
fn sending(schema: &str) -> String {
    format!(
        r#""requestBody": {{"required": true, "content": {{"application/json": {{"schema": {schema}}}}}}}, {GONE}"#
    )
}

#[test]
fn a_type_written_in_place_of_an_operation_the_contract_refuses_is_no_type_of_it() {
    let (contract, skipped) = read("get", &sending(r#"{"type": "object"}"#), "{}");
    assert_eq!(contract, Contract::new());
    assert_eq!(places(&skipped), [("/paths/~1notes/get", "operation")]);
    assert_eq!(refused(&skipped), (Kind::Body, "get notes"));

    // The types that stay are read as the document without the operation
    // writes them.
    let components = r#"{"schemas": {"Kept": {"type": "object"}}}"#;
    let (contract, _) = read("get", &sending(r#"{"type": "object"}"#), components);
    assert_eq!(types(&contract), ["Kept"]);
    let (alone, _) = Contract::read_any(&document("3.1.0", "{}", components)).unwrap();
    assert_eq!(contract, alone);
    assert_eq!(
        contract.model().map(|model| model.definitions().len()),
        Some(1)
    );

    // An operation that names a type left out is refused as well.
    let lost = r#"{"schemas": {"Lost": {"type": "nope"}}}"#;
    let answering = r##""requestBody": {"required": true, "content": {"application/json": {"schema": {"type": "object"}}}},
        "responses": {"200": {"description": "It.", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Lost"}}}}}"##;
    let (contract, skipped) = read("post", answering, lost);
    assert_eq!(contract, Contract::new());
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/post", "operation"),
            ("/components/schemas/Lost", "schema"),
        ]
    );
}

#[test]
fn a_type_written_in_place_of_an_operation_the_contract_holds_stays() {
    let (contract, skipped) = read(
        "post",
        &sending(r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#),
        "{}",
    );
    assert_eq!(types(&contract), ["PostNotesBody"]);
    assert_eq!(contract.operations().len(), 1);
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_type_written_in_place_that_another_type_names_stays_where_its_operation_does_not() {
    let components = r##"{"schemas": {"Holder": {
        "type": "object",
        "properties": {"body": {"$ref": "#/components/schemas/GetNotesBody"}}
    }}}"##;
    let (contract, skipped) = read("get", &sending(r#"{"type": "object"}"#), components);
    assert_eq!(named(&contract), Vec::<&str>::new());
    assert_eq!(types(&contract), ["GetNotesBody", "Holder"]);
    assert_eq!(
        contract.model().map(|model| model.definitions().len()),
        Some(2)
    );
    assert_eq!(places(&skipped), [("/paths/~1notes/get", "operation")]);

    // One that names itself alone is named by no type that stays.
    let itself = r##"{"type": "object", "properties": {"next": {"$ref": "#/components/schemas/GetNotesBody"}}}"##;
    let (contract, _) = read("get", &sending(itself), "{}");
    assert_eq!(contract, Contract::new());
}
