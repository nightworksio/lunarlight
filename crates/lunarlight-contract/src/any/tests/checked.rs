use super::*;
use crate::testing::NewNote;

/// The schema of one place a body is off, as this crate writes it.
const PLACE: &str =
    r#"{"properties": {"pointer": {"type": "string"}, "reason": {"type": "string"}}}"#;

/// Where the answer on `status` of the one operation is.
fn at(status: &str) -> String {
    format!("/paths/~1notes/post/responses/{status}")
}

/// A response of a problem of the members `members`.
fn problem(members: &str) -> String {
    format!(
        r#"{{"description": "A problem.", "content": {{"application/problem+json": {{"schema": {{"properties": {{{members}}}}}}}}}}}"#
    )
}

/// The members of a problem that names each place a body is off, each of
/// the schema `place`.
fn placed(place: &str) -> String {
    format!(r#""errors": {{"items": {place}}}, "errors_cut": {{"type": "boolean"}}"#)
}

/// The contract of `POST /notes` that reads a note and answers `204`, and
/// as `responses` say, and what it skips.
fn writing(responses: &str) -> (Contract, Vec<Skipped>) {
    let note = r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#;
    let body =
        format!(r#"{{"required": true, "content": {{"application/json": {{"schema": {note}}}}}}}"#);
    read(
        "post",
        &format!(
            r#""requestBody": {body}, "responses": {{"204": {{"description": "Written."}}, {responses}}}"#
        ),
        "{}",
    )
}

/// Each problem the one operation of `contract` names: its code and its
/// status.
fn refusals(contract: &Contract) -> Vec<(&str, u16)> {
    contract.operations()[0]
        .refusals()
        .iter()
        .map(|refusal| (refusal.code(), refusal.status()))
        .collect()
}

#[test]
fn a_422_that_names_each_place_says_the_body_is_checked() {
    let (contract, skipped) = writing(&format!(r#""422": {}"#, problem(&placed(PLACE))));
    assert!(contract.operations()[0].is_checked());
    assert_eq!(refusals(&contract), Vec::<(&str, u16)>::new());
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_422_that_names_each_place_and_a_code_is_read_as_both() {
    let members = format!(r#"{}, "code": {{"enum": ["NOTE_FULL"]}}"#, placed(PLACE));
    let (contract, skipped) = writing(&format!(r#""422": {}"#, problem(&members)));
    assert!(contract.operations()[0].is_checked());
    assert_eq!(refusals(&contract), [("NOTE_FULL", 422)]);
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_422_of_places_another_writer_makes_is_listed_and_checks_nothing() {
    let cut = r#""errors_cut": {"type": "boolean"}"#;
    let others = [
        format!(r#""errors": {{"items": {PLACE}}}"#),
        format!(r#""errors": {{"type": "object"}}, {cut}"#),
        format!(r#""errors": {{"items": {{"type": "string"}}}}, {cut}"#),
        placed(r#"{"properties": {"pointer": {"type": "string"}}}"#),
        placed(r#"{"properties": {"reason": {"type": "string"}}}"#),
        cut.to_owned(),
    ];
    for members in others {
        let (contract, skipped) = writing(&format!(r#""422": {}"#, problem(&members)));
        assert!(!contract.operations()[0].is_checked(), "{members}");
        assert_eq!(
            places(&skipped),
            [(at("422").as_str(), "response")],
            "{members}"
        );
    }
}

#[test]
fn the_places_of_a_body_on_another_status_check_nothing() {
    let (contract, skipped) = writing(&format!(r#""409": {}"#, problem(&placed(PLACE))));
    assert!(!contract.operations()[0].is_checked());
    assert_eq!(places(&skipped), [(at("409").as_str(), "response")]);
    let members = format!(r#"{}, "code": {{"enum": ["NOTE_SHIPPED"]}}"#, placed(PLACE));
    let (contract, skipped) = writing(&format!(r#""409": {}"#, problem(&members)));
    assert!(!contract.operations()[0].is_checked());
    assert_eq!(refusals(&contract), [("NOTE_SHIPPED", 409)]);
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_422_of_a_code_alone_names_a_problem_and_checks_nothing() {
    let members = r#""code": {"enum": ["NOTE_FULL"]}"#;
    let (contract, skipped) = writing(&format!(r#""422": {}"#, problem(members)));
    assert!(!contract.operations()[0].is_checked());
    assert_eq!(refusals(&contract), [("NOTE_FULL", 422)]);
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_checked_body_this_crate_writes_is_read_as_it_is_read_back() {
    let write = || {
        Operation::post("writeNote", "/notes")
            .body::<NewNote>()
            .checked()
    };
    for operation in [write(), write().refuses("NOTE_FULL", 422)] {
        let contract = Contract::new().with(operation).unwrap();
        let openapi = contract.openapi("Notes", "1.0.0");
        let (read, skipped) = Contract::read_any(&openapi).unwrap();
        assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
        assert!(read.operations()[0].is_checked());
        assert_eq!(read, Contract::read(&openapi).unwrap());
    }
}

#[test]
fn a_reason_that_names_no_rule_is_listed_and_each_kind_of_one_is_kept() {
    let place = r#"{"properties": {"pointer": {"type": "string"}, "reason": {"anyOf": [{"enum": ["taken", "minLength", 3]}, {"type": "string"}]}}}"#;
    let (contract, skipped) = writing(&format!(r#""422": {}"#, problem(&placed(place))));
    let operation = &contract.operations()[0];
    assert!(operation.is_checked());
    assert_eq!(operation.rules(), ["taken"]);
    let reasons = format!(
        "{}/content/application~1problem+json/schema/properties/errors/items/properties/reason/anyOf/0/enum",
        at("422")
    );
    assert_eq!(
        places(&skipped),
        [
            (format!("{reasons}/1").as_str(), "unheld"),
            (format!("{reasons}/2").as_str(), "unheld"),
        ]
    );
}
