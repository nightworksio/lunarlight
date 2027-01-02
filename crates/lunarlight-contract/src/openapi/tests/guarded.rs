//! A contract guarded by a credential, as its document says it.

use super::*;

/// A contract of a public operation and another, guarded by `credential`.
fn guarded(carrier: Carrier) -> Contract {
    Contract::new()
        .with(Operation::post("signIn", "/sessions").public())
        .and_then(|contract| contract.with(Operation::delete("forgetNote", "/notes/{id}")))
        .and_then(|contract| contract.guarded_by(carrier))
        .unwrap()
}

/// The document of the contract [`guarded`] by a header, as JSON for a test
/// to change.
fn guarded_json() -> serde_json::Value {
    let document = guarded(Carrier::header("X-Token")).openapi("Notes", "1.0.0");
    serde_json::from_str(&document).unwrap()
}

#[test]
fn a_credential_is_written_as_the_scheme_every_operation_but_a_public_one_requires() {
    let document = guarded_json();
    assert_eq!(
        document["security"],
        serde_json::json!([{ "credential": [] }])
    );
    assert_eq!(
        document["components"]["securitySchemes"],
        serde_json::json!({ "credential": { "type": "apiKey", "in": "header", "name": "x-token" } })
    );
    assert_eq!(
        document["paths"]["/sessions"]["post"]["security"],
        serde_json::json!([])
    );
    assert!(
        document["paths"]["/notes/{id}"]["delete"]
            .get("security")
            .is_none()
    );
    let bearer = guarded(Carrier::bearer()).openapi("Notes", "1.0.0");
    let bearer: serde_json::Value = serde_json::from_str(&bearer).unwrap();
    assert_eq!(
        bearer["components"]["securitySchemes"]["credential"],
        serde_json::json!({ "type": "http", "scheme": "bearer" })
    );
    let open: serde_json::Value = serde_json::from_str(&notes().openapi("Notes", "1.0.0")).unwrap();
    assert!(open.get("security").is_none());
    assert!(open["components"].get("securitySchemes").is_none());
}

#[test]
fn a_guarded_contract_and_its_public_operations_read_back_as_they_were() {
    for carrier in [Carrier::header("X-Token"), Carrier::bearer()] {
        let contract = guarded(carrier);
        let read = Contract::read(&contract.openapi("Notes", "1.0.0")).unwrap();
        assert_eq!(read, contract);
    }
    let public = Contract::new()
        .with(Operation::post("signIn", "/sessions").public())
        .unwrap();
    assert_eq!(
        Contract::read(&public.openapi("Notes", "1.0.0")).unwrap(),
        public
    );
}

#[test]
fn a_requirement_of_the_scheme_itself_or_of_none_is_read_as_a_document_writes_it() {
    let read = |document: &serde_json::Value| Contract::read(&document.to_string()).unwrap();
    let mut named = guarded_json();
    named["paths"]["/notes/{id}"]["delete"]["security"] = serde_json::json!([{ "credential": [] }]);
    named["components"]["securitySchemes"]["credential"] =
        serde_json::json!({ "type": "http", "scheme": "Bearer", "bearerFormat": "JWT" });
    let contract = read(&named);
    assert_eq!(contract.carrier(), Some(&Carrier::bearer()));
    let public: Vec<(&str, bool)> = contract
        .operations()
        .iter()
        .map(|operation| (operation.name(), operation.is_public()))
        .collect();
    assert_eq!(public, [("forgetNote", false), ("signIn", true)]);
    let mut none = guarded_json();
    none["security"] = serde_json::json!([]);
    assert_eq!(read(&none).carrier(), None);
    let mut unrequired = guarded_json();
    unrequired.as_object_mut().unwrap().remove("security");
    assert_eq!(read(&unrequired).carrier(), None);
}

#[test]
fn a_requirement_or_a_scheme_a_document_does_not_write_is_unread() {
    let refused = |change: &dyn Fn(&mut serde_json::Value), at: &str| {
        let mut document = guarded_json();
        change(&mut document);
        assert_eq!(
            unread(&document.to_string()),
            (Kind::Unread, at.to_owned()),
            "{at}"
        );
    };
    refused(
        &|document| document["security"] = serde_json::json!({}),
        "/security",
    );
    refused(
        &|document| {
            document["security"] = serde_json::json!([{ "credential": [] }, { "other": [] }]);
        },
        "/security",
    );
    refused(
        &|document| document["security"] = serde_json::json!([{}]),
        "/security/0",
    );
    refused(
        &|document| document["security"] = serde_json::json!([[]]),
        "/security/0",
    );
    refused(
        &|document| document["security"] = serde_json::json!([{ "credential": ["notes"] }]),
        "/security/0",
    );
    refused(
        &|document| document["security"] = serde_json::json!([{ "credential": {} }]),
        "/security/0",
    );
    refused(
        &|document| document["security"] = serde_json::json!([{ "other": [] }]),
        "/security",
    );
    refused(
        &|document| {
            document["components"]
                .as_object_mut()
                .unwrap()
                .remove("securitySchemes");
        },
        "/security",
    );
    let scheme = "/components/securitySchemes/credential";
    for written in [
        serde_json::json!({ "type": "apiKey", "in": "query", "name": "token" }),
        serde_json::json!({ "type": "apiKey", "in": "header" }),
        serde_json::json!({ "type": "http", "scheme": "basic" }),
        serde_json::json!({ "type": "http" }),
        serde_json::json!({ "type": "oauth2", "flows": {} }),
        serde_json::json!({ "in": "header", "name": "token" }),
    ] {
        refused(
            &|document| document["components"]["securitySchemes"]["credential"] = written.clone(),
            scheme,
        );
    }
    refused(
        &|document| {
            document["paths"]["/notes/{id}"]["delete"]["security"] =
                serde_json::json!([{ "other": [] }]);
        },
        "/paths/~1notes~1{id}/delete/security",
    );
    refused(
        &|document| {
            document["paths"]["/notes/{id}"]["delete"]["security"] = serde_json::json!("none");
        },
        "/paths/~1notes~1{id}/delete/security",
    );
}

#[test]
fn a_credential_of_a_header_no_client_sends_it_in_is_refused_as_it_is_read() {
    let mut document = guarded_json();
    document["components"]["securitySchemes"]["credential"]["name"] =
        serde_json::json!("Content-Type");
    let error = Contract::read(&document.to_string()).unwrap_err();
    assert_eq!(error.reason(), Kind::Header);
}
