use std::time::Duration;

use http::{HeaderMap, HeaderValue, StatusCode};
use lunarlight_crypto::SharedKey;
use lunarlight_moth::{Admission as _, App};
use lunarlight_secret::Secret;
use lunarlight_signin::{CookieKeys, IrrevocableSessions, Sessions, Started};
use lunarlight_store::Kv as _;

use super::*;
use crate::testing::{Ports, body, browser, crypto, get, getting, run};
use crate::{AdmitError, AppAuth};

/// The application of the tests that take a session by its extractors,
/// admitting each request's session by `sessions` over `ports`.
fn app(ports: &Ports, sessions: &Sessions) -> App<()> {
    let app = App::new(())
        .sessions(sessions.clone(), Arc::clone(&ports.kv), ports.clock.clone())
        .unwrap();
    routed(app)
}

/// `app`, with a page for whoever is signed in and one for anyone.
fn routed(app: App<()>) -> App<()> {
    app.get("/me", |session: Session| async move {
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

/// Sessions their cookie alone holds, lasting ten minutes.
fn irrevocable() -> IrrevocableSessions {
    let key = SharedKey::new(Secret::new(vec![3; 32])).unwrap();
    let sessions = IrrevocableSessions::new(CookieKeys::new(key).unwrap());
    sessions.lasts(Duration::from_mins(10)).unwrap()
}

/// One of them begun for `account-7`.
fn held(ports: &Ports) -> Started {
    let (sessions, sealer) = (irrevocable(), crypto());
    let begun = sessions.start(&sealer, &ports.random, &ports.clock, "account-7", None);
    run(begun).unwrap()
}

#[test]
fn a_handler_takes_a_session_its_cookie_holds_as_it_takes_one_in_a_store() {
    let ports = Ports::seeded(1);
    let clock = ports.clock.clone();
    let app = App::new(())
        .irrevocable_sessions(irrevocable(), crypto(), clock)
        .unwrap();
    let app = routed(app);
    let browser = browser(&held(&ports));
    let signed_in = (StatusCode::OK, "account-7".to_owned());
    assert_eq!(asked(&app, "/me", &browser), signed_in);
    assert_eq!(asked(&app, "/", &browser), signed_in);
    let theirs = get(&app, "/me", browser.clone());
    assert_eq!(theirs.headers()["cache-control"], "private, no-store");
    let none = HeaderMap::new();
    assert_eq!(asked(&app, "/me", &none).0, StatusCode::UNAUTHORIZED);
    assert_eq!(asked(&app, "/", &none).1, "anyone");
    ports.later(600);
    assert_eq!(asked(&app, "/me", &browser).0, StatusCode::UNAUTHORIZED);
    assert_eq!(asked(&app, "/", &browser).1, "anyone");
    assert_eq!(run(ports.kv.list(&[])).unwrap(), [], "no store was asked");
}

#[test]
fn an_application_admits_sessions_one_way_and_refuses_a_second() {
    let ports = Ports::seeded(1);
    let (kv, clock) = (Arc::clone(&ports.kv), ports.clock.clone());
    let first = App::new(()).irrevocable_sessions(irrevocable(), crypto(), clock.clone());
    let again = first
        .unwrap()
        .sessions(Sessions::new(), Arc::clone(&kv), clock.clone());
    assert_eq!(again.err(), Some(AdmitError::Sessions));
    let first = App::new(()).sessions(Sessions::new(), Arc::clone(&kv), clock.clone());
    let again = first
        .unwrap()
        .irrevocable_sessions(irrevocable(), crypto(), clock.clone());
    assert_eq!(again.err(), Some(AdmitError::Sessions));
    let first = App::new(()).sessions(Sessions::new(), Arc::clone(&kv), clock.clone());
    let again = first.unwrap().sessions(Sessions::new(), kv, clock);
    assert_eq!(again.err(), Some(AdmitError::Sessions));
    let error = AdmitError::Sessions;
    assert_eq!(error.to_string(), "the application admits sessions already");
}
