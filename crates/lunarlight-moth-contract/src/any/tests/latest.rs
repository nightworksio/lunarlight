use super::*;
use crate::{Client, Language};

/// The components of a document of 3.2: a note, an event whose data is
/// one, and media types that name them.
const COMPONENTS: &str = r##"{
    "schemas": {
        "Note": {"type": "object", "properties": {"text": {"type": "string"}}},
        "Event": {"type": "object", "properties": {
            "event": {"const": "kept"},
            "data": {"type": "string", "contentMediaType": "application/json", "contentSchema": {"$ref": "#/components/schemas/Note"}}
        }},
        "Bare": {"type": "object", "properties": {"data": {"type": "string"}}}
    },
    "mediaTypes": {
        "Note": {"schema": {"$ref": "#/components/schemas/Note"}},
        "Again": {"$ref": "#/components/mediaTypes/Note"},
        "Events": {"itemSchema": {"$ref": "#/components/schemas/Event"}},
        "Film": {"x-streamed": true}
    }
}"##;

/// The contract of the document of 3.2 of `paths`, with the members
/// `around` before them, and what it skips.
fn latest(around: &str, paths: &str) -> (Contract, Vec<Skipped>) {
    let document = document("3.2.0", paths, COMPONENTS);
    let document = document.replacen('{', &format!("{{{around}"), 1);
    Contract::read_any(&document).unwrap()
}

/// The contract of `GET /notes` of 3.2 that answers `content`, and what it
/// skips.
fn answering(content: &str) -> (Contract, Vec<Skipped>) {
    latest(
        "",
        &format!(
            r#"{{"/notes": {{"get": {{"responses": {{"200": {{"description": "It.", "content": {content}}}}}}}}}}}"#
        ),
    )
}

/// What the one operation of `contract` answers with, and in which form.
fn answer(contract: &Contract) -> (Option<&str>, Form) {
    let success = &contract.operations()[0].successes()[0];
    (success.answer(), success.form())
}

/// Where the content of the answer of [`answering`] is.
const CONTENT: &str = "/paths/~1notes/get/responses/200/content";

#[test]
fn a_stream_is_of_the_json_its_event_s_data_is() {
    let (contract, skipped) = answering(
        r##"{"text/event-stream": {"itemSchema": {"$ref": "#/components/schemas/Event"}}}"##,
    );
    assert_eq!(answer(&contract), (Some("Note"), Form::Events));
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn an_event_written_in_place_has_what_a_contract_does_not_hold_listed() {
    let (contract, skipped) = answering(
        r#"{"text/event-stream": {"example": "", "itemSchema": {
            "type": "object", "required": ["data"], "maxProperties": 3,
            "properties": {
                "id": {"type": "string"},
                "data": {
                    "type": "string", "minLength": 2, "contentMediaType": "application/json",
                    "contentSchema": {"type": "object", "properties": {"text": {"type": "string"}}}
                }
            }
        }}}"#,
    );
    assert_eq!(answer(&contract), (Some("GetNotesAnswer"), Form::Events));
    let item = format!("{CONTENT}/text~1event-stream/itemSchema");
    assert_eq!(
        places(&skipped),
        [
            (
                format!("{CONTENT}/text~1event-stream/example").as_str(),
                "unheld"
            ),
            (format!("{item}/maxProperties").as_str(), "unheld"),
            (format!("{item}/properties/id").as_str(), "unheld"),
            (
                format!("{item}/properties/data/minLength").as_str(),
                "unheld"
            ),
        ]
    );
}

