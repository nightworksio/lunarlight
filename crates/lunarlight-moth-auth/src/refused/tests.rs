use http::header::{RETRY_AFTER, WWW_AUTHENTICATE};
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
        AuthRefusal::Keys {
            reason: lunarlight_oauth::Reason::Busy,
        },
        AuthRefusal::Unreachable,
        AuthRefusal::NoIdToken,
        AuthRefusal::IdToken {
            refused: lunarlight_webhook::Refused::WrongNonce,
        },
        AuthRefusal::Passkey {
            reason: lunarlight_webauthn::Kind::Challenge,
        },
        AuthRefusal::Credentials,
        AuthRefusal::Throttled {
            wait: Some(Duration::from_secs(30)),
        },
        AuthRefusal::Unverified,
        AuthRefusal::PasswordShort,
        AuthRefusal::PasswordLong,
        AuthRefusal::Address,
        AuthRefusal::NoToken,
        AuthRefusal::TokenExpired,
        AuthRefusal::Link {
            reason: crate::Unusable::Refused(lunarlight_token::Kind::AlreadyUsed),
        },
        AuthRefusal::Accounts,
        AuthRefusal::Forbidden {
            ability: "note.edit",
        },
        AuthRefusal::NotFound {
            hidden: Some("note.read"),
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

/// The kind, the status and the sentence of each refusal, in the order of
/// [`every`].
const EXPECTED: &[(&str, u16, &str)] = &[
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
    (
        "provider_keys",
        502,
        "the provider's keys could not be read",
    ),
    ("unreachable", 502, "nothing answered at the provider"),
    ("no_id_token", 502, "the provider answered with no ID token"),
    (
        "id_token",
        401,
        "the provider's ID token is not one the application takes",
    ),
    ("passkey", 401, "the passkey's answer does not hold"),
    (
        "credentials",
        401,
        "the address and the password sign nobody in",
    ),
    (
        "throttled",
        429,
        "more was asked of one address or account than its limit holds",
    ),
    ("unverified", 403, "the account's address is not verified"),
    (
        "password_short",
        422,
        "the password chosen is shorter than a password is here",
    ),
    (
        "password_long",
        422,
        "the password chosen is longer than a password is here",
    ),
    (
        "address",
        422,
        "the address is empty, or longer than an address is",
    ),
    (
        "no_token",
        400,
        "the link's token names nothing that is kept",
    ),
    (
        "token_expired",
        400,
        "the link's token was made longer ago than it lasts",
    ),
    ("link", 400, "the link can no longer be used"),
    ("accounts", 503, "the application's accounts did not answer"),
    (
        "forbidden",
        403,
        "the request asks for what its sender may not do",
    ),
    ("not_found", 404, "what the request asks for is not there"),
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

#[test]
fn each_refusal_has_its_own_kind_status_and_sentence() {
    let refusals = every();
    assert_eq!(refusals.len(), EXPECTED.len());
    for (refusal, (kind, status, sentence)) in refusals.iter().zip(EXPECTED.iter().copied()) {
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
            ("provider_keys", "busy"),
            ("id_token", "wrong_nonce"),
            ("passkey", "challenge"),
            ("link", "already_used"),
            ("forbidden", "note.edit"),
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

#[test]
fn a_throttled_refusal_names_its_wait_in_whole_seconds_rounded_up() {
    let waits = [
        (Some(Duration::from_secs(30)), Some(30)),
        (Some(Duration::from_millis(30_001)), Some(31)),
        (Some(Duration::from_nanos(1)), Some(1)),
        (Some(Duration::ZERO), Some(0)),
        (Some(Duration::MAX), Some(u64::MAX)),
        (None, None),
    ];
    for (wait, seconds) in waits {
        let refusal = AuthRefusal::Throttled { wait };
        assert_eq!(refusal.retry_after(), seconds, "{wait:?}");
        let written = seconds.map(|seconds| seconds.to_string());
        let refused = FeatureRefusal::from(refusal.clone());
        let named = refused.headers().get(RETRY_AFTER);
        assert_eq!(
            named.map(|value| value.to_str().unwrap().to_owned()),
            written,
            "{wait:?}"
        );
        let response = crate::testing::answered(refusal);
        assert_eq!(response.status().as_u16(), 429);
        let sent = response.headers().get(RETRY_AFTER);
        assert_eq!(
            sent.map(|value| value.to_str().unwrap().to_owned()),
            written,
            "{wait:?}"
        );
    }
}

#[test]
fn no_other_refusal_names_a_wait() {
    for refusal in every() {
        let throttled = refusal.kind() == "throttled";
        assert_eq!(
            refusal.retry_after().is_some(),
            throttled,
            "{}",
            refusal.kind()
        );
        let refused = FeatureRefusal::from(refusal);
        assert_eq!(refused.headers().contains_key(RETRY_AFTER), throttled);
    }
}

#[test]
fn a_refusal_of_a_password_or_a_link_says_what_it_means_for_who_asked() {
    let means: Vec<(&str, &str)> = every()
        .iter()
        .map(|refusal| (refusal.kind(), refusal.explanation()[1]))
        .filter(|(kind, _)| {
            [
                "credentials",
                "throttled",
                "unverified",
                "password_short",
                "password_long",
                "address",
                "no_token",
                "token_expired",
                "link",
                "accounts",
            ]
            .contains(kind)
        })
        .collect();
    assert_eq!(
        means,
        [
            ("credentials", SIGNED_OUT),
            ("throttled", UNDONE),
            ("unverified", SIGNED_OUT),
            ("password_short", UNDONE),
            ("password_long", UNDONE),
            ("address", UNDONE),
            ("no_token", UNDONE),
            ("token_expired", UNDONE),
            ("link", SIGNED_OUT),
            ("accounts", UNDONE),
        ]
    );
    // Each says what happened and what to do in words of its own.
    let mut said: Vec<[&str; 3]> = every().iter().map(AuthRefusal::explanation).collect();
    said.retain(|[what, _, todo]| !what.is_empty() && !todo.is_empty());
    assert_eq!(said.len(), every().len());
    let short = AuthRefusal::PasswordShort.explanation();
    let long = AuthRefusal::PasswordLong.explanation();
    assert_eq!(short[0], "The password chosen is too short.");
    assert_eq!(long[0], "The password chosen is too long.");
    assert_eq!(
        AuthRefusal::Credentials.explanation()[0],
        "The address and the password sign nobody in."
    );
    assert_eq!(
        AuthRefusal::NoToken.explanation()[2],
        "Ask for a new link, and follow that one."
    );
    assert_eq!(
        AuthRefusal::TokenExpired.explanation()[2],
        "Ask for a new link, and follow it sooner."
    );
}

#[test]
fn a_thing_hidden_is_answered_and_logged_as_a_thing_that_is_not_there() {
    let hidden = AuthRefusal::NotFound {
        hidden: Some("note.read"),
    };
    let missing = AuthRefusal::NotFound { hidden: None };
    assert_ne!(hidden, missing);
    assert_eq!(hidden.cause(), None);
    assert_eq!(format!("{hidden:?}"), format!("{missing:?}"));
    assert_eq!(hidden.to_string(), missing.to_string());
    assert_eq!(hidden.explanation(), missing.explanation());
    let hid = crate::testing::answered(hidden.clone());
    let missed = crate::testing::answered(missing.clone());
    assert_eq!(hid.status().as_u16(), 404);
    assert_eq!((hid.status(), hid.body()), (missed.status(), missed.body()));
    assert_eq!(hid.headers(), missed.headers());
    let body = String::from_utf8(hid.body().clone()).unwrap();
    assert!(!body.contains("note.read"), "{body}");
    // The core is handed the same sentence and no cause for either.
    let (hid, missed) = (FeatureRefusal::from(hidden), FeatureRefusal::from(missing));
    assert_eq!(hid.to_string(), missed.to_string());
    assert_eq!((hid.cause(), missed.cause()), (None, None));
    // A thing denied names its ability for the log, and not in its answer.
    let denied = AuthRefusal::Forbidden {
        ability: "note.edit",
    };
    assert_eq!(denied.cause(), Some("note.edit"));
    let answered = crate::testing::answered(denied);
    assert_eq!(answered.status().as_u16(), 403);
    let body = String::from_utf8(answered.body().clone()).unwrap();
    assert!(!body.contains("note.edit"), "{body}");
}
