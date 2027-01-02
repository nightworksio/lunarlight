use super::*;
use crate::testing::Kinds;

/// A contract of an operation that refuses with problems of three codes on
/// two statuses.
fn refusing() -> Contract {
    Contract::new()
        .with(
            Operation::delete("forgetNote", "/notes/{id}")
                .refuses("NOTE_SHIPPED", 409)
                .refuses("NOTE_GONE", 410)
                .refuses("NOTE_LOCKED", 409),
        )
        .unwrap()
}

/// The document of [`refusing`], as JSON for a test to change.
fn refusing_json() -> serde_json::Value {
    serde_json::from_str(&refusing().openapi("Notes", "1.0.0")).unwrap()
}

#[test]
fn each_status_of_a_refusal_is_written_as_a_problem_of_its_codes_and_read_back() {
    let document = refusing_json();
    let responses = &document["paths"]["/notes/{id}"]["delete"]["responses"];
    let code = |status: &str| {
        responses[status]["content"]["application/problem+json"]["schema"]["properties"]["code"]
            .clone()
    };
    assert_eq!(
        code("409"),
        serde_json::json!({ "enum": ["NOTE_SHIPPED", "NOTE_LOCKED"] })
    );
    assert_eq!(code("410"), serde_json::json!({ "enum": ["NOTE_GONE"] }));
    assert!(code("default").is_null());
    assert_eq!(
        responses["409"]["content"]["application/problem+json"]["schema"]["properties"]["title"],
        serde_json::json!({ "type": "string" })
    );
    let written = refusing().openapi("Notes", "1.0.0");
    assert_eq!(Contract::read(&written).unwrap(), refusing());
}

#[test]
fn a_refusal_on_the_first_and_the_last_status_of_an_error_is_read_back() {
    let contract = Contract::new()
        .with(
            Operation::delete("forgetNote", "/notes/{id}")
                .refuses("NOTE_BAD", 400)
                .refuses("NOTE_DOWN", 599),
        )
        .unwrap();
    let read = Contract::read(&contract.openapi("Notes", "1.0.0")).unwrap();
    assert_eq!(read, contract);
}

#[test]
fn a_response_of_an_error_s_status_that_names_no_code_is_unread() {
    let at = "/paths/~1notes~1{id}/delete/responses/409";
    let code = format!("{at}/content/application~1problem+json/schema/properties/code/enum");
    let refused = |change: &dyn Fn(&mut serde_json::Value), place: &str| {
        let mut document = refusing_json();
        change(&mut document["paths"]["/notes/{id}"]["delete"]["responses"]["409"]);
        assert_eq!(
            unread(&document.to_string()),
            (Kind::Unread, place.to_owned()),
            "{place}"
        );
    };
    refused(
        &|response| *response = serde_json::json!({ "description": "Gone." }),
        at,
    );
    let enumerated = "/content/application~1problem+json/schema/properties/code/enum";
    let set = |value: serde_json::Value| {
        move |response: &mut serde_json::Value| {
            *response.pointer_mut(enumerated).unwrap() = value.clone();
        }
    };
    refused(&set(serde_json::json!("NOTE_SHIPPED")), &code);
    refused(&set(serde_json::json!([])), &code);
    refused(&set(serde_json::json!(["NOTE_SHIPPED", 3])), &code);
    let mut document = refusing_json();
    let responses = &mut document["paths"]["/notes/{id}"]["delete"]["responses"];
    responses["399"] = responses["409"].clone();
    assert_eq!(
        unread(&document.to_string()),
        (
            Kind::Unread,
            "/paths/~1notes~1{id}/delete/responses/399".to_owned()
        )
    );
    let mut document = refusing_json();
    let responses = &mut document["paths"]["/notes/{id}"]["delete"]["responses"];
    responses["600"] = responses["409"].clone();
    assert_eq!(
        unread(&document.to_string()),
        (
            Kind::Unread,
            "/paths/~1notes~1{id}/delete/responses/600".to_owned()
        )
    );
}

/// An operation that writes a note, its body checked.
fn checking() -> Operation {
    Operation::post("writeNote", "/notes")
        .body::<NewNote>()
        .checked()
}

/// The statuses `document` answers `POST /notes` with, in its order.
fn answered(document: &str) -> Vec<String> {
    let tree = parse(document, &Options::new()).unwrap();
    let responses = ["paths", "/notes", "post", "responses"]
        .into_iter()
        .try_fold(tree.root(), |node, key| node.get(key.into()))
        .unwrap();
    let statuses = object(responses).unwrap();
    statuses.iter().map(|each| each.name().to_owned()).collect()
}

/// The schema of the problem `document` answers `POST /notes` with on
/// `status`.
fn refused_with(document: &str, status: &str) -> serde_json::Value {
    let document: serde_json::Value = serde_json::from_str(document).unwrap();
    document["paths"]["/notes"]["post"]["responses"][status]["content"]["application/problem+json"]
        ["schema"]
        .clone()
}

