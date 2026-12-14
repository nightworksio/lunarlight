use super::*;
use crate::testing::{NewNote, Note};

#[test]
fn each_method_is_written_as_a_request_and_keyed_as_openapi_keys_it() {
    let written: Vec<(&str, &str)> = Method::ALL
        .iter()
        .map(|method| (method.as_str(), method.key()))
        .collect();
    assert_eq!(
        written,
        [
            ("GET", "get"),
            ("PUT", "put"),
            ("POST", "post"),
            ("DELETE", "delete"),
            ("OPTIONS", "options"),
            ("HEAD", "head"),
            ("PATCH", "patch"),
            ("TRACE", "trace"),
        ]
    );
}

#[test]
fn each_builder_names_its_method() {
    let methods = [
        Operation::get("a", "/").method(),
        Operation::post("a", "/").method(),
        Operation::put("a", "/").method(),
        Operation::patch("a", "/").method(),
        Operation::delete("a", "/").method(),
        Operation::new(Method::Trace, "a", "/").method(),
    ];
    assert_eq!(
        methods,
        [
            Method::Get,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
            Method::Trace
        ]
    );
}

#[test]
fn an_operation_answers_nothing_with_204_until_it_says_otherwise() {
    let operation = Operation::delete("forget note", "/notes/{id}");
    assert_eq!(operation.name(), "forget note");
    assert_eq!(operation.template(), "/notes/{id}");
    assert_eq!(operation.status(), 204);
    assert_eq!(operation.answer(), None);
    assert_eq!(operation.body_type(), None);
    assert_eq!(operation.what(), None);
    assert_eq!(operation.queries(), Vec::<Query>::new());
}

#[test]
fn an_operation_holds_its_query_body_answer_and_the_types_they_name() {
    let operation = Operation::post("write note", "/notes")
        .doc("Writes a note.")
        .query("draft", true)
        .query("tag", false)
        .body::<NewNote>()
        .answers::<Note>(201);
    assert_eq!(operation.what(), Some("Writes a note."));
    let queries: Vec<(&str, bool)> = operation
        .queries()
        .iter()
        .map(|query| (query.name(), query.required()))
        .collect();
    assert_eq!(queries, [("draft", true), ("tag", false)]);
    assert_eq!(operation.body_type(), Some("NewNote"));
    assert_eq!(operation.answer(), Some("Note"));
    assert_eq!(operation.status(), 201);
    let names: Vec<&str> = operation
        .types
        .held
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["NewNote", "Note", "Owner"]);
}

#[test]
fn answering_nothing_takes_the_answer_back() {
    let operation = Operation::get("a", "/")
        .answers::<Note>(200)
        .answers_nothing(202);
    assert_eq!(operation.answer(), None);
    assert_eq!(operation.status(), 202);
}

#[test]
fn a_template_s_shape_leaves_its_parameters_names_out() {
    assert_eq!(shape("/notes/{id}/pages/{page}"), "/notes/{}/pages/{}");
    assert_eq!(shape("/v1/{name}:cancel"), "/v1/{}:cancel");
    assert_eq!(shape("/notes"), "/notes");
}

#[test]
fn a_template_s_parameters_are_named_in_their_order() {
    assert_eq!(parameters("/notes/{id}/pages/{page}"), ["id", "page"]);
    assert_eq!(parameters("/v1/{name}:cancel"), ["name"]);
    assert_eq!(parameters("/notes"), Vec::<&str>::new());
}
