use super::*;

/// A note among the components.
const NOTE: &str =
    r#"{"schemas": {"Note": {"type": "object", "properties": {"text": {"type": "string"}}}}}"#;

/// A reference to the note.
const NAMED: &str = r##"{"$ref": "#/components/schemas/Note"}"##;

/// What an operation that answers JSON of `schema` says of its answers.
fn answer(schema: &str) -> String {
    format!(
        r#""responses": {{"200": {{"description": "It.", "content": {{"application/json": {{"schema": {schema}}}}}}}}}"#
    )
}

/// The contract of `GET /notes` that answers JSON of `schema`, in a
/// document of `components`, and what it skips.
fn answering(schema: &str, components: &str) -> (Contract, Vec<Skipped>) {
    read("get", &answer(schema), components)
}

/// What the one operation of `contract` answers with, and whether with a
/// list of it.
fn answered(contract: &Contract) -> (Option<&str>, bool) {
    let success = &contract.operations()[0].successes()[0];
    (success.answer(), success.is_list())
}

#[test]
fn a_route_that_lists_is_kept_as_a_list_of_the_type_of_its_items() {
    let list = format!(r#"{{"type": "array", "items": {NAMED}}}"#);
    let (contract, skipped) = answering(&list, NOTE);
    assert_eq!(answered(&contract), (Some("Note"), true));
    assert_eq!(types(&contract), ["Note"]);
    assert!(skipped.is_empty(), "{:?}", places(&skipped));

    let paths = format!(r#"{{"/notes": {{"get": {{{}}}}}}}"#, answer(&list));
    let (old, skipped) = Contract::read_any(&document("3.0.3", &paths, NOTE)).unwrap();
    assert_eq!(answered(&old), (Some("Note"), true));
    assert!(skipped.is_empty(), "{:?}", places(&skipped));

    // One value is no list.
    let (contract, _) = answering(NAMED, NOTE);
    assert_eq!(answered(&contract), (Some("Note"), false));
}

#[test]
fn a_list_of_items_written_in_place_names_their_type_after_its_operation() {
    let (contract, skipped) = answering(
        r#"{"type": "array", "items": {"type": "object", "properties": {"text": {"type": "string"}}}}"#,
        "{}",
    );
    assert_eq!(answered(&contract), (Some("GetNotesAnswer"), true));
    let held: Vec<(&str, &str)> = contract.types().collect();
    assert_eq!(
        held,
        [(
            "GetNotesAnswer",
            r#"{"type":"object","properties":{"text":{"type":"string"}}}"#
        )]
    );
    assert!(skipped.is_empty(), "{:?}", places(&skipped));
}

#[test]
fn a_component_that_is_a_list_is_the_list_the_answer_that_names_it_carries() {
    let components = r##"{"schemas": {
        "Note": {"type": "object", "properties": {"text": {"type": "string"}}},
        "NoteList": {"type": "array", "minItems": 1, "items": {"$ref": "#/components/schemas/Note"}},
        "Things": {"type": "array", "items": {"type": "object", "properties": {"text": {"type": "string"}}}}
    }}"##;
    let (contract, skipped) =
        answering(r##"{"$ref": "#/components/schemas/NoteList"}"##, components);
    assert_eq!(answered(&contract), (Some("Note"), true));
    assert_eq!(types(&contract), ["Note", "NoteList", "Things"]);
    // The component is a type of the contract, with all it says.
    assert!(skipped.is_empty(), "{:?}", places(&skipped));

    let (contract, skipped) = answering(r##"{"$ref": "#/components/schemas/Things"}"##, components);
    assert_eq!(answered(&contract), (Some("GetNotesAnswer"), true));
    assert_eq!(
        types(&contract),
        ["GetNotesAnswer", "Note", "NoteList", "Things"]
    );
    assert!(skipped.is_empty(), "{:?}", places(&skipped));
}

#[test]
fn what_a_list_written_in_place_says_beside_its_items_is_listed() {
    let (contract, skipped) = answering(
        &format!(
            r#"{{"description": "Every note.", "type": "array", "minItems": 1, "items": {NAMED}}}"#
        ),
        NOTE,
    );
    assert_eq!(answered(&contract), (Some("Note"), true));
    let schema = "/paths/~1notes/get/responses/200/content/application~1json/schema";
    assert_eq!(
        places(&skipped),
        [
            (format!("{schema}/description").as_str(), "unheld"),
            (format!("{schema}/minItems").as_str(), "unheld"),
        ]
    );
}

#[test]
fn a_body_that_is_a_list_is_read_as_one() {
    let body = format!(
        r#""requestBody": {{"required": true, "content": {{"application/json": {{"schema": {{"type": "array", "items": {NAMED}}}}}}}}}, {GONE}"#
    );
    let (contract, skipped) = read("post", &body, NOTE);
    let operation = &contract.operations()[0];
    assert_eq!(
        (operation.body_type(), operation.body_is_list()),
        (Some("Note"), true)
    );
    assert!(skipped.is_empty(), "{:?}", places(&skipped));

    let one = format!(
        r#""requestBody": {{"required": true, "content": {{"application/json": {{"schema": {NAMED}}}}}}}, {GONE}"#
    );
    let (contract, _) = read("post", &one, NOTE);
    let operation = &contract.operations()[0];
    assert_eq!(
        (operation.body_type(), operation.body_is_list()),
        (Some("Note"), false)
    );
}

#[test]
fn an_object_that_says_items_is_one_value_and_no_list() {
    let (contract, skipped) = answering(
        &format!(
            r#"{{"type": "object", "properties": {{"text": {{"type": "string"}}}}, "items": {NAMED}}}"#
        ),
        NOTE,
    );
    assert_eq!(answered(&contract), (Some("GetNotesAnswer"), false));
    assert!(
        skipped.iter().all(|part| part.kind() != "operation"),
        "{:?}",
        places(&skipped)
    );
}

#[test]
fn a_list_of_what_is_no_object_leaves_its_operation_out() {
    let components = r##"{"schemas": {
        "Note": {"type": "object"},
        "NoteList": {"type": "array", "items": {"$ref": "#/components/schemas/Note"}},
        "Lists": {"type": "array", "items": {"$ref": "#/components/schemas/NoteList"}}
    }}"##;
    for (schema, at) in [
        (
            r#"{"type": "array", "items": {"type": "string"}}"#,
            "GetNotesAnswer",
        ),
        (
            r##"{"type": "array", "items": {"type": "array", "items": {"$ref": "#/components/schemas/Note"}}}"##,
            "GetNotesAnswer",
        ),
        (r##"{"$ref": "#/components/schemas/Lists"}"##, "NoteList"),
        (
            r##"{"type": "array", "items": {"$ref": "#/components/schemas/NoteList"}}"##,
            "NoteList",
        ),
    ] {
        let (contract, skipped) = answering(schema, components);
        assert!(contract.operations().is_empty(), "{schema}");
        assert_eq!(types(&contract), ["Lists", "Note", "NoteList"], "{schema}");
        assert_eq!(
            places(&skipped),
            [("/paths/~1notes/get", "operation")],
            "{schema}"
        );
        assert_eq!(refused(&skipped), (Kind::Shape, at), "{schema}");
    }
}

#[test]
fn a_reference_to_no_component_is_no_list_whatever_stands_beside_it() {
    // What stands beside a `$ref` says nothing in 3.0.
    let schema = r##"{"$ref": "#/components/schemas/Missing", "type": "array", "items": {"type": "object"}}"##;
    let paths = format!(r#"{{"/notes": {{"get": {{{}}}}}}}"#, answer(schema));
    let (contract, skipped) = Contract::read_any(&document("3.0.3", &paths, "{}")).unwrap();
    assert_eq!(contract, Contract::new());
    assert_eq!(refused(&skipped), (Kind::Reference, "Missing"));
    let at = "/paths/~1notes/get/responses/200/content/application~1json/schema";
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get", "operation"),
            (format!("{at}/type").as_str(), "keyword"),
            (format!("{at}/items").as_str(), "keyword"),
        ]
    );
}

#[test]
fn a_stream_of_events_each_a_list_leaves_its_operation_out() {
    let (contract, skipped) = read(
        "get",
        &format!(
            r#""responses": {{"200": {{"description": "It.", "content": {{"text/event-stream": {{"schema": {{"type": "array", "items": {NAMED}}}}}}}}}}}"#
        ),
        NOTE,
    );
    assert_eq!(named(&contract), Vec::<&str>::new());
    assert_eq!(
        refused(&skipped),
        (
            Kind::Unread,
            "/paths/~1notes/get/responses/200/content/text~1event-stream"
        )
    );
}
