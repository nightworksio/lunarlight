use lunarlight_http::PathTemplate;

use super::*;
use crate::testing::{NewNote, Note, Owner};

/// What `operation` answers with on each status of success.
fn answered(operation: &Operation) -> Vec<(u16, Option<&str>)> {
    operation
        .successes()
        .iter()
        .map(|success| (success.status(), success.answer()))
        .collect()
}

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
    assert_eq!(answered(&operation), [(204, None)]);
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
    assert!(operation.queries().iter().all(|query| !query.repeated()));
    assert_eq!(operation.body_type(), Some("NewNote"));
    assert_eq!(answered(&operation), [(201, Some("Note"))]);
    let names: Vec<&str> = operation
        .types
        .held
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["NewNote", "Note", "Owner"]);
}

#[test]
fn each_status_told_is_answered_beside_the_others_in_their_order() {
    let operation = Operation::get("a", "/")
        .answers::<Note>(202)
        .answers_nothing(204)
        .answers::<Owner>(200)
        .answers::<Note>(201);
    let expected = [
        (200, Some("Owner")),
        (201, Some("Note")),
        (202, Some("Note")),
        (204, None),
    ];
    assert_eq!(answered(&operation), expected);
    let named: Vec<&String> = operation.answers_named().collect();
    assert_eq!(named, ["Owner", "Note", "Note"]);
}

#[test]
fn a_status_told_again_is_answered_as_it_was_told_last() {
    let operation = Operation::get("a", "/")
        .answers::<Note>(200)
        .answers_nothing(200);
    assert_eq!(answered(&operation), [(200, None)]);
    let operation = Operation::get("a", "/")
        .answers_nothing(204)
        .answers::<Note>(204);
    assert_eq!(answered(&operation), [(204, Some("Note"))]);
}

/// The shape of the template `text`, as `lunarlight-http` reads it.
fn shaped(text: &str) -> String {
    shape(&PathTemplate::new(text).unwrap())
}

#[test]
fn a_template_s_shape_leaves_its_parameters_names_out() {
    assert_eq!(shaped("/notes/{id}/pages/{page}"), "/notes/{}/pages/{}");
    assert_eq!(shaped("/v1/{name}:cancel"), "/v1/{}:cancel");
    assert_eq!(shaped("/notes"), "/notes");
    // The text of a template is never read as a parameter.
    assert_ne!(shaped("/notes/{id}"), shaped("/notes/x"));
}

#[test]
fn an_operation_s_route_is_its_template_s_shape_once_a_contract_reads_it() {
    let operation = Operation::get("show", "/notes/{id}");
    assert_eq!(operation.route(), "/notes/{id}");
    let contract = crate::Contract::new().with(operation).unwrap();
    assert_eq!(contract.operations()[0].route(), "/notes/{}");
}

#[test]
fn a_template_is_cut_into_its_text_and_its_parameters() {
    let cut = |text: &str, expected: &[Piece<'_>]| {
        let template = PathTemplate::new(text).unwrap();
        assert_eq!(pieces(&template), expected, "{text}");
    };
    cut(
        "/v1/{name}:cancel/{id}",
        &[
            Piece::Text("/v1/"),
            Piece::Parameter("name"),
            Piece::Text(":cancel/"),
            Piece::Parameter("id"),
        ],
    );
    cut("/", &[Piece::Text("/")]);
    cut("/{a}", &[Piece::Text("/"), Piece::Parameter("a")]);
    cut(
        "/{a}/{b}x",
        &[
            Piece::Text("/"),
            Piece::Parameter("a"),
            Piece::Text("/"),
            Piece::Parameter("b"),
            Piece::Text("x"),
        ],
    );
}

#[test]
fn a_repeated_query_is_held_as_one_and_said_to_be() {
    let operation = Operation::get("find", "/notes")
        .query_repeated("tag", true)
        .query_repeated("not", false);
    let queries: Vec<(&str, bool, bool)> = operation
        .queries()
        .iter()
        .map(|query| (query.name(), query.required(), query.repeated()))
        .collect();
    assert_eq!(queries, [("tag", true, true), ("not", false, true)]);
}

#[test]
fn an_operation_is_sent_with_the_credential_until_it_is_said_to_be_public() {
    let sent = Operation::post("sign in", "/sessions");
    assert!(!sent.is_public());
    assert!(sent.public().is_public());
}

/// What `operation` refuses with, by code and status.
fn refused(operation: &Operation) -> Vec<(&str, u16)> {
    operation
        .refusals()
        .iter()
        .map(|refusal| (refusal.code(), refusal.status()))
        .collect()
}

#[test]
fn each_refusal_is_held_in_the_order_of_its_status_and_a_code_told_again_as_it_was_told_last() {
    let operation = Operation::delete("forget note", "/notes/{id}")
        .refuses("GONE", 410)
        .refuses("SHIPPED", 409)
        .refuses("LOCKED", 409)
        .refuses("ARCHIVED", 410);
    assert_eq!(
        refused(&operation),
        [
            ("SHIPPED", 409),
            ("LOCKED", 409),
            ("GONE", 410),
            ("ARCHIVED", 410)
        ]
    );
    let operation = operation.refuses("SHIPPED", 422);
    assert_eq!(
        refused(&operation),
        [
            ("LOCKED", 409),
            ("GONE", 410),
            ("ARCHIVED", 410),
            ("SHIPPED", 422)
        ]
    );
    assert_eq!(refused(&Operation::get("a", "/")), []);
}

/// What `operation` succeeds with, by status, type and form.
fn succeeded(operation: &Operation) -> Vec<(u16, Option<&str>, Form)> {
    operation
        .successes()
        .iter()
        .map(|success| (success.status(), success.answer(), success.form()))
        .collect()
}

