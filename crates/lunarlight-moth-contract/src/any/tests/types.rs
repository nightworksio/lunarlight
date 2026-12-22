use super::*;
use crate::any::types::ROUNDS;

/// A response of JSON of the component `name`.
fn of(name: &str) -> String {
    format!(
        r##""responses": {{"200": {{"description": "It.", "content": {{"application/json": {{"schema": {{"$ref": "#/components/schemas/{name}"}}}}}}}}}}"##
    )
}

/// The names of the types of `contract`.
fn types(contract: &Contract) -> Vec<&str> {
    contract.types().map(|(name, _)| name).collect()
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
    let (contract, skipped) = read("get", &of("Good"), &components(ROUNDS));
    assert_eq!(types(&contract), ["Good"]);
    assert_eq!(contract.operations().len(), 1);
    assert_eq!(skipped.len(), ROUNDS);
    assert!(skipped.iter().all(|part| part.reason() == Reason::Schema));

    let more = one("get", &of("Good"), &components(ROUNDS.saturating_add(1)));
    let error = Contract::read_any(&more).unwrap_err();
    assert_eq!(error.reason(), Kind::Schema);
    assert!(error.at().starts_with("Bad"));
}
