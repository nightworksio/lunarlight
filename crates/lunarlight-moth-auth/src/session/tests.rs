use std::time::Duration;

use http::{HeaderMap, HeaderValue, StatusCode};
use lunarlight_moth::{Admission as _, App};
use lunarlight_signin::Sessions;
use lunarlight_store::Kv as _;

use super::*;
use crate::AppAuth;
use crate::testing::{Ports, body, browser, get, getting, run};

/// The application of the tests that take a session by its extractors,
/// admitting each request's session by `sessions` over `ports`.
fn app(ports: &Ports, sessions: &Sessions) -> App<()> {
    App::new(())
        .sessions(sessions.clone(), Arc::clone(&ports.kv), ports.clock.clone())
        .get("/me", |session: Session| async move {
            session.subject().to_owned()
        })
        .unwrap()
        .get("/", |MaybeSession(session): MaybeSession| async move {
            session.map_or_else(
                || "anyone".to_owned(),
                |session| session.subject().to_owned(),
            )
        })
        .unwrap()
}

/// What `app` answers a `GET` of `path` with `headers`, and its status.
fn asked(app: &App<()>, path: &str, headers: &HeaderMap) -> (StatusCode, String) {
    let response = get(app, path, headers.clone());
    (response.status(), body(&response))
}

#[test]
fn a_handler_takes_the_session_a_request_was_admitted_with() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new().idle(Duration::from_mins(10));
    let app = app(&ports, &sessions);
    let browser = browser(&ports.started(&sessions, "account-7"));
    let signed_in = (StatusCode::OK, "account-7".to_owned());
    let anyone = (StatusCode::OK, "anyone".to_owned());
    assert_eq!(asked(&app, "/me", &browser), signed_in);
    assert_eq!(asked(&app, "/", &browser), signed_in);
    let none = HeaderMap::new();
    assert_eq!(asked(&app, "/me", &none).0, StatusCode::UNAUTHORIZED);
    assert_eq!(asked(&app, "/", &none), anyone);
    ports.later(600);
    assert_eq!(asked(&app, "/", &browser), anyone);
    assert_eq!(asked(&app, "/me", &browser).0, StatusCode::UNAUTHORIZED);
}

#[test]
fn a_session_past_its_lifetime_is_refused_however_much_it_is_used() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new().absolute(Duration::from_mins(15));
    let app = app(&ports, &sessions);
    let browser = browser(&ports.started(&sessions, "account-7"));
    for _ in 0..3 {
        ports.later(299);
        assert_eq!(asked(&app, "/me", &browser).0, StatusCode::OK);
    }
    ports.later(3);
    assert_eq!(asked(&app, "/me", &browser).0, StatusCode::UNAUTHORIZED);
    let kept = run(ports.kv.list(&[])).unwrap();
    assert_eq!(kept, Vec::<lunarlight_store::Pair>::new(), "ended as found");
}

#[test]
fn every_request_is_admitted_with_what_its_cookie_names() {
    let ports = Ports::seeded(1);
    let (kv, clock) = (Arc::clone(&ports.kv), ports.clock.clone());
    let admission = SessionAdmission::new(Sessions::new(), kv, clock);
    let admitted = |headers: HeaderMap| {
        let (mut head, _) = getting("/", headers).into_parts();
        run(admission.admit(&mut head));
        Session::admitted(&head.extensions)
    };
    let none = Err(AuthRefusal(SignInRefusal::NoSession));
    assert_eq!(admitted(HeaderMap::new()), none);
    let planted = HeaderValue::from_static("__Host-session=planted");
    let planted = HeaderMap::from_iter([(http::header::COOKIE, planted)]);
    assert_eq!(admitted(planted), none);
    let started = ports.started(&Sessions::new(), "account-7");
    assert_eq!(
        admitted(browser(&started)),
        Ok(Session::from(started.session().clone()))
    );
    ports
        .kv
        .fail_next(lunarlight_store::StoreError::unavailable("down"));
    assert_eq!(admitted(browser(&started)).unwrap_err().kind(), "store");
    assert_eq!(
        Session::admitted(&Extensions::new()),
        Err(AuthRefusal(SignInRefusal::Setting {
            what: "admission of sessions"
        }))
    );
}

#[test]
fn the_session_extractor_refuses_with_what_its_cookie_was_refused_for() {
    let app = App::new(())
        .get("/", |session: Session| async move {
            session.subject().to_owned()
        })
        .unwrap();
    let answer = |admitted: Option<Result<lunarlight_signin::Session, SignInRefusal>>| {
        let mut request = getting("/", HeaderMap::new());
        if let Some(admitted) = admitted {
            request.extensions_mut().insert(Admitted(admitted));
        }
        run(app.answer(request)).status()
    };
    let started = Ports::seeded(1).started(&Sessions::new(), "account-7");
    assert_eq!(answer(Some(Ok(started.session().clone()))), StatusCode::OK);
    assert_eq!(
        answer(Some(Err(SignInRefusal::NoSession))),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        answer(None),
        StatusCode::INTERNAL_SERVER_ERROR,
        "an application that admits no session"
    );
    let down = SignInRefusal::Store {
        failed: lunarlight_store::FailedKind::Unavailable,
    };
    assert_eq!(answer(Some(Err(down))), StatusCode::SERVICE_UNAVAILABLE);
}
