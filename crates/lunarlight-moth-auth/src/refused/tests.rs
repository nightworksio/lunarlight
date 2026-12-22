use http::header::WWW_AUTHENTICATE;
use lunarlight_store::{FailedKind, StoreError};

use super::*;

/// One refusal of every kind.
pub(crate) fn every() -> Vec<AuthRefusal> {
    vec![
        AuthRefusal::NoBearer,
        AuthRefusal::Bearer {
            reason: lunarlight_token::Kind::Expired,
        },
        AuthRefusal::BearerEnded,
        AuthRefusal::NoSession,
        AuthRefusal::SessionIdle,
        AuthRefusal::SessionExpired,
        AuthRefusal::CrossOrigin,
        AuthRefusal::CsrfToken,
        AuthRefusal::NoFlow,
        AuthRefusal::FlowExpired,
        AuthRefusal::State,
        AuthRefusal::Callback {
            reason: lunarlight_oauth::Reason::Malformed,
        },
        AuthRefusal::Denied {
            code: Some("access_denied".to_owned()),
        },
        AuthRefusal::Exchange {
            reason: lunarlight_oauth::Reason::Refused,
        },
        AuthRefusal::Unreachable,
        AuthRefusal::NoIdToken,
        AuthRefusal::IdToken {
            refused: lunarlight_webhook::Refused::WrongNonce,
        },
        AuthRefusal::Passkey {
            reason: lunarlight_webauthn::Kind::Challenge,
        },
        AuthRefusal::Store {
            failed: FailedKind::Unavailable,
        },
        AuthRefusal::Unrandom,
        AuthRefusal::Setting {
            what: "session's cookie",
        },
    ]
}

#[test]
fn each_refusal_has_its_own_kind_status_and_sentence() {
    let expected = [
        ("no_bearer", 401, "the request carries no bearer token"),
        (
            "bearer",
            401,
            "the request's bearer token is not one the application takes",
        ),
        (
            "bearer_ended",
            401,
            "the request's bearer token is of before its subject's sessions were ended",
        ),
        (
            "no_session",
            401,
            "the request carries no session the application holds",
        ),
        (
            "session_idle",
            401,
            "the session was left unused for longer than it is kept",
        ),
        (
            "session_expired",
            401,
            "the session is older than it is kept",
        ),
        (
            "cross_origin",
            403,
            "the request was sent from another site",
        ),
        (
            "csrf_token",
            403,
            "the request carries no token of its session's form",
        ),
        (
            "no_flow",
            400,
            "no sign-in was begun in this browser that this answers",
        ),
        (
            "flow_expired",
            400,
            "the sign-in this answers was begun too long ago",
        ),
        (
            "state",
            400,
            "the browser came back with another state than it was sent with",
        ),
        (
            "callback",
            400,
            "the browser came back without an answer that can be read",
        ),
        ("denied", 403, "the provider would not sign the person in"),
        ("exchange", 502, "the provider answered with no token"),
        ("unreachable", 502, "nothing answered at the provider"),
        ("no_id_token", 502, "the provider answered with no ID token"),
        (
            "id_token",
            401,
            "the provider's ID token is not one the application takes",
        ),
        ("passkey", 401, "the passkey's answer does not hold"),
        (
            "store",
            503,
            "the store the application keeps sign-ins in did not answer",
        ),
        ("unrandom", 503, "the host gave no random bytes"),
        (
            "setting",
            500,
            "the application's setting of the session's cookie cannot be used",
        ),
    ];
    let refusals = every();
    assert_eq!(refusals.len(), expected.len());
    for (refusal, (kind, status, sentence)) in refusals.iter().zip(expected) {
        assert_eq!(refusal.kind(), kind);
        assert_eq!(refusal.status().as_u16(), status, "{kind}");
        assert_eq!(refusal.to_string(), sentence, "{kind}");
    }
}