#[test]
fn a_stream_of_events_is_its_operation_s_one_success() {
    let events = Operation::get("follow notes", "/notes/events");
    assert_eq!(
        succeeded(&events.clone().streams::<Note>(200)),
        [(200, Some("Note"), Form::Events)]
    );
    let told = events
        .clone()
        .answers::<Note>(200)
        .answers_nothing(202)
        .streams::<Note>(200);
    assert_eq!(succeeded(&told), [(200, Some("Note"), Form::Events)]);
    let after = told.clone().answers_nothing(202);
    assert_eq!(succeeded(&after), [(202, None, Form::Json)]);
    let read = events.answers::<Note>(200).answers_nothing(202);
    assert_eq!(
        succeeded(&read),
        [(200, Some("Note"), Form::Json), (202, None, Form::Json)]
    );
}

#[test]
fn a_file_is_its_operation_s_one_success_held_as_the_contract_chooses() {
    let export = Operation::get("export note", "/notes/{id}/export");
    let held = export
        .clone()
        .answers::<Note>(200)
        .answers_file(200, Held::Memory);
    assert_eq!(succeeded(&held), [(200, None, Form::File(Held::Memory))]);
    let streamed = held.answers_file(206, Held::Stream);
    assert_eq!(
        succeeded(&streamed),
        [(206, None, Form::File(Held::Stream))]
    );
    let after = streamed.answers::<Note>(200);
    assert_eq!(succeeded(&after), [(200, Some("Note"), Form::Json)]);
}

/// What `operation` succeeds with, by status, type and whether it is a
/// list of it.
fn listed(operation: &Operation) -> Vec<(u16, Option<&str>, bool)> {
    operation
        .successes()
        .iter()
        .map(|success| (success.status(), success.answer(), success.is_list()))
        .collect()
}

#[test]
fn an_answer_is_one_value_of_its_type_or_a_list_of_it() {
    let list = Operation::get("list notes", "/notes");
    let one = list.answers::<Note>(200);
    assert_eq!(listed(&one), [(200, Some("Note"), false)]);
    let many = one.answers_list::<Note>(200);
    assert_eq!(listed(&many), [(200, Some("Note"), true)]);
    assert_eq!(many.successes()[0].form(), Form::Json);
    // One value told again takes the list's place.
    let again = many.clone().answers::<Owner>(200);
    assert_eq!(listed(&again), [(200, Some("Owner"), false)]);
    let beside = many
        .answers_nothing(202)
        .answers_list_with(203, &Described::of::<NewNote>());
    assert_eq!(
        listed(&beside),
        [
            (200, Some("Note"), true),
            (202, None, false),
            (203, Some("NewNote"), true)
        ]
    );
    let held: Vec<&str> = beside
        .types
        .held
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(held, ["Note", "Owner", "NewNote"]);
    // A stream and a file are each of one value.
    let streamed = beside.streams::<Note>(200);
    assert_eq!(listed(&streamed), [(200, Some("Note"), false)]);
}

#[test]
fn a_body_is_one_value_of_its_type_or_a_list_of_it() {
    let write = Operation::post("write notes", "/notes");
    assert_eq!((write.body_type(), write.body_is_list()), (None, false));
    let one = write.body::<NewNote>();
    assert_eq!(
        (one.body_type(), one.body_is_list()),
        (Some("NewNote"), false)
    );
    let many = one.body_list::<Note>();
    assert_eq!(
        (many.body_type(), many.body_is_list()),
        (Some("Note"), true)
    );
    let held: Vec<&str> = many
        .types
        .held
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(held, ["NewNote", "Note", "Owner"]);
    // One value told again takes the list's place.
    let again = many.body::<Owner>();
    assert_eq!(
        (again.body_type(), again.body_is_list()),
        (Some("Owner"), false)
    );
    let with = again.body_list_with(&Described::of::<NewNote>());
    assert_eq!(
        (with.body_type(), with.body_is_list()),
        (Some("NewNote"), true)
    );
}

#[test]
fn a_file_is_of_one_content_type_in_lower_case_or_of_any() {
    fn filed(operation: &Operation) -> (u16, Form, Option<&str>) {
        let [success] = operation.successes() else {
            panic!("one success");
        };
        (success.status(), success.form(), success.content_type())
    }
    let picture = || Operation::get("show picture", "/notes/{id}/picture");
    assert_eq!(
        filed(&picture().answers_file_of(200, Held::Memory, "Image/PNG")),
        (200, Form::File(Held::Memory), Some("image/png"))
    );
    assert_eq!(
        filed(&picture().answers_file_of(201, Held::Stream, "application/pdf")),
        (201, Form::File(Held::Stream), Some("application/pdf"))
    );
    // The bytes of anything, and every type, are a file of any.
    for any in [
        "application/octet-stream",
        "Application/Octet-Stream",
        "*/*",
    ] {
        let of_any = picture().answers_file_of(200, Held::Memory, any);
        assert_eq!(
            filed(&of_any),
            (200, Form::File(Held::Memory), None),
            "{any}"
        );
        assert_eq!(of_any, picture().answers_file(200, Held::Memory), "{any}");
    }
    // It is its operation's one success, and what is told after it is of
    // no content type.
    let after = picture()
        .answers::<Note>(200)
        .answers_file_of(202, Held::Memory, "image/png");
    assert_eq!(
        filed(&after),
        (202, Form::File(Held::Memory), Some("image/png"))
    );
    let again = after.clone().answers_file(202, Held::Memory);
    assert_eq!(filed(&again), (202, Form::File(Held::Memory), None));
    let typed = after.answers::<Note>(202);
    assert_eq!(filed(&typed), (202, Form::Json, None));
}
