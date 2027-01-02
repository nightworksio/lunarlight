use lunarlight_said::Says as _;
use lunarlight_store::{FailedKind, StoreError};

use super::*;

/// What a refusal of a request means for whoever sent it.
pub(crate) const UNDONE: &str = "The request was not acted on.";

/// What a sign-in that was not taken means for the person.
pub(crate) const SIGNED_OUT: &str = "The person is not signed in.";

/// What a fault of the application's own means for whoever sent the request.
pub(crate) const FAULTED: &str = "The request was not acted on: the fault is the application's.";

/// One refusal of every kind.
pub(crate) fn every() -> Vec<SignInRefusal> {
    vec![
        SignInRefusal::NoBearer { needs: &[] },
        SignInRefusal::Unread,
        SignInRefusal::Bearer {
            reason: lunarlight_token::Kind::Expired,
        },
        SignInRefusal::BearerEnded,
        SignInRefusal::AccessKey {
            reason: crate::KeyFault::Expired,
        },
        SignInRefusal::Unmade {
            reason: crate::Unmade::Beyond,
        },
        SignInRefusal::Scope {
            needs: &["notes:read", "notes:write"],
        },
        SignInRefusal::NoSession,
        SignInRefusal::SessionIdle,
        SignInRefusal::SessionExpired,
        SignInRefusal::CrossOrigin,
        SignInRefusal::CsrfToken,
        SignInRefusal::NoFlow,
        SignInRefusal::FlowExpired,
        SignInRefusal::State,
        SignInRefusal::Callback {
            reason: lunarlight_oauth::Reason::Malformed,
        },
        SignInRefusal::Denied {
            code: Some("access_denied".to_owned()),
        },
        SignInRefusal::Exchange {
            reason: lunarlight_oauth::Reason::Refused,
            code: Some("invalid_grant".to_owned()),
        },
        SignInRefusal::Keys {
            reason: lunarlight_oauth::Reason::Busy,
            code: None,
        },
        SignInRefusal::UserInfo {
            reason: lunarlight_oauth::Reason::Malformed,
        },
        SignInRefusal::UserInfoSubject,
        SignInRefusal::Unreachable,
        SignInRefusal::NoIdToken,
        SignInRefusal::IdToken {
            refused: lunarlight_openid::TokenError::WrongNonce,
        },
        SignInRefusal::Passkey {
            reason: lunarlight_webauthn::Kind::Challenge,
        },
        SignInRefusal::Credentials,
        SignInRefusal::SecondFactor,
        SignInRefusal::NoFactor,
        SignInRefusal::NotFresh,
        SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(30)),
        },
        SignInRefusal::Unverified,
        SignInRefusal::PasswordShort,
        SignInRefusal::PasswordLong,
        SignInRefusal::Address,
        SignInRefusal::NoToken,
        SignInRefusal::TokenExpired,
        SignInRefusal::Link {
            reason: crate::Unusable::Refused(lunarlight_token::Kind::AlreadyUsed),
        },
        SignInRefusal::Accounts,
        SignInRefusal::Forbidden {
            ability: "note.edit",
        },
        SignInRefusal::NotFound {
            hidden: Some("note.read"),
        },
        SignInRefusal::Store {
            failed: FailedKind::Unavailable,
        },
        SignInRefusal::Unrandom,
        SignInRefusal::Overfull {
            what: "session's cookie",
        },
        SignInRefusal::Setting {
            what: "session's cookie",
        },
    ]
}