#[test]
fn a_stream_whose_events_say_no_json_leaves_its_operation_out() {
    let at = format!("{CONTENT}/text~1event-stream");
    for media in [
        "{}",
        r##"{"schema": {"$ref": "#/components/schemas/Note"}}"##,
        r##"{"itemSchema": {"$ref": "#/components/schemas/Bare"}}"##,
        r##"{"itemSchema": {"$ref": "#/components/schemas/Gone"}}"##,
        r#"{"itemSchema": {"type": "object"}}"#,
    ] {
        let (contract, skipped) = answering(&format!(r#"{{"text/event-stream": {media}}}"#));
        assert_eq!(contract.operations().len(), 0, "{media}");
        assert_eq!(refused(&skipped), (Kind::Unread, at.as_str()), "{media}");
    }
}

#[test]
fn a_media_type_is_read_through_its_component() {
    let of = |media: &str, name: &str| {
        answering(&format!(
            r##"{{"{media}": {{"$ref": "#/components/mediaTypes/{name}"}}}}"##
        ))
    };
    for (media, name, held) in [
        ("application/json", "Note", (Some("Note"), Form::Json)),
        ("application/json", "Again", (Some("Note"), Form::Json)),
        ("text/event-stream", "Events", (Some("Note"), Form::Events)),
        ("video/mp4", "Film", (None, Form::File(Held::Stream))),
    ] {
        let (contract, skipped) = of(media, name);
        assert_eq!(answer(&contract), held, "{media}");
        assert_eq!(places(&skipped), Vec::<(&str, &str)>::new(), "{media}");
    }
    let (film, _) = of("video/mp4", "Film");
    let success = &film.operations()[0].successes()[0];
    assert_eq!(success.content_type(), Some("video/mp4"));
    let (contract, skipped) = of("application/json", "Gone");
    assert_eq!(contract.operations().len(), 0);
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/get", "operation"),
            (format!("{CONTENT}/application~1json").as_str(), "reference"),
        ]
    );
}

#[test]
fn a_webhook_s_media_type_is_read_through_its_component() {
    let webhook = |name: &str| {
        latest(
            &format!(
                r##""webhooks": {{"kept": {{"post": {{"requestBody": {{"content": {{"application/json": {{"$ref": "#/components/mediaTypes/{name}"}}}}}}}}}}}},"##
            ),
            "{}",
        )
    };
    let (contract, skipped) = webhook("Note");
    assert_eq!(contract.deliveries()[0].body_type(), "Note");
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
    let (contract, skipped) = webhook("Gone");
    assert_eq!(contract.deliveries().len(), 0);
    let kinds: Vec<&str> = skipped.iter().map(Skipped::kind).collect();
    assert_eq!(kinds, ["unheld", "reference"]);
}

#[test]
fn an_operation_of_a_method_no_contract_knows_is_left_out_as_one() {
    let paths = format!(
        r#"{{"/notes": {{"query": {{{GONE}}}, "additionalOperations": {{"COPY": {{{GONE}}}, "MOVE": {{{GONE}}}}}, "x-item": 1, "parameters": []}}}}"#
    );
    let (contract, skipped) = latest("", &paths);
    assert_eq!(contract.operations().len(), 0);
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/query", "operation"),
            ("/paths/~1notes/additionalOperations/COPY", "operation"),
            ("/paths/~1notes/additionalOperations/MOVE", "operation"),
            ("/paths/~1notes/x-item", "unheld"),
        ]
    );
    let errors: Vec<Kind> = skipped
        .iter()
        .filter_map(Skipped::error)
        .map(Error::reason)
        .collect();
    assert_eq!(errors, [Kind::Unread; 3]);
    let (_, skipped) = Contract::read_any(&document("3.1.0", &paths, "{}")).unwrap();
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes/query", "unheld"),
            ("/paths/~1notes/additionalOperations", "unheld"),
            ("/paths/~1notes/x-item", "unheld"),
        ]
    );
}