#[test]
fn a_checked_body_and_a_problem_named_on_its_status_are_one_answer() {
    let contract = Contract::new()
        .with(
            checking()
                .refuses("NOTE_LOST", 500)
                .refuses("NOTE_FULL", 422)
                .refuses("NOTE_SHIPPED", 409),
        )
        .unwrap();
    let written = contract.openapi("Notes", "1.0.0");
    assert_eq!(answered(&written), ["204", "409", "422", "500", "default"]);
    let both = refused_with(&written, "422");
    assert_eq!(
        both["properties"]["code"],
        serde_json::json!({ "enum": ["NOTE_FULL"] })
    );
    assert_eq!(both["properties"]["errors"]["type"], "array");
    assert_eq!(both["properties"]["errors_cut"]["type"], "boolean");
    // A problem of the code holds no place, so neither member is always
    // there.
    assert!(both["required"].is_null());
    let other = refused_with(&written, "409");
    assert!(other["properties"]["errors"].is_null());
    assert!(other["properties"]["errors_cut"].is_null());
    let read = Contract::read(&written).unwrap();
    assert!(read.operations()[0].is_checked());
    assert_eq!(
        read.operations()[0].refusals(),
        contract.operations()[0].refusals()
    );
    assert_eq!(read.openapi("Notes", "1.0.0"), written);
}

#[test]
fn a_checked_body_s_answer_is_written_among_the_statuses_of_problems_in_their_order() {
    let contract = Contract::new()
        .with(
            checking()
                .refuses("NOTE_SHIPPED", 409)
                .refuses("NOTE_LOST", 500),
        )
        .unwrap();
    let written = contract.openapi("Notes", "1.0.0");
    assert_eq!(answered(&written), ["204", "409", "422", "500", "default"]);
    let places = refused_with(&written, "422");
    assert!(places["properties"]["code"].is_null());
    assert_eq!(
        places["required"],
        serde_json::json!(["errors", "errors_cut"])
    );
    let read = Contract::read(&written).unwrap();
    assert!(read.operations()[0].is_checked());
    assert_eq!(
        read.operations()[0].refusals(),
        contract.operations()[0].refusals()
    );
}

#[test]
fn a_problem_named_on_422_of_a_body_that_is_not_checked_names_no_place() {
    let contract = Contract::new()
        .with(
            Operation::post("writeNote", "/notes")
                .body::<NewNote>()
                .refuses("NOTE_FULL", 422),
        )
        .unwrap();
    let written = contract.openapi("Notes", "1.0.0");
    assert_eq!(answered(&written), ["204", "422", "default"]);
    let named = refused_with(&written, "422");
    assert_eq!(
        named["properties"]["code"],
        serde_json::json!({ "enum": ["NOTE_FULL"] })
    );
    assert!(named["properties"]["errors"].is_null());
    let read = Contract::read(&written).unwrap();
    assert!(!read.operations()[0].is_checked());
    assert_eq!(
        read.operations()[0].refusals(),
        contract.operations()[0].refusals()
    );
}

/// An operation that writes a note held to two rules, one of them twice.
fn ruled() -> Operation {
    let rules = Kinds::<NewNote>::of(&["too_plain", "said_before", "too_plain"]);
    Operation::post("writeNote", "/notes").ruled(&rules)
}

#[test]
fn the_kinds_of_the_rules_of_a_body_are_reasons_of_its_places_and_read_back() {
    let contract = Contract::new().with(ruled()).unwrap();
    let written = contract.openapi("Notes", "1.0.0");
    assert_eq!(answered(&written), ["204", "422", "default"]);
    let described = |written: &str| {
        let document: serde_json::Value = serde_json::from_str(written).unwrap();
        document["paths"]["/notes"]["post"]["responses"]["422"]["description"].clone()
    };
    assert_eq!(
        described(&written),
        "The body is off its type or breaks a rule: a problem that names each place it does."
    );
    let checked = Contract::new().with(checking()).unwrap();
    assert_eq!(
        described(&checked.openapi("Notes", "1.0.0")),
        "The body is off its type: a problem that names each place it is."
    );
    let places = refused_with(&written, "422");
    assert_eq!(
        places["properties"]["errors"]["items"]["properties"],
        serde_json::json!({
            "pointer": { "type": "string" },
            "reason": { "anyOf": [{ "enum": ["too_plain", "said_before"] }, { "type": "string" }] },
        })
    );
    let read = Contract::read(&written).unwrap();
    assert_eq!(read.operations(), contract.operations());
    assert_eq!(read.operations()[0].rules(), ["too_plain", "said_before"]);
    let (any, skipped) = Contract::read_any(&written).unwrap();
    assert_eq!(any, read);
    assert_eq!(skipped.len(), 0);
}

#[test]
fn a_document_whose_rule_is_named_as_a_keyword_is_refused() {
    let written = Contract::new()
        .with(ruled())
        .unwrap()
        .openapi("Notes", "1.0.0")
        .replace("said_before", "minLength");
    assert_eq!(unread(&written), (Kind::Rule, "minLength".to_owned()));
}

#[test]
fn an_operation_that_reads_no_body_is_held_to_no_rule() {
    let operation = Operation {
        body: None,
        ..ruled()
    };
    let contract = Contract::new().with(operation).unwrap();
    assert!(!contract.operations()[0].is_checked());
    assert_eq!(contract.operations()[0].rules(), Vec::<String>::new());
}
