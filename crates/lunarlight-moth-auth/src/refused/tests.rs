use std::time::Duration;

use http::HeaderMap;
use lunarlight_moth::{App, Response};
use lunarlight_signin::Unusable;
use lunarlight_store::FailedKind;
use lunarlight_token::Kind;

use super::*;
use crate::testing::{body, get};

/// A refusal of each shape: of a bearer token, of a wait, with a reason
/// for the log, and with none.
fn each() -> [SignInRefusal; 13] {
    [
        SignInRefusal::Scope {
            needs: &["notes:write"],
        },
        SignInRefusal::AccessKey {
            reason: lunarlight_signin::KeyFault::Unknown,
        },
        SignInRefusal::SecondFactor,
        SignInRefusal::NoBearer {
            needs: &["notes:write"],
        },
        SignInRefusal::Unread,
        SignInRefusal::Bearer {
            reason: Kind::Expired,
        },
        SignInRefusal::NoSession,
        SignInRefusal::Throttled {
            wait: Some(Duration::from_millis(30_001)),
        },
        SignInRefusal::Throttled { wait: None },
        SignInRefusal::Link {
            reason: Unusable::Refused(Kind::AlreadyUsed),
        },
        SignInRefusal::Forbidden {
            ability: "note.edit",
        },
        SignInRefusal::Store {
            failed: FailedKind::Unavailable,
        },
        SignInRefusal::Setting {
            what: "session's cookie",
        },
    ]
}

/// What an application whose one route is refused as `refusal` answers.
fn answered(refusal: SignInRefusal) -> Response {
    let refused = move || {
        let refusal = refusal.clone();
        async move {
            Err::<(), SignInRefusal>(refusal)?;
            Ok::<(), AuthRefusal>(())
        }
    };
    let app = App::new(()).get("/", refused).unwrap();
    get(&app, "/", HeaderMap::new())
}

/// The text of the header `name` of `headers`, where it is there.
fn header(headers: &HeaderMap, name: http::HeaderName) -> Option<String> {
    let value = headers.get(name)?;
    Some(value.to_str().unwrap().to_owned())
}

#[test]
fn a_refusal_of_the_engine_is_answered_as_a_problem_with_its_status_and_headers() {
    for refusal in each() {
        let kind = refusal.kind();
        let response = answered(refusal.clone());
        assert_eq!(response.status(), refusal.status(), "{kind}");
        let headers = response.headers();
        assert_eq!(
            header(headers, http::header::CONTENT_TYPE).as_deref(),
            Some("application/problem+json")
        );
        assert_eq!(
            header(headers, WWW_AUTHENTICATE).as_deref(),
            refusal.challenge().as_deref(),
            "{kind}"
        );
        assert_eq!(
            header(headers, RETRY_AFTER),
            refusal.retry_after().map(|seconds| seconds.to_string()),
            "{kind}"
        );
        let document = body(&response);
        assert!(
            document.starts_with(r#"{"type":"about:blank","#),
            "{document}"
        );
        // Each is told by its id, but for a setting of the application's own.
        let named = if kind == "state" { "other_state" } else { kind };
        let id = format!(r#""detail":{{"id":"signin.refused.{named}","arguments":{{}}}}"#);
        assert_eq!(document.contains(&id), kind != "setting", "{document}");
        let written = format!(r#","kind":"{kind}""#);
        assert!(document.contains(&written), "{document}");
    }
}

#[test]
fn the_reason_of_a_refusal_is_the_log_s_and_no_part_of_its_answer() {
    let link = |reason| answered(SignInRefusal::Link { reason });
    let used = link(Unusable::Refused(Kind::AlreadyUsed));
    let nobody = link(Unusable::Nobody);
    assert_eq!(used.status(), nobody.status());
    assert_eq!(used.headers(), nobody.headers());
    assert_eq!(body(&used), body(&nobody));
    assert!(!body(&used).contains("already_used"), "{}", body(&used));
    let denied = answered(SignInRefusal::Forbidden {
        ability: "note.edit",
    });
    assert!(!body(&denied).contains("note.edit"), "{}", body(&denied));
}

#[test]
fn a_thing_hidden_is_answered_as_a_thing_that_is_not_there() {
    let hidden = SignInRefusal::NotFound {
        hidden: Some("note.read"),
    };
    let hid = answered(hidden.clone());
    let missed = answered(SignInRefusal::NotFound { hidden: None });
    assert_eq!(hid.status().as_u16(), 404);
    assert_eq!((hid.status(), hid.body()), (missed.status(), missed.body()));
    assert_eq!(hid.headers(), missed.headers());
    // The core is handed no cause for it either.
    assert_eq!(FeatureRefusal::from(AuthRefusal(hidden)).cause(), None);
}

#[test]
fn a_refusal_is_handed_to_the_core_whole_and_kept_for_an_application_s_codes() {
    for refusal in each() {
        let refusal = AuthRefusal::from(refusal);
        let refused = FeatureRefusal::from(refusal.clone());
        assert_eq!(refused.kind(), refusal.kind());
        assert_eq!(refused.status(), refusal.status());
        assert_eq!(refused.cause(), refusal.cause());
        assert_eq!(refused.to_string(), refusal.to_string());
        assert_eq!(refused.explanation(), refusal.explanation());
        assert_eq!(refused.refused::<AuthRefusal>(), Some(&refusal));
        assert_eq!(Refusal::from(refusal), Refusal::from(refused));
    }
}

#[test]
fn a_refusal_shows_what_the_engine_s_shows() {
    let engine = SignInRefusal::Bearer {
        reason: Kind::Expired,
    };
    let refusal = AuthRefusal(engine.clone());
    assert_eq!(refusal.to_string(), engine.to_string());
    assert_eq!(format!("{refusal:?}"), format!("{engine:?}"));
    assert_eq!(refusal.into_inner(), engine);
}