/// The kind, the status and the sentence of each refusal, in the order of
/// [`every`].
const EXPECTED: &[(&str, u16, &str)] = &[
    ("no_bearer", 401, "the request carries no bearer token"),
    (
        "unread_authorization",
        400,
        "the request's credentials cannot be read",
    ),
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
        "access_key",
        401,
        "the request's access key is not one the application takes",
    ),
    (
        "access_key_unmade",
        422,
        "the access key is not made as it was asked for",
    ),
    (
        "insufficient_scope",
        403,
        "the request's credential lacks a scope that is asked for",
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
    (
        "user_info",
        502,
        "the provider's user info could not be read",
    ),
    (
        "user_info_subject",
        401,
        "the provider's user info is of another person",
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
        "second_factor",
        401,
        "the code given does not hold for the account",
    ),
    (
        "no_second_factor",
        400,
        "the account has no second factor that this asks about",
    ),
    (
        "not_fresh",
        401,
        "the person signed in too long ago for what the request changes",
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
        "overfull",
        500,
        "what a cookie is to hold is longer than a browser keeps",
    ),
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
            ("access_key", "expired"),
            ("access_key_unmade", "beyond"),
            ("callback", "malformed"),
            ("exchange", "refused"),
            ("provider_keys", "busy"),
            ("user_info", "malformed"),
            ("id_token", "wrong_nonce"),
            ("passkey", "challenge"),
            ("link", "already_used"),
            ("forbidden", "note.edit"),
            ("store", "unavailable"),
            ("overfull", "session's cookie"),
            ("setting", "session's cookie"),
        ]
    );
}

#[test]
fn a_refusal_of_a_bearer_credential_alone_challenges() {
    let invalid = "Bearer error=\"invalid_token\"";
    let challenged: Vec<(&str, String)> = every()
        .iter()
        .filter_map(|refusal| Some((refusal.kind(), refusal.challenge()?.into_owned())))
        .collect();
    assert_eq!(
        challenged,
        [
            ("no_bearer", "Bearer".to_owned()),
            (
                "unread_authorization",
                "Bearer error=\"invalid_request\"".to_owned()
            ),
            ("bearer", invalid.to_owned()),
            ("bearer_ended", invalid.to_owned()),
            ("access_key", invalid.to_owned()),
            (
                "insufficient_scope",
                "Bearer error=\"insufficient_scope\", scope=\"notes:read notes:write\"".to_owned()
            ),
        ]
    );
    // Whoever sends nothing learns which scopes to ask for.
    let needs = &["notes:read", "notes:write"];
    let none = SignInRefusal::NoBearer { needs }.challenge();
    let scoped = "Bearer scope=\"notes:read notes:write\"";
    assert_eq!(none.as_deref(), Some(scoped));
    let bare = SignInRefusal::NoBearer { needs: &[] }.challenge();
    assert_eq!(bare.as_deref(), Some("Bearer"));
    // A scope no challenge can name is asked for by no route that is wired.
    let odd = SignInRefusal::Scope { needs: &["a b"] };
    assert_eq!(odd.challenge(), None);
    assert_eq!(SignInRefusal::BearerEnded.cause(), None);
}

#[test]
fn a_store_that_failed_is_named_by_its_side_and_nothing_it_said() {
    let error = StoreError::refused("no such table: secret_key_42");
    let refusal = stored(&error);
    assert_eq!(
        refusal,
        SignInRefusal::Store {
            failed: FailedKind::Refused
        }
    );
    assert!(!format!("{refusal:?}").contains("secret_key_42"));
    assert!(!refusal.to_string().contains("secret_key_42"));
}

#[test]
fn a_refusal_shows_its_kind_and_its_cause_alone() {
    let denied = SignInRefusal::Denied {
        code: Some("access_denied".to_owned()),
    };
    assert_eq!(
        format!("{denied:?}"),
        "SignInRefusal { kind: \"denied\", cause: None, .. }"
    );
    let bearer = SignInRefusal::Bearer {
        reason: lunarlight_token::Kind::Expired,
    };
    let shown = format!("{bearer:?}");
    assert!(
        shown.starts_with("SignInRefusal { kind: \"bearer\", cause: Some("),
        "{shown}"
    );
}

