//! An error written as an RFC 9457 problem document.

use lunarlight_json::quoted;
#[cfg(feature = "problem")]
use lunarlight_problem::Problem;

use crate::refusal::Refusal;

/// The type of a problem that says no more than its status, as RFC 9457
/// §4.2.1 has it.
const BLANK: &str = "about:blank";

/// A JSON object of `members`, each a name and its value written as JSON
/// already, in their order.
fn object(members: &[(&str, String)]) -> String {
    let written: Vec<String> = members
        .iter()
        .map(|(name, value)| format!("{}:{value}", quoted(name)))
        .collect();
    format!("{{{}}}", written.join(","))
}

/// The document of `refusal` where the application names no code of its
/// own for it: of the type `about:blank`, whose title is its status's
/// reason, as RFC 9457 §4.2.1 has it, its own sentence the detail and its
/// kind beside it, for a client that tells one refusal from another.
pub(crate) fn blank(refusal: &Refusal) -> String {
    let status = refusal.status();
    object(&[
        ("type", quoted(BLANK)),
        ("title", quoted(status.canonical_reason().unwrap_or_default())),
        ("status", status.as_u16().to_string()),
        ("detail", quoted(&refusal.to_string())),
        ("kind", quoted(refusal.kind())),
    ])
}

/// The document of `problem`: the members its own serialisation writes,
/// in its order, its cause a document of its own where it has one.
///
/// It is written here, through `lunarlight-json`'s one way of quoting a
/// string, so that answering a problem brings in no serialiser; the
/// tests hold it to the problem's own serialisation.
#[cfg(feature = "problem")]
pub(crate) fn explained(problem: &Problem) -> String {
    let declared = problem.code().declaration();
    let mut members = vec![
        ("type", quoted(&declared.uri())),
        ("title", quoted(declared.title)),
        ("status", declared.status.to_string()),
        ("detail", quoted(problem.what())),
        ("code", quoted(declared.code)),
        ("means", quoted(problem.means())),
        ("todo", quoted(problem.todo())),
        ("severity", quoted(declared.severity.as_str())),
    ];
    if let Some(wait) = problem.retry_after() {
        members.push(("retry_after", wait.as_secs().to_string()));
    }
    if let Some(cause) = problem.cause() {
        members.push(("cause", explained(cause)));
    }
    object(&members)
}

#[cfg(test)]
mod tests {
    use http::Method;
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn a_refusal_with_no_code_is_a_blank_problem_of_its_status_and_kind() {
        let refusal = Refusal::MethodNotAllowed {
            allowed: vec![Method::GET],
        };
        let document: Value = serde_json::from_str(&blank(&refusal)).unwrap();
        assert_eq!(
            document,
            json!({
                "type": "about:blank",
                "title": "Method Not Allowed",
                "status": 405,
                "detail": "no route answers the request's method at its path, which answers GET",
                "kind": "method_not_allowed",
            })
        );
        assert_eq!(
            blank(&Refusal::Text),
            r#"{"type":"about:blank","title":"Bad Request","status":400,"detail":"the body is not UTF-8 text","kind":"text"}"#
        );
    }

    #[cfg(feature = "problem")]
    mod problems {
        use std::time::Duration;

        use lunarlight_problem::Problem;

        use super::super::explained;
        use super::*;

        lunarlight_problem::codes! {
            index: "https://acme.example/errors",
            SHIPPED = "ACME-1" { status: 409, title: "Shipped", docs: "It has shipped." },
            CLOSED = "ACME-2" {
                status: 503,
                severity: Warning,
                title: "Closed",
                docs: "It opens at eight.",
            },
        }

        /// The document a problem's own serialisation writes.
        fn serialised(problem: &Problem) -> Value {
            serde_json::to_value(problem).unwrap()
        }

        #[test]
        fn a_problem_is_written_as_its_own_serialisation_writes_it() {
            let cause = Problem::new(CLOSED, "Closed \"now\".", "No orders.", "Wait.")
                .with_retry_after(Duration::from_millis(1_500));
            let problem = Problem::new(SHIPPED, "It shipped.\n", "Too late.", "Return it.")
                .with_detail("not in the document")
                .caused_by(cause);
            let written: Value = serde_json::from_str(&explained(&problem)).unwrap();
            assert_eq!(written, serialised(&problem));
            assert_eq!(written["cause"]["retry_after"], 2);
            assert_eq!(written["cause"]["severity"], "warning");
            assert!(written.get("retry_after").is_none());
            let alone = Problem::new(SHIPPED, "a", "b", "c");
            let text = explained(&alone);
            assert_eq!(
                text,
                r#"{"type":"https://acme.example/errors#acme-1","title":"Shipped","status":409,"detail":"a","code":"ACME-1","means":"b","todo":"c","severity":"error"}"#
            );
        }
    }
}
