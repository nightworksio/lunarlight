//! A refusal the application names no code for, written as an RFC 9457
//! problem document.

use lunarlight_json::New;

use crate::refusal::Refusal;

/// The type of a problem that says no more than its status, as RFC 9457
/// §4.2.1 has it.
const BLANK: &str = "about:blank";

/// The document of `refusal` where the application names no code of its
/// own for it: of the type `about:blank`, whose title is its status's
/// reason, as RFC 9457 §4.2.1 has it, its own sentence the detail and its
/// kind beside it, for a client that tells one refusal from another.
pub(crate) fn blank(refusal: &Refusal) -> String {
    let status = refusal.status();
    let (code, detail) = (status.as_u16().to_string(), refusal.to_string());
    New::Object(vec![
        ("type", New::String(BLANK)),
        (
            "title",
            New::String(status.canonical_reason().unwrap_or_default()),
        ),
        ("status", New::Number(&code)),
        ("detail", New::String(&detail)),
        ("kind", New::String(refusal.kind())),
    ])
    .compact()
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
}