#[test]
fn a_code_a_provider_wrote_is_in_neither_a_refusals_sentence_nor_its_debug() {
    let coded = [
        SignInRefusal::Denied {
            code: Some("access_denied".to_owned()),
        },
        SignInRefusal::Exchange {
            reason: lunarlight_oauth::Reason::Refused,
            code: Some("incorrect_client_credentials".to_owned()),
        },
        SignInRefusal::Keys {
            reason: lunarlight_oauth::Reason::Refused,
            code: Some("access_denied".to_owned()),
        },
    ];
    for refusal in coded {
        let shown = [refusal.to_string(), format!("{refusal:?}")];
        for written in shown {
            assert!(!written.contains("access_denied"), "{written}");
            assert!(!written.contains("incorrect_client"), "{written}");
        }
    }
}

#[test]
fn a_refusal_of_a_token_endpoint_that_named_no_code_reads_as_none() {
    let refused = lunarlight_oauth::Error::from(lunarlight_oauth::Reason::Refused);
    assert_eq!(
        exchanged(&refused),
        SignInRefusal::Exchange {
            reason: lunarlight_oauth::Reason::Refused,
            code: None,
        }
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
        let refusal = SignInRefusal::Throttled { wait };
        assert_eq!(refusal.retry_after(), seconds, "{wait:?}");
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
    let mut said: Vec<[&str; 3]> = every().iter().map(SignInRefusal::explanation).collect();
    said.retain(|[what, _, todo]| !what.is_empty() && !todo.is_empty());
    assert_eq!(said.len(), every().len());
    let short = SignInRefusal::PasswordShort.explanation();
    let long = SignInRefusal::PasswordLong.explanation();
    assert_eq!(short[0], "The password chosen is too short.");
    assert_eq!(long[0], "The password chosen is too long.");
    assert_eq!(
        SignInRefusal::Credentials.explanation()[0],
        "The address and the password sign nobody in."
    );
    assert_eq!(
        SignInRefusal::NoToken.explanation()[2],
        "Ask for a new link, and follow that one."
    );
    assert_eq!(
        SignInRefusal::TokenExpired.explanation()[2],
        "Ask for a new link, and follow it sooner."
    );
}

/// Each is told in the language of its reader by its id, but for a setting,
/// whose sentence names a part of the application in English.
#[test]
fn a_refusal_is_a_message_in_its_sentence_and_its_explanation() {
    for refusal in every() {
        let kind = refusal.kind();
        let sentence = refusal.sentence().map(|said| said.said().id().to_owned());
        // `state` is a key of a catalog, and no part of an id.
        let named = if kind == "state" { "other_state" } else { kind };
        // A host that gave no random bytes is said as every crate says it.
        let expected = match kind {
            "setting" => None,
            "unrandom" => Some("said.refused.host_unrandom".to_owned()),
            _ => Some(format!("signin.refused.{named}")),
        };
        assert_eq!(sentence, expected);
        let explained = refusal.explained();
        let texts = explained.each_ref().map(Sentence::english);
        assert_eq!(texts, refusal.explanation(), "{kind}");
        let faulted = ["overfull", "setting"].contains(&kind);
        assert_eq!(texts[1] == FAULTED, faulted, "{kind}");
        assert!(texts.iter().all(|text| text.ends_with('.')), "{kind}");
        for sentence in &explained {
            assert!(sentence.said().id().starts_with("signin."), "{kind}");
        }
    }
}

#[test]
fn a_thing_hidden_says_what_a_thing_that_is_not_there_says() {
    let hidden = SignInRefusal::NotFound {
        hidden: Some("note.read"),
    };
    let missing = SignInRefusal::NotFound { hidden: None };
    assert_ne!(hidden, missing);
    assert_eq!(hidden.cause(), None);
    assert_eq!(format!("{hidden:?}"), format!("{missing:?}"));
    assert_eq!(hidden.to_string(), missing.to_string());
    assert_eq!(hidden.explanation(), missing.explanation());
    assert_eq!(hidden.status(), missing.status());
    // A thing denied names its ability for the log, and in nothing it says.
    let denied = SignInRefusal::Forbidden {
        ability: "note.edit",
    };
    assert_eq!(denied.cause(), Some("note.edit"));
    assert!(!denied.to_string().contains("note.edit"));
    assert!(!denied.explanation().concat().contains("note.edit"));
}
