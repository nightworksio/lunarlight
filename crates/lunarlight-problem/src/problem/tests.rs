use serde_json::json;

use super::*;

crate::codes! {
    index: "https://acme.example/errors",
    ACME_E0001 = {
        status: 409,
        title: "The order has already shipped",
        docs: "Return it instead.",
    }
}

fn a_problem() -> Problem {
    Problem::new(
        ACME_E0001,
        "Order 7 shipped this morning.",
        "It can no longer be changed.",
        "Return it when it arrives.",
    )
}

#[test]
fn a_problem_carries_its_code_and_its_three_explanations() {
    let problem = a_problem();
    assert_eq!(problem.code(), ACME_E0001);
    assert_eq!(problem.what(), "Order 7 shipped this morning.");
    assert_eq!(problem.means(), "It can no longer be changed.");
    assert_eq!(problem.todo(), "Return it when it arrives.");
    assert_eq!(problem.detail(), None);
    assert_eq!(problem.status(), 409);
    assert_eq!(
        problem.to_string(),
        "ACME_E0001: Order 7 shipped this morning."
    );
}

#[test]
fn a_problem_serialises_as_a_problem_document_without_its_detail() {
    let problem = a_problem().with_detail("carrier answered 200");
    assert_eq!(
        serde_json::to_value(&problem).unwrap(),
        json!({
            "type": "https://acme.example/errors#acme_e0001",
            "title": "The order has already shipped",
            "status": 409,
            "detail": "Order 7 shipped this morning.",
            "code": "ACME_E0001",
            "means": "It can no longer be changed.",
            "todo": "Return it when it arrives.",
        })
    );
}

#[test]
fn a_credential_in_a_service_message_never_reaches_the_problem() {
    let value = ["abc", "123"].concat();
    let problem = a_problem().with_detail(&format!(
        "could not apply:\n  ACME_API_KEY: {value}\n  retries: 3"
    ));
    assert_eq!(
        problem.detail(),
        Some("could not apply:\n  ACME_API_KEY: [REDACTED]\n  retries: 3")
    );
    assert!(!format!("{problem:?}").contains(&value));
}

#[test]
fn detail_that_carries_no_credential_is_untouched() {
    // Detail that withheld everything would be detail that says nothing.
    let said = "connection refused (os error 61)";
    assert_eq!(a_problem().with_detail(said).detail(), Some(said));
}

#[test]
fn a_typed_error_becomes_a_problem_under_the_code_it_is_given() {
    struct Shipped;
    impl Explain for Shipped {
        fn explain(&self, code: Code) -> Problem {
            Problem::new(code, "what", "means", "todo")
        }
    }
    let problem = Shipped.explain(ACME_E0001);
    assert_eq!(problem.code(), ACME_E0001);
    assert_eq!(problem.what(), "what");
}