#[test]
fn a_refusal_names_the_cause_its_component_gave_for_the_log_alone() {
    let causes: Vec<(&str, Option<&str>)> = every()
        .iter()
        .map(|refusal| (refusal.kind(), refusal.cause()))
        .collect();
    let named: Vec<(&str, &str)> = causes
        .iter()
        .filter_map(|(kind, cause)| cause.map(|cause| (*kind, cause)))
        .collect();
    assert_eq!(
        named,
        [
            ("bearer", "expired"),
            ("callback", "malformed"),
            ("exchange", "refused"),
            ("id_token", "wrong_nonce"),
            ("passkey", "challenge"),
            ("store", "unavailable"),
            ("setting", "session's cookie"),
        ]
    );
}

#[test]
fn a_refusal_answers_as_a_problem_with_a_bearer_challenge_where_a_token_was_asked_for() {
    for refusal in every() {
        let challenge = refusal.challenge();
        let status = refusal.status();
        let response = crate::testing::answered(refusal.clone());
        assert_eq!(response.status(), status, "{}", refusal.kind());
        let document = String::from_utf8(response.body().clone()).unwrap();
        let kind = format!(r#","kind":"{}"}}"#, refusal.kind());
        assert!(
            document.starts_with(r#"{"type":"about:blank","#),
            "{document}"
        );
        assert!(document.ends_with(&kind), "{document}");
        assert_eq!(
            response.headers().get(http::header::CONTENT_TYPE).unwrap(),
            "application/problem+json"
        );
        assert_eq!(
            response
                .headers()
                .get(WWW_AUTHENTICATE)
                .map(|value| value.to_str().unwrap()),
            challenge,
            "{}",
            refusal.kind()
        );
    }
    assert_eq!(AuthRefusal::NoBearer.challenge(), Some("Bearer"));
    assert_eq!(
        AuthRefusal::Bearer {
            reason: lunarlight_token::Kind::BadSignature
        }
        .challenge(),
        Some("Bearer error=\"invalid_token\"")
    );
    assert_eq!(
        AuthRefusal::BearerEnded.challenge(),
        Some("Bearer error=\"invalid_token\"")
    );
    assert_eq!(AuthRefusal::BearerEnded.cause(), None);
    assert_eq!(AuthRefusal::NoSession.challenge(), None);
}

#[test]
fn a_refusal_is_handed_to_the_core_whole_and_kept_for_an_application_s_codes() {
    for refusal in every() {
        let refused = FeatureRefusal::from(refusal.clone());
        assert_eq!(refused.kind(), refusal.kind());
        assert_eq!(refused.status(), refusal.status());
        assert_eq!(refused.cause(), refusal.cause());
        assert_eq!(refused.to_string(), refusal.to_string());
        assert_eq!(refused.explanation(), refusal.explanation());
        assert_eq!(refused.refused::<AuthRefusal>(), Some(&refusal));
        let challenge = refused.headers().get(WWW_AUTHENTICATE);
        assert_eq!(
            challenge.map(|value| value.to_str().unwrap()),
            refusal.challenge(),
            "{}",
            refusal.kind()
        );
        assert_eq!(Refusal::from(refusal.clone()), Refusal::from(refused));
    }
}

#[test]
fn a_store_that_failed_is_named_by_its_side_and_nothing_it_said() {
    let error = StoreError::refused("no such table: secret_key_42");
    let refusal = stored(&error);
    assert_eq!(
        refusal,
        AuthRefusal::Store {
            failed: FailedKind::Refused
        }
    );
    assert!(!format!("{refusal:?}").contains("secret_key_42"));
    assert!(!refusal.to_string().contains("secret_key_42"));
}

#[test]
fn a_refusal_shows_its_kind_and_its_cause_alone() {
    let denied = AuthRefusal::Denied {
        code: Some("access_denied".to_owned()),
    };
    assert_eq!(
        format!("{denied:?}"),
        "AuthRefusal { kind: \"denied\", cause: None, .. }"
    );
    let bearer = AuthRefusal::Bearer {
        reason: lunarlight_token::Kind::Expired,
    };
    let shown = format!("{bearer:?}");
    assert!(
        shown.starts_with("AuthRefusal { kind: \"bearer\", cause: Some("),
        "{shown}"
    );
}
