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
        "The answer."
    );
    let written = streaming().openapi("Notes", "1.0.0");
    let read = Contract::read(&written).unwrap();
    assert_eq!(read.operations(), streaming().operations());
    assert_eq!(read.model(), streaming().model());
    assert_eq!(read.openapi("Notes", "1.0.0"), written);
    let mut inline = streaming_json();
    inline["paths"]["/notes/events"]["get"]["responses"]["200"]["content"]["text/event-stream"]["schema"] =
        serde_json::json!({ "type": "object", "properties": { "text": { "type": "string" } } });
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
        "The file."
    );
    let written = files().openapi("Notes", "1.0.0");
    let read = Contract::read(&written).unwrap();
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

/// A contract of an operation that answers a picture in memory and one
/// that streams a document.
fn pictures() -> Contract {
    [
        Operation::get("showPicture", "/notes/{id}/picture").answers_file_of(
            200,
            Held::Memory,
            "image/png",
        ),
        Operation::get("printNote", "/notes/{id}/print").answers_file_of(
            200,
            Held::Stream,
            "application/pdf",
        ),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
    .unwrap()
}

/// The document of [`pictures`] whose picture answers with `content`,
/// read back.
fn pictured(content: &serde_json::Value) -> Result<Contract, Error> {
    let mut document: serde_json::Value =
        serde_json::from_str(&pictures().openapi("Notes", "1.0.0")).unwrap();
    document["paths"]["/notes/{id}/picture"]["get"]["responses"]["200"]["content"] =
        content.clone();
    Contract::read(&document.to_string())
}

#[test]
fn a_file_of_a_content_type_is_written_as_that_media_type_and_read_back() {
    let written = pictures().openapi("Notes", "1.0.0");
    let document: serde_json::Value = serde_json::from_str(&written).unwrap();
    let content =
        |path: &str| document["paths"][path]["get"]["responses"]["200"]["content"].clone();
    assert_eq!(
        content("/notes/{id}/picture"),
        serde_json::json!({ "image/png": {} })
    );
    assert_eq!(
        content("/notes/{id}/print"),
        serde_json::json!({ "application/pdf": { "x-streamed": true } })
    );
    let read = Contract::read(&written).unwrap();
    assert_eq!(read, pictures());
    assert_eq!(read.openapi("Notes", "1.0.0"), written);
    let filed: Vec<(Form, Option<&str>)> = read
        .operations()
        .iter()
        .map(|operation| {
            let success = &operation.successes()[0];
            (success.form(), success.content_type())
        })
        .collect();
    assert_eq!(
        filed,
        [
            (Form::File(Held::Memory), Some("image/png")),
            (Form::File(Held::Stream), Some("application/pdf")),
        ]
    );
    // A file of any content type is read back as one of none.
    let read = Contract::read(&files().openapi("Notes", "1.0.0")).unwrap();
    assert_eq!(read, files());
    for operation in read.operations() {
        assert_eq!(operation.successes()[0].content_type(), None);
    }
}

#[test]
fn one_media_type_that_is_neither_json_nor_events_is_read_as_a_file_of_it() {
    let filed = |content: serde_json::Value| {
        let read = pictured(&content).unwrap();
        let success = read.operations()[0].successes()[0].clone();
        (success.form(), success.content_type().map(str::to_owned))
    };
    assert_eq!(
        filed(serde_json::json!({ "text/plain": {} })),
        (Form::File(Held::Memory), Some("text/plain".to_owned()))
    );
    assert_eq!(
        filed(serde_json::json!({ "Image/JPEG": { "x-streamed": true } })),
        (Form::File(Held::Stream), Some("image/jpeg".to_owned()))
    );
    assert_eq!(
        filed(serde_json::json!({ "*/*": {} })),
        (Form::File(Held::Memory), None)
    );
    // JSON and events are of a type, which they must name.
    let at = "/paths/~1notes~1{id}~1picture/get/responses/200/content";
    for media in ["application/json", "text/event-stream"] {
        let error = pictured(&serde_json::json!({ media: {} })).unwrap_err();
        assert_eq!(
            (error.reason(), error.at().to_owned()),
            (Kind::Unread, format!("{at}/{}", media.replace('/', "~1")))
        );
    }
    // A file says no more than how it is held, and is of one media type
    // that is a type and a subtype.
    let error = pictured(&serde_json::json!({ "image/png": { "schema": {} } })).unwrap_err();
    assert_eq!(
        (error.reason(), error.at().to_owned()),
        (Kind::Unread, format!("{at}/image~1png"))
    );
    let error = pictured(&serde_json::json!({ "image/png": {}, "image/jpeg": {} })).unwrap_err();
    assert_eq!(
        (error.reason(), error.at().to_owned()),
        (Kind::Unread, at.to_owned())
    );
    let error = pictured(&serde_json::json!({ "image/png; q=1": {} })).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::Media, "image/png; q=1")
    );
}

#[test]
fn a_media_type_of_the_suffix_json_is_json_and_no_file_and_none_a_document_is_written_with() {
    // JSON is of a type, so it is no file; a document is written with
    // `application/json` alone, so another is not read back.
    let at = "/paths/~1notes~1{id}~1picture/get/responses/200/content";
    for (media, pointer) in [
        ("application/vnd.api+json", "application~1vnd.api+json"),
        ("application/problem+json", "application~1problem+json"),
        ("Application/Vnd.Api+JSON", "Application~1Vnd.Api+JSON"),
        ("Application/JSON", "Application~1JSON"),
        ("Text/Event-Stream", "Text~1Event-Stream"),
    ] {
        for said in [
            serde_json::json!({}),
            serde_json::json!({ "schema": { "type": "object" } }),
        ] {
            let error = pictured(&serde_json::json!({ media: said })).unwrap_err();
            assert_eq!(
                (error.reason(), error.at().to_owned()),
                (Kind::Unread, format!("{at}/{pointer}")),
                "{media}"
            );
        }
    }
    // One that only ends alike is a file.
    let read = pictured(&serde_json::json!({ "application/json-seq": {} })).unwrap();
    assert_eq!(
        read.operations()[0].successes()[0].content_type(),
        Some("application/json-seq")
    );

    // A body of one is not read back either.
    let mut document: serde_json::Value =
        serde_json::from_str(&notes().openapi("Notes", "1.0.0")).unwrap();
    let content = &mut document["paths"]["/notes"]["post"]["requestBody"]["content"];
    let schema = content["application/json"].take();
    *content = serde_json::json!({ "application/vnd.api+json": schema });
    assert_eq!(
        unread(&document.to_string()),
        (
            Kind::Unread,
            "/paths/~1notes/post/requestBody/content/application~1vnd.api+json".to_owned()
        )
    );
}
