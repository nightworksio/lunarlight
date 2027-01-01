use super::*;
use crate::testing::notes;
use crate::{Contract, diff};

lunarlight_problem::codes! {
    index: "https://acme.example/errors",
    UNDESCRIBED = "ACME-1" { status: 500, title: "Not described", docs: "Mend it." }
}

#[test]
fn an_operation_not_taken_says_where_to_mend_it() {
    let error = Error::new(Kind::Repeated, "show note");
    let problem = error.explain(UNDESCRIBED);
    assert_eq!(problem.code(), UNDESCRIBED);
    assert_eq!(
        problem.what(),
        "An operation could not be taken into the contract."
    );
    assert_eq!(
        problem.means(),
        "The application does not describe its routes as it was written to."
    );
    assert_eq!(
        problem.todo(),
        "Mend the operation, or the type it names, at the place the detail says."
    );
    assert_eq!(problem.detail(), Some(error.to_string().as_str()));
    assert!(problem.said().is_some());
    let said = problem.detail_said().map(lunarlight_said::Said::id);
    assert_eq!(said, Some("contract.part.at"));
}

#[test]
fn a_contract_not_read_back_and_a_namespace_refused_say_so() {
    let unread = Error::new(Kind::Unread, "/openapi").explain(UNDESCRIBED);
    assert_eq!(unread.what(), "A contract could not be read back.");
    assert_eq!(
        unread.means(),
        "It is not compared, and no client is written from it."
    );
    assert_eq!(
        unread.todo(),
        "Keep the contract released as the OpenAPI document this crate wrote of it."
    );
    let namespace = Error::new(Kind::Namespace, "acme").explain(UNDESCRIBED);
    assert_eq!(
        namespace.what(),
        "A client's namespace is not one PHP writes."
    );
    assert_eq!(namespace.means(), "No client is written.");
    assert_eq!(
        namespace.todo(),
        "Name the namespace by segments each written as PHP names a class."
    );
}

#[test]
fn a_document_not_read_as_a_contract_says_what_is_read() {
    for kind in [Kind::Version, Kind::TooLarge] {
        let problem = Error::new(kind, "/openapi").explain(UNDESCRIBED);
        assert_eq!(
            problem.what(),
            "A document could not be read as a contract."
        );
        assert_eq!(
            problem.means(),
            "No contract is read from it, and no client is written."
        );
        assert_eq!(
            problem.todo(),
            "Hand over an OpenAPI 3.2, 3.1 or 3.0 document within what the reader takes."
        );
    }
}

#[test]
fn a_rule_misnamed_says_how_to_name_it() {
    let error = Error::new(Kind::Rule, "type");
    let problem = error.explain(UNDESCRIBED);
    assert_eq!(
        problem.what(),
        "A rule of a route is not named as a client can match on."
    );
    assert_eq!(problem.means(), "The route is not added, or not described.");
    assert_eq!(
        problem.todo(),
        "Name the rule by a word in snake_case that is no keyword of a schema."
    );
    assert_eq!(problem.detail(), Some(error.to_string().as_str()));
}

#[test]
fn names_written_alike_say_how_to_part_them() {
    let error = Error::new(Kind::Collided, "`AB` names both `a-b` and `a_b`");
    let problem = error.explain(UNDESCRIBED);
    assert_eq!(
        problem.what(),
        "Two names of a contract are written alike in a client."
    );
    assert_eq!(problem.means(), "No client is written.");
    assert_eq!(
        problem.todo(),
        "Rename one of each two in its type's schema, or ask the client to number them."
    );
    assert_eq!(problem.detail(), Some(error.to_string().as_str()));
}

#[test]
fn a_language_with_no_client_says_which_have_one() {
    let error = Error::new(Kind::Language, "go");
    let problem = error.explain(UNDESCRIBED);
    assert_eq!(
        problem.what(),
        "A client is asked for in a language none is written in."
    );
    assert_eq!(problem.means(), "No client is written.");
    assert_eq!(
        problem.todo(),
        "Ask for a client in PHP, Python, Rust or TypeScript."
    );
    assert_eq!(problem.detail(), Some(error.to_string().as_str()));
}

#[test]
fn a_breaking_contract_says_how_to_keep_its_clients() {
    let breaking = diff(&notes(), &Contract::new()).holds().unwrap_err();
    let problem = breaking.explain(UNDESCRIBED);
    assert_eq!(
        problem.what(),
        "The contract breaks a client of the one released before it."
    );
    assert_eq!(
        problem.means(),
        "A client written against the contract released fails on the service as it is."
    );
    assert_eq!(
        problem.todo(),
        "Keep what the clients use as it was, or release the contract as a new version."
    );
    assert_eq!(problem.detail(), Some(breaking.to_string().as_str()));
    assert!(problem.said().is_some());
    let said = problem.detail_said().map(lunarlight_said::Said::id);
    assert_eq!(said, Some("contract.breaking.first"));
}

#[test]
fn an_operation_refuses_with_a_code_on_the_status_it_is_declared_with() {
    let operation =
        crate::Operation::delete("forget note", "/notes/{id}").refuses_with(UNDESCRIBED);
    let refused: Vec<(&str, u16)> = operation
        .refusals()
        .iter()
        .map(|refusal| (refusal.code(), refusal.status()))
        .collect();
    assert_eq!(refused, [("ACME-1", 500)]);
}
