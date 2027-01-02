use super::*;
use crate::Delivery;

/// The components of a note, of a list of them, and of a body that names
/// the note.
const COMPONENTS: &str = r##"{
    "schemas": {
        "Note": {"type": "object", "properties": {"text": {"type": "string"}}},
        "Notes": {"type": "array", "items": {"$ref": "#/components/schemas/Note"}}
    },
    "requestBodies": {
        "Note": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Note"}}}}
    }
}"##;

/// A document of `version` whose webhooks are `webhooks` and whose
/// components are `components`.
fn sending(version: &str, webhooks: &str, components: &str) -> String {
    let document = document(version, "{}", components);
    document.replacen('{', &format!(r#"{{"webhooks": {webhooks},"#), 1)
}

/// The contract of the document of `version` whose webhooks are `webhooks`,
/// and what it skips.
fn sent(version: &str, webhooks: &str) -> (Contract, Vec<Skipped>) {
    Contract::read_any(&sending(version, webhooks, COMPONENTS)).unwrap()
}

/// The body of JSON whose schema is `schema`.
fn body(schema: &str) -> String {
    format!(r#"{{"required": true, "content": {{"application/json": {{"schema": {schema}}}}}}}"#)
}

/// Each webhook of `contract`, by its name and its type.
fn held(contract: &Contract) -> Vec<(&str, &str)> {
    let deliveries = contract.deliveries().iter();
    deliveries
        .map(|delivery| (delivery.name(), delivery.body_type()))
        .collect()
}

#[test]
fn a_webhook_of_a_component_is_kept_and_what_stands_beside_it_listed() {
    let note = body(r##"{"$ref": "#/components/schemas/Note"}"##);
    let (contract, skipped) = sent(
        "3.1.0",
        &format!(
            r##"{{
                "kept": {{"summary": "Kept.", "post": {{
                    "operationId": "kept", "description": "A note was kept.",
                    "security": [{{"key": []}}], "requestBody": {note},
                    "responses": {{"200": {{"description": "Read."}}}}
                }}}},
                "lost": {{"post": {{"security": [], "requestBody": {{"$ref": "#/components/requestBodies/Note"}}}}}}
            }}"##
        ),
    );
    assert_eq!(held(&contract), [("kept", "Note"), ("lost", "Note")]);
    assert_eq!(contract.deliveries()[0].what(), Some("A note was kept."));
    assert_eq!(contract.deliveries()[1].what(), None);
    assert_eq!(
        places(&skipped),
        [
            ("/webhooks/kept/summary", "unheld"),
            ("/webhooks/kept/post/operationId", "unheld"),
            ("/webhooks/kept/post/security/0", "security"),
        ]
    );
}

#[test]
fn what_stands_in_a_webhook_s_body_is_listed() {
    let media = r##"{"schema": {"$ref": "#/components/schemas/Note"}, "example": {}}"##;
    let (contract, skipped) = sent(
        "3.1.0",
        &format!(
            r#"{{"kept": {{"post": {{"requestBody": {{"description": "It.", "content": {{"application/json": {media}, "text/csv": {{}}}}}}}}}}}}"#
        ),
    );
    assert_eq!(held(&contract), [("kept", "Note")]);
    let at = "/webhooks/kept/post/requestBody";
    assert_eq!(
        places(&skipped),
        [
            (format!("{at}/description").as_str(), "unheld"),
            (
                format!("{at}/content/application~1json/example").as_str(),
                "unheld"
            ),
            (format!("{at}/content/text~1csv").as_str(), "media_type"),
        ]
    );
}

#[test]
fn a_webhook_a_contract_cannot_hold_is_listed_and_adds_no_type() {
    let note = body(r##"{"$ref": "#/components/schemas/Note"}"##);
    let list = body(r##"{"$ref": "#/components/schemas/Notes"}"##);
    let gone = body(r##"{"$ref": "#/components/schemas/Gone"}"##);
    let placed = body(r#"{"type": "object"}"#);
    let (contract, skipped) = sent(
        "3.1.0",
        &format!(
            r#"{{
                "put": {{"put": {{"requestBody": {note}}}}},
                "bare": {{"post": {{}}}},
                "list": {{"post": {{"requestBody": {list}}}}},
                "gone": {{"post": {{"requestBody": {gone}}}}},
                "placed": {{"post": {{"requestBody": {placed}}}}}
            }}"#
        ),
    );
    assert_eq!(contract.deliveries(), Vec::<Delivery>::new());
    assert_eq!(types(&contract), ["Note", "Notes"]);
    assert_eq!(
        places(&skipped),
        [
            ("/webhooks/put/put", "unheld"),
            ("/webhooks/bare/post", "unheld"),
            ("/webhooks/list/post", "unheld"),
            ("/webhooks/gone/post", "unheld"),
            ("/webhooks/placed/post", "unheld"),
        ]
    );
    let errors: Vec<(Kind, &str)> = skipped
        .iter()
        .filter_map(Skipped::error)
        .map(|error| (error.reason(), error.at()))
        .collect();
    assert_eq!(errors, [(Kind::Shape, "Notes"), (Kind::Reference, "Gone")]);
}

#[test]
fn a_document_of_3_0_has_no_webhooks() {
    let note = body(r##"{"$ref": "#/components/schemas/Note"}"##);
    let (contract, skipped) = sent(
        "3.0.3",
        &format!(r#"{{"kept": {{"post": {{"requestBody": {note}}}}}}}"#),
    );
    assert_eq!(contract.deliveries(), Vec::<Delivery>::new());
    assert_eq!(places(&skipped), [("/webhooks", "unheld")]);
}

/// As many webhooks as `count`, each of the request body `Note` but the one
/// past the most that are read, which names none there is.
fn many(count: usize) -> String {
    let each: Vec<String> = (0..count)
        .map(|at| {
            let named = if at == Limits::WEBHOOKS { "Gone" } else { "Note" };
            format!(
                r##""w{at}": {{"post": {{"requestBody": {{"$ref": "#/components/requestBodies/{named}"}}}}}}"##
            )
        })
        .collect();
    format!("{{{}}}", each.join(","))
}

#[test]
fn a_document_of_as_many_webhooks_as_are_read_is_read_and_nothing_of_one_more() {
    let (contract, skipped) = sent("3.1.0", &many(Limits::WEBHOOKS));
    assert_eq!(contract.deliveries().len(), Limits::WEBHOOKS);
    assert_eq!(skipped, Vec::<Skipped>::new());
    let more = sending(
        "3.1.0",
        &many(Limits::WEBHOOKS.saturating_add(1)),
        COMPONENTS,
    );
    let error = Contract::read_any(&more).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::TooLarge, "/webhooks"));
    // Were the one past the most read, its reference would be listed.
    let read = opened_within(&more, Limits::new()).unwrap();
    let mut reader = Reader::new(read.root(), false, None, Limits::new());
    assert!(reader.deliveries(read.root()).is_err(), "one is too many");
    assert_eq!(reader.skips.found, Vec::<(usize, Skipped)>::new());
}

#[test]
fn what_the_webhooks_name_is_read_as_far_as_its_bound_and_no_further() {
    // A body of 64 KiB, named as often as the bound has room for.
    let body = |pad: &str| {
        format!(
            r##"{{"content": {{"application/json": {{"schema": {{"$ref": "#/components/schemas/Note"}}}}}}, "x-pad": "{pad}"}}"##
        )
    };
    let long = 64 * 1024;
    let pad = "a".repeat(long - body("").len());
    let components = format!(
        r#"{{"schemas": {{"Note": {{"type": "object", "properties": {{"text": {{"type": "string"}}}}}}}}, "requestBodies": {{"Note": {}}}}}"#,
        body(&pad)
    );
    let room = Limits::REACHED / long;
    // 32 megabytes in all, as `Contract::read_any` says.
    assert_eq!(room, 512);
    let (contract, skipped) =
        Contract::read_any(&sending("3.1.0", &many(room), &components)).unwrap();
    assert_eq!(contract.deliveries().len(), room);
    assert_eq!(
        places(&skipped),
        [("/components/requestBodies/Note/x-pad", "unheld")]
    );
    let more = sending("3.1.0", &many(room + 1), &components);
    let error = Contract::read_any(&more).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::TooLarge, ""));
}
