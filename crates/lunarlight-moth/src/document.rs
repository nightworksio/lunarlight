//! A refusal the application names no code for, written as an RFC 9457
//! problem document.

use lunarlight_json::New;
use lunarlight_said::Says as _;

use crate::refusal::Refusal;

/// The type of a problem that says no more than its status, as RFC 9457
/// §4.2.1 has it.
const BLANK: &str = "about:blank";

/// The document of `refusal` where the application names no code of its
/// own for it: of the type `about:blank`, whose title is its status's
/// reason, as RFC 9457 §4.2.1 has it, its own sentence the detail and its
/// kind beside it, for a client that tells one refusal from another, and
/// after them each member a feature crate's refusal carries.
///
/// The detail is `told` where it is in the language of its reader, and what
/// it says in no language is in the member `message`, as a problem of a
/// code's has it.
pub(crate) fn blank(refusal: &Refusal, told: Option<&str>) -> String {
    let status = refusal.status();
    let code = status.as_u16().to_string();
    let english = refusal.to_string();
    let said = refusal.sentence().map(|sentence| sentence.said().json());
    let mut members = vec![
        ("type", New::String(BLANK)),
        (
            "title",
            New::String(status.canonical_reason().unwrap_or_default()),
        ),
        ("status", New::Number(&code)),
        ("detail", New::String(told.unwrap_or(&english))),
        ("kind", New::String(refusal.kind())),
    ];
    if let Some(said) = &said {
        members.push(("message", New::Object(vec![("detail", New::Raw(said))])));
    }
    // What a feature crate's refusal says beside these, written as JSON
    // when it was given.
    let beside = refusal.members().iter();
    members.extend(beside.map(|(name, value)| (*name, New::Raw(value))));
    New::Object(members).compact()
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
        let document: Value = serde_json::from_str(&blank(&refusal, None)).unwrap();
        assert_eq!(
            document,
            json!({
                "type": "about:blank",
                "title": "Method Not Allowed",
                "status": 405,
                "detail": "no route answers the request's method at its path, which answers GET",
                "kind": "method_not_allowed",
                "message": {
                    "detail": {
                        "id": "moth.refused.method_not_allowed",
                        "arguments": {"methods": "GET"}
                    }
                },
            })
        );
        let places = New::Array(vec![New::Object(vec![("pointer", New::String("/name"))])]);
        let refused = crate::FeatureRefusal::new("off", "invalid", http::StatusCode::IM_A_TEAPOT)
            .member("errors", &places)
            .member("cut", &New::Bool(false));
        assert_eq!(
            blank(&Refusal::from(refused), None),
            r#"{"type":"about:blank","title":"I'm a teapot","status":418,"detail":"off","kind":"invalid","errors":[{"pointer":"/name"}],"cut":false}"#
        );
        assert_eq!(
            blank(&Refusal::Text, None),
            r#"{"type":"about:blank","title":"Bad Request","status":400,"detail":"the body is not UTF-8 text","kind":"text","message":{"detail":{"id":"moth.refused.text","arguments":{}}}}"#
        );
        let told = blank(&Refusal::Text, Some("geen tekst"));
        assert!(
            told.contains(r#""detail":"geen tekst","kind":"text","message":{"#),
            "{told}"
        );
    }
}
