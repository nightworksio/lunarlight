use lunarlight_json::{Options, parse};

use super::*;
use crate::testing::{Leaf, Note, everything, notes};
use crate::{Kind, Operation, diff};

/// A contract of notes beside a stream of them.
fn streaming() -> Contract {
    notes()
        .with(Operation::get("followNotes", "/notes/events").streams::<Note>(200))
        .unwrap()
}

/// The content of the stream in `document`.
fn content(document: &serde_json::Value) -> &serde_json::Value {
    &document["paths"]["/notes/events"]["get"]["responses"]["200"]["content"]
}

/// The document of [`streaming`] in 3.2, as JSON for a test to change.
fn document() -> serde_json::Value {
    let written = streaming().openapi_in(Version::V3_2, "Notes", "1.0.0");
    serde_json::from_str(&written).unwrap()
}

#[test]
fn a_document_of_3_2_says_what_each_event_of_a_stream_is_and_is_read_back() {
    let document = document();
    assert_eq!(document["openapi"], "3.2.1");
    assert_eq!(
        content(&document),
        &serde_json::json!({ "text/event-stream": { "itemSchema": {
            "type": "object",
            "properties": { "data": {
                "type": "string",
                "contentMediaType": "application/json",
                "contentSchema": { "$ref": "#/components/schemas/Note" },
            } },
            "required": ["data"],
        } } })
    );
    let written = streaming().openapi_in(Version::V3_2, "Notes", "1.0.0");
    let read = Contract::read(&written).unwrap();
    assert_eq!(read.openapi_in(Version::V3_2, "Notes", "1.0.0"), written);
    let (any, skipped) = Contract::read_any(&written).unwrap();
    assert_eq!(skipped.len(), 0);
    assert_eq!(any, read);
}

#[test]
fn a_contract_is_one_whichever_version_it_is_written_in() {
    for contract in [notes(), everything(), streaming()] {
        let older = contract.openapi("Notes", "1.0.0");
        assert_eq!(contract.openapi_in(Version::V3_1, "Notes", "1.0.0"), older);
        let newer = contract.openapi_in(Version::V3_2, "Notes", "1.0.0");
        let [older, newer] = [older, newer].map(|written| Contract::read(&written).unwrap());
        assert_eq!(older, newer);
        assert_eq!(diff(&older, &newer).differences().len(), 0);
    }
}

#[test]
fn a_document_of_no_stream_differs_in_its_version_alone() {
    let older = notes().openapi("Notes", "1.0.0");
    let newer = notes().openapi_in(Version::V3_2, "Notes", "1.0.0");
    assert_eq!(older.replacen("3.1.1", "3.2.1", 1), newer);
}

#[test]
fn a_stream_said_as_another_version_says_one_is_unread() {
    let at = "/paths/~1notes~1events/get/responses/200/content/text~1event-stream";
    let refused = |document: &serde_json::Value| {
        let error = Contract::read(&document.to_string()).unwrap_err();
        (error.reason(), error.at().to_owned())
    };
    let mut newer = document();
    newer["openapi"] = serde_json::json!("3.1.1");
    assert_eq!(refused(&newer), (Kind::Unread, at.to_owned()));
    let older = streaming().openapi("Notes", "1.0.0");
    let mut older: serde_json::Value = serde_json::from_str(&older).unwrap();
    older["openapi"] = serde_json::json!("3.2.0");
    assert_eq!(refused(&older), (Kind::Unread, at.to_owned()));
}

#[test]
fn an_event_whose_data_is_not_json_of_a_schema_says_no_type() {
    let read = |item: &str| {
        let document = parse(item, &Options::new()).unwrap();
        data(document.root()).map(|node| node.raw().to_owned())
    };
    let of = |data: &str| format!(r#"{{"properties": {{"data": {data}}}}}"#);
    for media in [
        "application/json",
        "Application/JSON",
        "application/hal+json",
    ] {
        let item = of(&format!(
            r#"{{"contentMediaType": "{media}", "contentSchema": {{}}}}"#
        ));
        assert_eq!(read(&item).as_deref(), Some("{}"), "{media}");
    }
    for item in [
        "{}".to_owned(),
        r#"{"properties": {}}"#.to_owned(),
        of(r#"{"type": "string"}"#),
        of(r#"{"contentSchema": {}}"#),
        of(r#"{"contentMediaType": 1, "contentSchema": {}}"#),
        of(r#"{"contentMediaType": "text/csv", "contentSchema": {}}"#),
        of(r#"{"contentMediaType": "application/json"}"#),
    ] {
        assert_eq!(read(&item), None, "{item}");
    }
}

#[test]
fn what_3_1_leaves_out_is_the_items_of_each_stream() {
    let contract = streaming()
        .with(Operation::get("followLeaves", "/leaves").streams::<Leaf>(203))
        .unwrap();
    let unsaid = contract.unsaid(Version::V3_1);
    let places: Vec<(&str, &str)> = unsaid.iter().map(|part| (part.kind(), part.at())).collect();
    assert_eq!(
        places,
        [
            (
                "unsaid",
                "/paths/~1notes~1events/get/responses/200/content/text~1event-stream/itemSchema"
            ),
            (
                "unsaid",
                "/paths/~1leaves/get/responses/203/content/text~1event-stream/itemSchema"
            ),
        ]
    );
    assert_eq!(contract.unsaid(Version::V3_2), Vec::<Skipped>::new());
    assert_eq!(notes().unsaid(Version::V3_1), Vec::<Skipped>::new());
}
