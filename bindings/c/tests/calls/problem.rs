//! `problem`: each call answered as the bridge answers it, and a request
//! that is no text, or an answer with nowhere to go, refused.

use lunarlight_bridge::problem as bridge;
use lunarlight_c::problem::{
    lunarlight_problem_document, lunarlight_problem_explained, lunarlight_problem_folded,
    lunarlight_problem_retry,
};
use serde_json::{Value, json};

use super::surface::called;
use super::surface::problem::{document, explained, folded, retry};
use super::{NOT_UTF8, NOWHERE, UNREAD, declined, nowhere, said};

/// The declaration of the code `code`, which an index does not hold.
fn declared(code: &str) -> Value {
    json!({ "code": code, "status": 409, "title": "Shipped", "docs": "Return it instead." })
}

/// A problem of the code `code`, which says `what`.
fn problem(code: &str, what: &str) -> Value {
    json!({
        "declared": declared(code),
        "what": what,
        "means": "Nothing was sent.",
        "todo": "Return it instead.",
    })
}

#[test]
fn each_call_answers_as_the_bridge_s() {
    let one = problem("ACME_E0001", "Order 7 shipped.").to_string();
    assert_eq!(document(&one), bridge::document(&one));
    let many = json!([
        problem("ACME_E0001", "a"),
        problem("ACME_E0002", "b"),
        problem("ACME_E0001", "a"),
    ])
    .to_string();
    assert_eq!(folded(&many), bridge::folded(&many));
    let mut placed = declared("ACME_E0001");
    placed["index"] = json!("https://acme.example/errors");
    for declaration in [declared("ACME_E0001"), json!({ "code": "" }), placed] {
        let declaration = declaration.to_string();
        assert_eq!(explained(&declaration), bridge::explained(&declaration));
    }
    for attempt in [1, 3] {
        let tries = json!({ "retry": { "attempts": 3 }, "attempt": attempt, "draw": null });
        assert_eq!(retry(&tries.to_string()), bridge::retry(&tries.to_string()));
    }
    assert_eq!(document("{}"), bridge::document("{}"));
}

#[test]
fn a_request_that_is_no_text_is_refused() {
    let refused = [
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_problem_document(NOT_UTF8.as_ptr(), 2, out, failure) }
        }),
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_problem_folded(NOT_UTF8.as_ptr(), 2, out, failure) }
        }),
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_problem_retry(NOT_UTF8.as_ptr(), 2, out, failure) }
        }),
    ];
    for refused in refused {
        assert_eq!(said(&declined(refused)), UNREAD);
    }
    let explains = called(|out, failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_problem_explained(NOT_UTF8.as_ptr(), 2, out, failure) }
    });
    assert_eq!(said(&declined(explains)), UNREAD);
}

#[test]
fn an_answer_with_nowhere_to_go_is_refused() {
    // A problem the bridge answers, so what refuses it is where the answer
    // would go: its code names the index it is in.
    let mut placed = problem("ACME_E0001", "Order 7 shipped.");
    placed["declared"]["index"] = json!("https://acme.example/errors");
    let one = placed.to_string();
    let many = json!([placed]).to_string();
    let plain = declared("ACME_E0001").to_string();
    let tries = json!({ "retry": { "attempts": 3 }, "attempt": 1, "draw": null }).to_string();
    let refused = [
        nowhere(|failure| {
            // SAFETY: the problem is lent for the call.
            unsafe { lunarlight_problem_document(one.as_ptr(), one.len(), None, failure) }
        }),
        nowhere(|failure| {
            // SAFETY: the problems are lent for the call.
            unsafe { lunarlight_problem_folded(many.as_ptr(), many.len(), None, failure) }
        }),
        nowhere(|failure| {
            // SAFETY: the declaration is lent for the call.
            unsafe { lunarlight_problem_explained(plain.as_ptr(), plain.len(), None, failure) }
        }),
        nowhere(|failure| {
            // SAFETY: the retry is lent for the call.
            unsafe { lunarlight_problem_retry(tries.as_ptr(), tries.len(), None, failure) }
        }),
    ];
    for refused in refused {
        assert_eq!(said(&refused), ("request", NOWHERE));
    }
}
