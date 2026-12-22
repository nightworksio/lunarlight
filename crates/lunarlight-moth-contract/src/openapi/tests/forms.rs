use super::*;
use crate::testing::Note;

/// A contract of an operation that streams notes as server-sent events.
fn streaming() -> Contract {
    Contract::new()
        .with(Operation::get("followNotes", "/notes/events").streams::<Note>(200))
        .unwrap()
}

/// The document of [`streaming`], as JSON for a test to change.
fn streaming_json() -> serde_json::Value {
    serde_json::from_str(&streaming().openapi("Notes", "1.0.0")).unwrap()
}

#[test]
fn a_stream_of_events_is_written_as_its_media_type_of_each_event_s_type_and_read_back() {
    let document = streaming_json();
    let answer = &document["paths"]["/notes/events"]["get"]["responses"]["200"]["content"];
    assert_eq!(
        answer,
        &serde_json::json!({
            "text/event-stream": { "schema": { "$ref": "#/components/schemas/Note" } }
        })
    );
    assert_eq!(
        document["paths"]["/notes/events"]["get"]["responses"]["200"]["description"],
        serde_json::json!("The answer.")
    );
    let written = streaming().openapi("Notes", "1.0.0");
    let read = Contract::read(&written).unwrap();
    assert_eq!(read.operations(), streaming().operations());
    assert_eq!(read.openapi("Notes", "1.0.0"), written);
    let mut inline = streaming_json();
    inline["paths"]["/notes/events"]["get"]["responses"]["200"]["content"]["text/event-stream"]["schema"] = serde_json::json!({
        "type": "object",
        "properties": { "note": { "$ref": "#/components/schemas/Note" } }
    });
    let read = Contract::read(&inline.to_string()).unwrap();
    let success = &read.operations()[0].successes()[0];
    assert_eq!(
        (success.answer(), success.form()),
        (Some("FollowNotesAnswer"), Form::Events)
    );
}

#[test]
fn a_stream_beside_another_success_or_a_body_of_events_is_unread() {
    let at = "/paths/~1notes~1events/get";
    let mut beside = streaming_json();
    beside["paths"]["/notes/events"]["get"]["responses"]["202"] =
        serde_json::json!({ "description": "Accepted." });
    assert_eq!(
        unread(&beside.to_string()),
        (
            Kind::Unread,
            format!("{at}/responses/200/content/text~1event-stream")
        )
    );
    let mut sent = streaming_json();
    sent["paths"]["/notes/events"]["get"]["requestBody"] = serde_json::json!({
        "required": true,
        "content": { "text/event-stream": { "schema": { "$ref": "#/components/schemas/Note" } } }
    });
    assert_eq!(
        unread(&sent.to_string()),
        (
            Kind::Unread,
            format!("{at}/requestBody/content/text~1event-stream")
        )
    );
}

/// A contract of an operation that answers a file in memory and one that
/// streams it.
fn files() -> Contract {
    [
        Operation::get("exportNote", "/notes/{id}/export").answers_file(200, Held::Memory),
        Operation::get("downloadNote", "/notes/{id}/download").answers_file(200, Held::Stream),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
    .unwrap()
}

/// The document of [`files`], as JSON for a test to change.
fn files_json() -> serde_json::Value {
    serde_json::from_str(&files().openapi("Notes", "1.0.0")).unwrap()
}

#[test]
fn a_file_is_written_as_octets_streamed_where_a_client_streams_it_and_read_back() {
    let document = files_json();
    let content =
        |path: &str| document["paths"][path]["get"]["responses"]["200"]["content"].clone();
    assert_eq!(
        content("/notes/{id}/export"),
        serde_json::json!({ "application/octet-stream": {} })
    );
    assert_eq!(
        content("/notes/{id}/download"),
        serde_json::json!({ "application/octet-stream": { "x-streamed": true } })
    );
    assert_eq!(
        document["paths"]["/notes/{id}/export"]["get"]["responses"]["200"]["description"],
        serde_json::json!("The file.")
    );
    let written = files().openapi("Notes", "1.0.0");
    let read = Contract::read(&written).unwrap();
    assert_eq!(read, files());
    let held: Vec<Form> = read
        .operations()
        .iter()
        .map(|operation| operation.successes()[0].form())
        .collect();
    assert!(held.contains(&Form::File(Held::Memory)), "{held:?}");
    assert!(held.contains(&Form::File(Held::Stream)), "{held:?}");
}

#[test]
fn a_file_said_otherwise_or_beside_another_success_is_unread() {
    let media =
        "/paths/~1notes~1{id}~1download/get/responses/200/content/application~1octet-stream";
    for said in [
        serde_json::json!({ "x-streamed": false }),
        serde_json::json!({ "x-streamed": true, "schema": {} }),
        serde_json::json!({ "x-held": true }),
        serde_json::json!(3),
    ] {
        let mut document = files_json();
        document["paths"]["/notes/{id}/download"]["get"]["responses"]["200"]["content"]["application/octet-stream"] =
            said;
        assert_eq!(
            unread(&document.to_string()),
            (Kind::Unread, media.to_owned())
        );
    }
    let mut beside = files_json();
    beside["paths"]["/notes/{id}/download"]["get"]["responses"]["202"] =
        serde_json::json!({ "description": "Accepted." });
    assert_eq!(
        unread(&beside.to_string()),
        (
            Kind::Unread,
            "/paths/~1notes~1{id}~1download/get/responses/200".to_owned()
        )
    );
}

#[test]
fn a_file_beside_another_media_type_is_unread() {
    let mut document = files_json();
    document["paths"]["/notes/{id}/export"]["get"]["responses"]["200"]["content"]["text/plain"] =
        serde_json::json!({});
    assert_eq!(
        unread(&document.to_string()),
        (
            Kind::Unread,
            "/paths/~1notes~1{id}~1export/get/responses/200/content".to_owned()
        )
    );
}

#[test]
fn an_answer_of_a_media_type_that_is_neither_json_nor_events_is_unread() {
    let mut document = streaming_json();
    document["paths"]["/notes/events"]["get"]["responses"]["200"]["content"] = serde_json::json!({
        "text/plain": { "schema": { "$ref": "#/components/schemas/Note" } }
    });
    assert_eq!(
        unread(&document.to_string()),
        (
            Kind::Unread,
            "/paths/~1notes~1events/get/responses/200/content/text~1plain".to_owned()
        )
    );
}
