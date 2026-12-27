//! A refusal the application names no code for, written as an RFC 9457
//! problem document.

use http::StatusCode;
use lunarlight_json::New;
use lunarlight_said::{Said, Says as _, Sentence};
use lunarlight_secret::withheld::{Quoted, QuotedSaid};

use crate::refusal::Refusal;
use crate::titles;

/// The type of a problem that says no more than its status, as RFC 9457
/// §4.2.1 has it.
const BLANK: &str = "about:blank";

/// What a refusal of no code says to a person: its title and its detail.
pub(crate) struct Words {
    /// The title, where the name of its status is a message.
    pub(crate) title: Option<String>,
    pub(crate) detail: String,
}

/// The two sentences of `refusal`, as `say` puts each into a language:
/// nothing where it has no words for one, or the refusal is no message. A
/// status whose name is none has no title in them.
pub(crate) fn words(refusal: &Refusal, say: &dyn Fn(&Said<'_>) -> Option<String>) -> Option<Words> {
    let (_, said) = QuotedSaid::of(&refusal.sentence()?);
    let detail = said.told(say)?;
    let title = match title(refusal.status()) {
        Some(title) => Some(say(&title.said())?),
        None => None,
    };
    Some(Words { title, detail })
}

/// The document of `refusal` where the application names no code of its
/// own for it: of the type `about:blank`, whose title is its status's
/// reason, as RFC 9457 §4.2.1 has it, its own sentence the detail and its
/// kind beside it, for a client that tells one refusal from another, and
/// after them each member a feature crate's refusal carries.
///
/// The title and the detail are `told`'s where they are in the language of
/// its reader, and what they say in no language is in the member `message`,
/// as a problem of a code's has it. A credential is withheld from each, as a
/// problem of a code's withholds one.
pub(crate) fn blank(refusal: &Refusal, told: Option<&Words>) -> String {
    let status = refusal.status();
    let code = status.as_u16().to_string();
    let (english, said) = match refusal.sentence() {
        Some(sentence) => {
            let (english, said) = QuotedSaid::of(&sentence);
            (english, Some(said.said().json()))
        }
        None => (Quoted::new(refusal).as_str().to_owned(), None),
    };
    let named = title(status).map(|title| title.said().json());
    let told_title = told.and_then(|told| told.title.as_deref());
    let reason = status.canonical_reason().unwrap_or_default();
    let mut members = vec![
        ("type", New::String(BLANK)),
        ("title", New::String(told_title.unwrap_or(reason))),
        ("status", New::Number(&code)),
        (
            "detail",
            New::String(told.map_or(&english, |told| &told.detail)),
        ),
        ("kind", New::String(refusal.kind())),
    ];
    if let Some(said) = &said {
        let mut message: Vec<(&str, New<'_>)> = Vec::new();
        message.extend(named.as_deref().map(|named| ("title", New::Raw(named))));
        message.push(("detail", New::Raw(said)));
        members.push(("message", New::Object(message)));
    }
    // What a feature crate's refusal says beside these, written as JSON
    // when it was given.
    let beside = refusal.members().iter();
    members.extend(beside.map(|(name, value)| (*name, New::Raw(value))));
    New::Object(members).compact()
}

/// The name of `status` as a message, where it is one a refusal is usually
/// answered with.
fn title(status: StatusCode) -> Option<Sentence<'static>> {
    Some(match status.as_u16() {
        400 => titles::title_bad_request(),
        401 => titles::title_unauthorized(),
        402 => titles::title_payment_required(),
        403 => titles::title_forbidden(),
        404 => titles::title_not_found(),
        405 => titles::title_method_not_allowed(),
        406 => titles::title_not_acceptable(),
        408 => titles::title_request_timeout(),
        409 => titles::title_conflict(),
        410 => titles::title_gone(),
        411 => titles::title_length_required(),
        412 => titles::title_precondition_failed(),
        413 => titles::title_payload_too_large(),
        414 => titles::title_uri_too_long(),
        415 => titles::title_unsupported_media_type(),
        416 => titles::title_range_not_satisfiable(),
        417 => titles::title_expectation_failed(),
        421 => titles::title_misdirected_request(),
        422 => titles::title_unprocessable_entity(),
        425 => titles::title_too_early(),
        426 => titles::title_upgrade_required(),
        428 => titles::title_precondition_required(),
        429 => titles::title_too_many_requests(),
        431 => titles::title_request_header_fields_too_large(),
        451 => titles::title_unavailable_for_legal_reasons(),
        500 => titles::title_internal_server_error(),
        501 => titles::title_not_implemented(),
        502 => titles::title_bad_gateway(),
        503 => titles::title_service_unavailable(),
        504 => titles::title_gateway_timeout(),
        _ => return None,
    })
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
                    "title": {"id": "moth.title.method_not_allowed", "arguments": {}},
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
            .and_then(|refused| refused.member("cut", &New::Bool(false)))
            .unwrap();
        assert_eq!(
            blank(&Refusal::from(refused), None),
            r#"{"type":"about:blank","title":"I'm a teapot","status":418,"detail":"off","kind":"invalid","errors":[{"pointer":"/name"}],"cut":false}"#
        );
        assert_eq!(
            blank(&Refusal::Text, None),
            r#"{"type":"about:blank","title":"Bad Request","status":400,"detail":"the body is not UTF-8 text","kind":"text","message":{"title":{"id":"moth.title.bad_request","arguments":{}},"detail":{"id":"moth.refused.text","arguments":{}}}}"#
        );
        let said = |said: &Said<'_>| Some(format!("<{}>", said.id()));
        let told = blank(&Refusal::Text, words(&Refusal::Text, &said).as_ref());
        assert!(
            told.contains(r#""title":"<moth.title.bad_request>""#),
            "{told}"
        );
        assert!(told.contains(r#""detail":"<moth.refused.text>""#), "{told}");
    }

    /// A refusal is worded by the application, which may repeat what another
    /// system said.
    #[test]
    fn a_credential_in_a_refusal_is_in_neither_language() {
        let value = ["abcdef", "1234", "567890"].concat();
        let address = format!("https://ana:{value}@indexer.example/api");
        let feature = |text: String| {
            crate::FeatureRefusal::new(text, "upstream", http::StatusCode::BAD_GATEWAY)
        };
        let sentence = Sentence::new("acme.refused", format!("{address} refused"))
            .public("address", address.as_str());
        let plain = || Sentence::plain("acme.plain", "It was not sent.");
        let explained = [plain(), plain(), plain()];
        let refusal = Refusal::from(feature(String::new()).saying(sentence, explained));
        let dutch = |said: &Said<'_>| Some(format!("geweigerd: {}", said.json()));
        let told = blank(&refusal, words(&refusal, &dutch).as_ref());
        assert!(told.contains("geweigerd"), "{told}");
        let text = Refusal::from(feature(format!("{address} refused")));
        for document in [blank(&refusal, None), told, blank(&text, None)] {
            assert!(!document.contains(&value), "{document}");
            assert!(document.contains("[REDACTED]"), "{document}");
        }
    }

    #[test]
    fn a_title_is_the_name_of_its_status() {
        let named = |code: u16| {
            let status = StatusCode::from_u16(code).unwrap();
            title(status).map(|title| (title.english().to_owned(), status.canonical_reason()))
        };
        let told: Vec<_> = (400..600).filter_map(named).collect();
        assert_eq!(told.len(), 30);
        for (title, reason) in told {
            assert_eq!(Some(title.as_str()), reason);
        }
        assert_eq!(named(418), None);
    }

    #[test]
    fn both_sentences_are_told_or_neither() {
        for missing in ["moth.title.not_found", "moth.refused.not_found"] {
            let most = |said: &Said<'_>| (said.id() != missing).then(String::new);
            assert!(words(&Refusal::NotFound, &most).is_none(), "{missing}");
        }
    }
}
