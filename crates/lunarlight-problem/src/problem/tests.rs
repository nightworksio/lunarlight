use std::error::Error as _;
use std::time::Duration;

use serde_json::json;

use super::*;

crate::codes! {
    index: "https://acme.example/errors",
    ACME_E0001 = {
        status: 409,
        title: "The order has already shipped",
        docs: "Return it instead.",
    },
    ACME_E0002 = {
        status: 503,
        severity: Critical,
        exit: 4,
        title: "The warehouse is closed",
        docs: "It opens at eight.",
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
    assert_eq!(problem.kind(), "ACME_E0001");
    assert_eq!(problem.what(), "Order 7 shipped this morning.");
    assert_eq!(problem.means(), "It can no longer be changed.");
    assert_eq!(problem.todo(), "Return it when it arrives.");
    assert_eq!(problem.detail(), None);
    assert_eq!(problem.status(), 409);
    assert_eq!(problem.severity(), Severity::Error);
    assert_eq!(problem.exit(), 1);
    assert_eq!(problem.retry_after(), None);
    assert!(problem.cause().is_none());
    assert_eq!(
        problem.to_string(),
        "ACME_E0001: Order 7 shipped this morning."
    );
}

#[test]
fn an_error_s_problem_is_its_three_explanations_and_its_own_sentence() {
    let said = [
        "Order 7 shipped this morning.",
        "It can no longer be changed.",
        "Return it when it arrives.",
    ];
    let problem = Problem::of(ACME_E0001, said, &"carrier answered 200");
    assert_eq!(problem, a_problem().with_detail("carrier answered 200"));
}

#[test]
fn a_problem_s_document_is_its_serialisation_written_as_text() {
    let cause = Problem::new(ACME_E0002, "Closed \"now\".\n\u{1}", "m", "t")
        .with_retry_after(Duration::from_millis(1_500));
    let problem = a_problem()
        .with_detail("carrier answered 200")
        .caused_by(cause);
    let document = problem.document();
    assert_eq!(document, serde_json::to_string(&problem).unwrap());
    assert!(document.starts_with(r#"{"type":"https://acme.example/errors#acme_e0001","title":"#));
    assert!(document.contains(r#""detail":"Closed \"now\".\n\u0001","#));
    assert!(document.ends_with(r#""severity":"critical","retry_after":2}}"#));
    assert!(!document.contains("carrier answered"));
    assert_eq!(
        a_problem().document(),
        r#"{"type":"https://acme.example/errors#acme_e0001","title":"The order has already shipped","status":409,"detail":"Order 7 shipped this morning.","code":"ACME_E0001","means":"It can no longer be changed.","todo":"Return it when it arrives.","severity":"error"}"#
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
            "severity": "error",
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

fn closed() -> Problem {
    Problem::new(
        ACME_E0002,
        "The warehouse is closed.",
        "Nothing ships today.",
        "Order again tomorrow.",
    )
}

#[test]
fn a_problem_matters_and_exits_as_its_code_is_declared() {
    let problem = closed();
    assert_eq!(problem.severity(), Severity::Critical);
    assert_eq!(problem.exit(), 4);
    assert_eq!(
        serde_json::to_value(&problem).unwrap()["severity"],
        "critical"
    );
}

#[test]
fn a_wait_is_carried_in_whole_seconds_a_part_of_one_rounded_up() {
    for (wait, said) in [
        (Duration::ZERO, 0),
        (Duration::from_secs(30), 30),
        (Duration::from_millis(1), 1),
        (Duration::from_millis(30_001), 31),
        (Duration::MAX, u64::MAX),
    ] {
        let problem = closed().with_retry_after(wait);
        assert_eq!(
            problem.retry_after(),
            Some(Duration::from_secs(said)),
            "{wait:?}"
        );
        assert_eq!(serde_json::to_value(&problem).unwrap()["retry_after"], said);
    }
}

#[test]
fn a_problem_says_what_caused_it_and_its_cause_is_its_source() {
    let problem = a_problem().with_detail("carrier answered 200").caused_by(
        closed()
            .with_detail("ACME_API_KEY=abc123")
            .with_retry_after(Duration::from_secs(60)),
    );
    let cause = problem.cause().unwrap();
    assert_eq!(cause.code(), ACME_E0002);
    assert_eq!(cause.detail(), Some("ACME_API_KEY= [REDACTED]"));
    let source = problem.source().unwrap();
    assert_eq!(source.to_string(), "ACME_E0002: The warehouse is closed.");
    assert!(source.source().is_none());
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
            "severity": "error",
            "cause": {
                "type": "https://acme.example/errors#acme_e0002",
                "title": "The warehouse is closed",
                "status": 503,
                "detail": "The warehouse is closed.",
                "code": "ACME_E0002",
                "means": "Nothing ships today.",
                "todo": "Order again tomorrow.",
                "severity": "critical",
                "retry_after": 60,
            },
        })
    );
}
