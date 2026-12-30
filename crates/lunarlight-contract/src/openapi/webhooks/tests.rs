use crate::testing::{NewNote, Note, notes};
use crate::{Carrier, Contract, Delivery, Kind};

/// A contract of notes that sends two webhooks, and whose operations are
/// sent with a credential.
fn sending() -> Contract {
    notes()
        .guarded_by(Carrier::bearer())
        .unwrap()
        .sending(Delivery::of::<Note>("note.kept").doc("A note was written."))
        .unwrap()
        .sending(Delivery::of::<NewNote>("note/new"))
        .unwrap()
}

/// The document of [`sending`], as JSON for a test to change.
fn document() -> serde_json::Value {
    serde_json::from_str(&sending().openapi("Notes", "1.0.0")).unwrap()
}

#[test]
fn each_webhook_is_a_post_of_its_type_under_its_name_and_read_back() {
    let kept = serde_json::json!({ "post": {
        "description": "A note was written.",
        "security": [],
        "requestBody": {
            "required": true,
            "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Note" } } },
        },
        "responses": { "2XX": { "description": "The subscriber took it." } },
    } });
    let webhooks = &document()["webhooks"];
    assert_eq!(webhooks["note.kept"], kept);
    assert!(webhooks["note/new"]["post"]["description"].is_null());
    let written = sending().openapi("Notes", "1.0.0");
    let read = Contract::read(&written).unwrap();
    assert_eq!(read.deliveries()[0].what(), Some("A note was written."));
    assert_eq!(read.openapi("Notes", "1.0.0"), written);
    let (any, skipped) = Contract::read_any(&written).unwrap();
    assert_eq!(any, read);
    assert_eq!(skipped.len(), 0);
}

#[test]
fn a_contract_that_sends_none_writes_no_webhooks() {
    assert!(!notes().openapi("Notes", "1.0.0").contains("webhooks"));
}

#[test]
fn a_webhook_written_otherwise_is_unread() {
    let refused = |at: &str, value: serde_json::Value| {
        let mut document = document();
        *document.pointer_mut(at).unwrap() = value;
        let error = Contract::read(&document.to_string()).unwrap_err();
        (error.reason(), error.at().to_owned())
    };
    let post = "/webhooks/note.kept/post";
    for (at, value, place) in [
        ("/webhooks", serde_json::json!([]), "/webhooks"),
        (
            "/webhooks/note.kept",
            serde_json::json!(1),
            "/webhooks/note.kept",
        ),
        (
            "/webhooks/note.kept",
            serde_json::json!({}),
            "/webhooks/note.kept",
        ),
        (
            "/webhooks/note.kept",
            serde_json::json!({ "put": {} }),
            "/webhooks/note.kept/put",
        ),
        (post, serde_json::json!({}), post),
        (
            "/webhooks/note.kept/post/requestBody/content/application~1json/schema",
            serde_json::json!({ "type": "object" }),
            post,
        ),
        (
            "/webhooks/note.kept/post/requestBody/content/application~1json/schema/$ref",
            serde_json::json!("#/components/parameters/Note"),
            post,
        ),
    ] {
        assert_eq!(refused(at, value), (Kind::Unread, place.to_owned()), "{at}");
    }
}
