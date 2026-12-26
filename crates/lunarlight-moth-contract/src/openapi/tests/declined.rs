use super::*;
use crate::testing::{Note, Owner};

/// A contract of an operation that declines on `409`, a status a problem it
/// names shares, and on `412`, which none does.
fn declining() -> Contract {
    let save = Operation::put("save note", "/notes/{id}")
        .body::<NewNote>()
        .answers::<Note>(200)
        .declines::<Note>(409)
        .declines::<Owner>(412)
        .refuses("NOTE_LOCKED", 409)
        .refuses("NOTE_GONE", 410);
    Contract::new().with(save).unwrap()
}

/// The responses of [`declining`]'s document, and the document.
fn responses(contract: &Contract) -> serde_json::Value {
    let document = contract.openapi("Notes", "1.0.0");
    let document: serde_json::Value = serde_json::from_str(&document).unwrap();
    document["paths"]["/notes/{id}"]["put"]["responses"].clone()
}

#[test]
fn an_answer_a_request_is_declined_with_is_json_beside_the_problem_of_its_status() {
    let responses = responses(&declining());
    let statuses: Vec<&String> = responses.as_object().unwrap().keys().collect();
    for status in ["200", "409", "410", "412", "default"] {
        assert!(statuses.iter().any(|it| *it == status), "{statuses:?}");
    }
    let media = |status: &str| {
        let content = responses[status]["content"].as_object().unwrap();
        content.keys().cloned().collect::<Vec<String>>()
    };
    assert_eq!(
        media("409"),
        ["application/json", "application/problem+json"]
    );
    assert_eq!(media("410"), ["application/problem+json"]);
    assert_eq!(media("412"), ["application/json"]);
    let of = |status: &str| responses[status]["content"]["application/json"]["schema"].clone();
    let named = |name: &str| serde_json::json!({ "$ref": format!("#/components/schemas/{name}") });
    assert_eq!((of("409"), of("412")), (named("Note"), named("Owner")));
    let problem = &responses["409"]["content"]["application/problem+json"]["schema"];
    assert_eq!(
        problem["properties"]["code"],
        serde_json::json!({ "enum": ["NOTE_LOCKED"] })
    );
    let said = |status: &str| responses[status]["description"].clone();
    assert_eq!(said("412"), "The answer.");
    assert_eq!(
        said("409"),
        "The answer, or a problem, as RFC 9457 writes one."
    );
}

#[test]
fn a_contract_that_declines_is_read_back_as_it_is() {
    let checked = Operation::put("check note", "/notes")
        .body::<NewNote>()
        .checked()
        .keyed(Keyed::Required)
        .declines::<Note>(409)
        .declines::<Note>(422);
    let contract = declining().with(checked).unwrap();
    let declined = |contract: &Contract| {
        let operations = contract.operations().iter();
        operations
            .map(|it| it.declined().to_vec())
            .collect::<Vec<_>>()
    };
    for version in [Version::V3_1, Version::V3_2] {
        let written = contract.openapi_in(version, "Notes", "1.0.0");
        let read = Contract::read(&written).unwrap();
        assert_eq!(declined(&read), declined(&contract));
        assert_eq!(read.openapi_in(version, "Notes", "1.0.0"), written);
    }
}

#[test]
fn a_declined_answer_written_in_place_is_named_and_a_list_is_unread() {
    let document = declining().openapi("Notes", "1.0.0");
    let mut document: serde_json::Value = serde_json::from_str(&document).unwrap();
    let schema = |document: &mut serde_json::Value, schema: serde_json::Value| {
        document["paths"]["/notes/{id}"]["put"]["responses"]["412"]["content"]["application/json"]
            ["schema"] = schema;
    };
    schema(
        &mut document,
        serde_json::json!({ "type": "object", "properties": { "by": { "type": "string" } } }),
    );
    let read = Contract::read(&document.to_string()).unwrap();
    assert_eq!(
        read.operations()[0].declined()[1].answer(),
        "SaveNoteAnswer412"
    );
    schema(
        &mut document,
        serde_json::json!({ "type": "array", "items": { "$ref": "#/components/schemas/Note" } }),
    );
    let at = "/paths/~1notes~1{id}/put/responses/412/content/application~1json";
    assert_eq!(unread(&document.to_string()), (Kind::Unread, at.to_owned()));
}