#[test]
fn a_reference_may_name_the_document_by_its_own_uri() {
    let answering = |own: &str| {
        latest(
            r#""$self": "https://notes.example/api","#,
            &format!(
                r#"{{"/notes": {{"get": {{"responses": {{"200": {{"description": "It.", "content": {{
                    "application/json": {{"schema": {{"type": "object", "properties": {{"note": {{"$ref": "{own}#/components/schemas/Note"}}}}}}}}
                }}}}}}}},
                "put": {{"responses": {{"200": {{"description": "It.", "content": {{
                    "application/json": {{"$ref": "{own}#/components/mediaTypes/Note"}}
                }}}}}}}},
                "post": {{"responses": {{"200": {{"description": "It.", "content": {{
                    "application/json": {{"schema": {{"$ref": "{own}#/components/schemas/Note"}}}}
                }}}}}}}}}}}}"#
            ),
        )
    };
    for own in ["https://notes.example/api", ""] {
        let (contract, skipped) = answering(own);
        assert_eq!(contract.operations().len(), 3, "{own}");
        assert_eq!(places(&skipped), Vec::<(&str, &str)>::new(), "{own}");
    }
    for other in [
        "https://notes.example/other",
        "https://notes.example/api/more",
        "api",
    ] {
        let (contract, _) = answering(other);
        assert_eq!(contract.operations().len(), 0, "{other}");
    }
}

#[test]
fn a_schema_of_a_dialect_of_openapi_s_own_is_read_without_its_name() {
    let read = |version: &str, dialect: &str| {
        let components = format!(
            r#"{{"schemas": {{"Note": {{"$schema": "{dialect}", "type": "object", "xml": {{}}}}}}}}"#
        );
        Contract::read_any(&document(version, "{}", &components)).unwrap()
    };
    let own = "https://spec.openapis.org/oas/3.2/dialect/base";
    let (contract, skipped) = read("3.2.1", own);
    assert_eq!(types(&contract), ["Note"]);
    assert_eq!(
        places(&skipped),
        [
            ("/components/schemas/Note/$schema", "keyword"),
            ("/components/schemas/Note/xml", "keyword"),
        ]
    );
    let (contract, skipped) = read("3.2.1", lunarlight_schema::DIALECT);
    assert_eq!(types(&contract), ["Note"]);
    assert_eq!(skipped.len(), 1);
    // Another dialect is no part of a type, in either version.
    for (version, dialect) in [("3.2.1", "https://notes.example/dialect"), ("3.1.0", own)] {
        let (contract, _) = read(version, dialect);
        assert_eq!(types(&contract), Vec::<&str>::new(), "{version}");
    }
}

#[test]
fn a_document_of_3_1_has_none_of_what_3_2_adds() {
    let paths = r##"{"/notes": {"get": {"responses": {"200": {"description": "It.", "content": {
        "application/json": {"$ref": "#/components/mediaTypes/Note"}
    }}}}}}"##;
    let document = document("3.1.0", paths, COMPONENTS);
    let document = document.replacen('{', r#"{"$self": "/api","#, 1);
    let (contract, skipped) = Contract::read_any(&document).unwrap();
    assert_eq!(contract.operations().len(), 0);
    assert_eq!(
        places(&skipped),
        [
            ("/$self", "unheld"),
            ("/paths/~1notes/get", "operation"),
            (
                format!("{CONTENT}/application~1json/$ref").as_str(),
                "unheld"
            ),
            ("/components/mediaTypes", "unheld"),
        ]
    );
}

#[test]
fn a_client_is_the_same_whichever_version_its_document_is_of() {
    let contract = notes()
        .with(Operation::get("follow notes", "/notes/events").streams::<crate::testing::Note>(200))
        .unwrap();
    let read = |version| {
        let written = contract.openapi_in(version, "Notes", "1.0.0");
        Contract::read_any(&written).unwrap().0
    };
    let (older, newer) = (read(Version::V3_1), read(Version::V3_2));
    for language in [
        Language::Rust,
        Language::TypeScript,
        Language::Php,
        Language::Python,
    ] {
        let files = |contract: &Contract| {
            let files = Client::new(language).files(contract).unwrap();
            let files = files.into_iter().map(|file| (file.path, file.text));
            files.collect::<Vec<(String, String)>>()
        };
        assert_eq!(files(&older), files(&newer), "{language:?}");
    }
}
