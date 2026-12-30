use super::*;
use crate::testing::Note;

/// A contract of an operation that answers a list of notes, and of one
/// that reads a list and answers one, or nothing.
fn listing() -> Contract {
    [
        Operation::get("listNotes", "/notes").answers_list::<Note>(200),
        Operation::put("replaceNotes", "/notes")
            .body_list::<NewNote>()
            .answers_list::<Note>(200)
            .answers_nothing(202),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
    .unwrap()
}

/// The document of [`listing`], as JSON for a test to change.
fn listing_json() -> serde_json::Value {
    serde_json::from_str(&listing().openapi("Notes", "1.0.0")).unwrap()
}

/// The contract read back from the document of [`listing`] whose `GET`
/// answers with `schema`.
fn answering(schema: &serde_json::Value) -> Result<Contract, Error> {
    let mut document = listing_json();
    document["paths"]["/notes"]["get"]["responses"]["200"]["content"]["application/json"]["schema"] =
        schema.clone();
    Contract::read(&document.to_string())
}

#[test]
fn a_list_is_written_as_an_array_whose_items_name_its_type_and_read_back() {
    let document = listing_json();
    let notes = serde_json::json!({
        "application/json": {
            "schema": { "type": "array", "items": { "$ref": "#/components/schemas/Note" } }
        }
    });
    let paths = &document["paths"]["/notes"];
    assert_eq!(paths["get"]["responses"]["200"]["content"], notes);
    assert_eq!(paths["put"]["responses"]["200"]["content"], notes);
    assert_eq!(
        paths["put"]["requestBody"],
        serde_json::json!({
            "required": true,
            "content": { "application/json": {
                "schema": { "type": "array", "items": { "$ref": "#/components/schemas/NewNote" } }
            } }
        })
    );

    let written = listing().openapi("Notes", "1.0.0");
    let read = Contract::read(&written).unwrap();
    assert_eq!(read.operations(), listing().operations());
    assert_eq!(read.model(), listing().model());
    assert_eq!(read.openapi("Notes", "1.0.0"), written);
    let [list, replace] = read.operations() else {
        panic!("two operations");
    };
    assert!(list.successes()[0].is_list());
    assert!(!list.body_is_list());
    assert_eq!(
        (replace.body_type(), replace.body_is_list()),
        (Some("NewNote"), true)
    );
    let listed: Vec<(Option<&str>, bool)> = replace
        .successes()
        .iter()
        .map(|success| (success.answer(), success.is_list()))
        .collect();
    assert_eq!(listed, [(Some("Note"), true), (None, false)]);
}

#[test]
fn a_body_and_an_answer_of_one_value_are_read_back_as_no_list() {
    let read = Contract::read(&notes().openapi("Notes", "1.0.0")).unwrap();
    for operation in read.operations() {
        assert!(!operation.body_is_list(), "{}", operation.name());
        for success in operation.successes() {
            assert!(!success.is_list(), "{}", operation.name());
        }
    }
}

#[test]
fn a_list_of_a_type_written_in_place_names_it_after_its_operation() {
    let mut inline = listing_json();
    let item =
        serde_json::json!({ "type": "object", "properties": { "text": { "type": "string" } } });
    inline["paths"]["/notes"]["get"]["responses"]["200"]["content"]["application/json"]["schema"]
        ["items"] = item.clone();
    inline["paths"]["/notes"]["put"]["responses"]["200"]["content"]["application/json"]["schema"]
        ["items"] = item.clone();
    inline["paths"]["/notes"]["put"]["requestBody"]["content"]["application/json"]["schema"]["items"] =
        item;
    let read = Contract::read(&inline.to_string()).unwrap();
    let [list, replace] = read.operations() else {
        panic!("two operations");
    };
    let success = &list.successes()[0];
    assert_eq!(
        (success.answer(), success.is_list()),
        (Some("ListNotesAnswer"), true)
    );
    assert_eq!(
        (replace.body_type(), replace.body_is_list()),
        (Some("ReplaceNotesBody"), true)
    );
    let success = &replace.successes()[0];
    assert_eq!(
        (success.answer(), success.is_list()),
        (Some("ReplaceNotesAnswer200"), true)
    );
    let placed = read.types().find(|(name, _)| *name == "ListNotesAnswer");
    assert_eq!(
        placed.map(|(_, schema)| schema),
        Some(r#"{"properties":{"text":{"type":"string"}},"type":"object"}"#)
    );
    // Written again, each is a component of its own name, and reads back so.
    let again = read.openapi("Notes", "1.0.0");
    assert_eq!(Contract::read(&again).unwrap(), read);
}

#[test]
fn a_schema_that_says_more_or_less_than_a_list_is_a_type_written_in_place() {
    let note = || serde_json::json!({ "$ref": "#/components/schemas/Note" });
    // An object that says `items` is an object, of one value.
    let read = answering(&serde_json::json!({
        "type": "object",
        "properties": { "text": { "type": "string" } },
        "items": note()
    }))
    .unwrap();
    let success = &read.operations()[0].successes()[0];
    assert_eq!(
        (success.answer(), success.is_list()),
        (Some("ListNotesAnswer"), false)
    );
    // A list that says more of itself, one of no items, and a list of
    // lists are each a type that is no object.
    for schema in [
        serde_json::json!({ "type": "array", "items": note(), "minItems": 1 }),
        serde_json::json!({ "type": "array" }),
        serde_json::json!({ "type": "array", "items": { "type": "array", "items": note() } }),
    ] {
        let error = answering(&schema).unwrap_err();
        assert_eq!(
            (error.reason(), error.at()),
            (Kind::Shape, "ListNotesAnswer"),
            "{schema}"
        );
    }
    // Items that are no object are not as a document is written.
    let error = answering(&serde_json::json!({ "type": "array", "items": true })).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (
            Kind::Unread,
            "/paths/~1notes/get/responses/200/content/application~1json/schema/items"
        )
    );
}

#[test]
fn a_stream_of_events_each_a_list_is_unread() {
    let contract = Contract::new()
        .with(Operation::get("followNotes", "/notes/events").streams::<Note>(200))
        .unwrap();
    let mut document: serde_json::Value =
        serde_json::from_str(&contract.openapi("Notes", "1.0.0")).unwrap();
    document["paths"]["/notes/events"]["get"]["responses"]["200"]["content"]["text/event-stream"]
        ["schema"] =
        serde_json::json!({ "type": "array", "items": { "$ref": "#/components/schemas/Note" } });
    assert_eq!(
        unread(&document.to_string()),
        (
            Kind::Unread,
            "/paths/~1notes~1events/get/responses/200/content/text~1event-stream".to_owned()
        )
    );
}
