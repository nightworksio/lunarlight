use lunarlight_moth::App;

use super::*;
use crate::testing::{NewNote, Note};

async fn answered() -> &'static str {
    "{}"
}

#[test]
fn an_application_that_describes_no_route_has_no_contract() {
    let app = App::new(()).get("/notes/{id}", answered).unwrap();
    assert!(app.contract().is_none());
}

#[test]
fn each_route_described_is_an_operation_of_the_contract_in_its_order() {
    let app = App::new(())
        .get("/notes/{id}", answered)
        .unwrap()
        .post("/notes", answered)
        .unwrap()
        .post("/hooks/forge", answered)
        .unwrap()
        .describe(
            Operation::post("write note", "/notes")
                .body::<NewNote>()
                .answers::<Note>(201),
        )
        .unwrap()
        .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))
        .unwrap();
    let contract = app.contract().unwrap();
    let names: Vec<&str> = contract.operations().iter().map(Operation::name).collect();
    assert_eq!(names, ["write note", "show note"]);
    assert_eq!(contract.work(), None);
    assert_eq!(contract.types().count(), 3);
}

#[test]
fn an_operation_of_no_route_is_unrouted() {
    let app = App::new(()).get("/notes/{id}", answered).unwrap();
    for operation in [
        Operation::get("show note", "/notes/{note}"),
        Operation::put("show note", "/notes/{id}"),
        Operation::get("show note", "/notes"),
    ] {
        let at = format!("{} {}", operation.method().as_str(), operation.template());
        let error = App::new(())
            .get("/notes/{id}", answered)
            .unwrap()
            .describe(operation)
            .err()
            .unwrap();
        assert_eq!((error.reason(), error.at()), (Kind::Unrouted, at.as_str()));
    }
    assert!(
        app.describe(Operation::get("show note", "/notes/{id}"))
            .is_ok()
    );
}

#[test]
fn an_operation_the_contract_refuses_is_refused() {
    let error = App::new(())
        .get("/notes/{id}", answered)
        .unwrap()
        .describe(Operation::get("show note", "/notes/{id}").answers_nothing(404))
        .err()
        .unwrap();
    assert_eq!(error.reason(), Kind::Status);
}

#[test]
fn an_application_guarded_by_a_credential_has_a_contract_that_is() {
    let app = App::new(())
        .get("/notes/{id}", answered)
        .unwrap()
        .guarded_by(Carrier::header("X-Token"))
        .unwrap()
        .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))
        .unwrap();
    let contract = app.contract().unwrap();
    assert_eq!(contract.carrier(), Some(&Carrier::header("x-token")));
    assert_eq!(contract.operations().len(), 1);
    let refused = App::new(()).guarded_by(Carrier::header("accept"));
    assert_eq!(refused.err().map(|error| error.kind()), Some("header"));
}

#[test]
fn a_route_of_a_group_is_described_by_its_whole_template() {
    let grouped = || {
        App::new(())
            .group("/v1", |v1| {
                v1.group("/notes", |notes| notes.get("/{id}", answered))
            })
            .unwrap()
    };
    let app = grouped()
        .describe(Operation::get("show note", "/v1/notes/{id}").answers::<Note>(200))
        .unwrap();
    let openapi = app.contract().unwrap().openapi("Notes", "1.0.0");
    assert_eq!(openapi.matches(r#""/v1/notes/{id}": {"#).count(), 1);
    for inside in ["/notes/{id}", "/{id}"] {
        let error = grouped()
            .describe(Operation::get("show note", inside))
            .err()
            .unwrap();
        assert_eq!(error.reason(), Kind::Unrouted, "{inside}");
    }
}

#[test]
fn an_application_lists_each_webhook_it_sends_beside_its_routes() {
    let app = App::new(())
        .get("/notes/{id}", answered)
        .unwrap()
        .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))
        .unwrap()
        .sends(Delivery::of::<Note>("note.kept"))
        .unwrap();
    let contract = app.contract().unwrap();
    assert_eq!(contract.operations().len(), 1);
    assert_eq!(contract.deliveries()[0].name(), "note.kept");
    let refused = App::new(()).sends(Delivery::of::<Note>(""));
    assert_eq!(refused.err().map(|error| error.kind()), Some("name"));
}
