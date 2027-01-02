use std::sync::Arc;

use http::{HeaderMap, StatusCode};
use lunarlight_moth::{Health, Runs};

use super::*;
use crate::testing::{Ports, bearers, bearing, browser, crypto, get, run};
use crate::{Bearer, MaybeSession, Session};

#[cfg(feature = "oauth")]
mod irrevocable;
mod second_factor;
#[cfg(feature = "schedule")]
mod sweeping;

#[test]
fn an_application_admits_bearer_tokens_and_sessions_side_by_side() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = ports.started(&sessions, "account-8");
    let app = App::new(())
        .bearers(
            bearers("api"),
            crypto(),
            ports.clock.clone(),
            Sessions::new(),
            Arc::clone(&ports.kv),
        )
        .unwrap()
        .sessions(sessions, Arc::clone(&ports.kv), ports.clock.clone())
        .unwrap()
        .get("/api", |bearer: Bearer| async move {
            bearer.subject().unwrap_or_default().to_owned()
        })
        .unwrap()
        .get("/page", |MaybeSession(session): MaybeSession| async move {
            session.map_or_else(|| "anyone".to_owned(), |s| s.subject().to_owned())
        })
        .unwrap()
        .get("/me", |session: Session| async move {
            session.subject().to_owned()
        })
        .unwrap();
    let token = ports.authorized("api-1");
    let api = get(&app, "/api", bearing(&token));
    assert_eq!(
        (api.status(), api.body().as_slice()),
        (StatusCode::OK, &b"account-7"[..])
    );
    let page = get(&app, "/page", browser(&started));
    assert_eq!(page.body(), b"account-8");
    let me = get(&app, "/me", browser(&started));
    assert_eq!(me.body(), b"account-8");
    let anyone = get(&app, "/page", HeaderMap::new());
    assert_eq!(anyone.body(), b"anyone");
    // What each is answered is kept by no cache, and what anyone is, is
    // the page's to say.
    for answer in [&api, &page, &me] {
        assert_eq!(answer.headers()["cache-control"], "private, no-store");
    }
    assert!(!anyone.headers().contains_key("cache-control"));
    let refused = get(&app, "/api", bearing("no-token"));
    assert!(!refused.headers().contains_key("cache-control"));
    // A bearer token opens no route that takes a session.
    let crossed = get(&app, "/me", bearing(&token));
    assert_eq!(crossed.status(), StatusCode::UNAUTHORIZED);
    assert!(run(app.start(Runs::nothing())).is_ok());
}

#[test]
fn bearer_tokens_held_to_sessions_are_ended_with_their_subject_s() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let route = |bearer: Bearer| async move { bearer.subject().unwrap_or_default().to_owned() };
    let held = App::new(())
        .bearers(
            bearers("api"),
            crypto(),
            ports.clock.clone(),
            sessions.clone(),
            Arc::clone(&ports.kv),
        )
        .unwrap()
        .get("/api", route)
        .unwrap();
    let plain = App::new(())
        .bearers_outliving_resets(bearers("api"), crypto(), ports.clock.clone())
        .unwrap()
        .get("/api", route)
        .unwrap();
    let token = ports.authorized("api-1");
    assert_eq!(get(&held, "/api", bearing(&token)).status(), StatusCode::OK);
    run(sessions.end_all(&*ports.kv, &ports.clock, "account-7")).unwrap();
    let ended = get(&held, "/api", bearing(&token));
    assert_eq!(ended.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        ended.headers()[http::header::WWW_AUTHENTICATE],
        "Bearer error=\"invalid_token\""
    );
    let document = String::from_utf8_lossy(ended.body()).into_owned();
    assert!(
        document.contains(r#","kind":"bearer_ended","message":{"#),
        "{document}"
    );
    // An application whose tokens outlive a reset takes it still.
    assert_eq!(
        get(&plain, "/api", bearing(&token)).status(),
        StatusCode::OK
    );
    // One issued after the ending is taken.
    ports.later(1);
    let fresh = ports.authorized("api-1");
    let admitted = get(&held, "/api", bearing(&fresh));
    assert_eq!(
        (admitted.status(), admitted.body().as_slice()),
        (StatusCode::OK, &b"account-7"[..])
    );
    // A store that does not answer admits no token it was to be asked of,
    // and a request with no token is asked for one without it.
    ports
        .kv
        .fail_next(lunarlight_store::StoreError::unavailable("down"));
    let unanswered = get(&held, "/api", bearing(&fresh));
    assert_eq!(unanswered.status(), StatusCode::SERVICE_UNAVAILABLE);
    ports
        .kv
        .fail_next(lunarlight_store::StoreError::unavailable("down"));
    let none = get(&held, "/api", HeaderMap::new());
    assert_eq!(none.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(none.headers()[http::header::WWW_AUTHENTICATE], "Bearer");
    // That read no store, whose failure is still to come; nor does an
    // application whose tokens outlive a reset, whatever it is sent.
    assert_eq!(
        get(&plain, "/api", bearing(&token)).status(),
        StatusCode::OK
    );
    let still = run(ports.kv.get(&["auth".to_owned()]));
    assert_eq!(still.unwrap_err().kind(), "unavailable");
}

#[test]
fn bearer_tokens_admitted_again_are_refused() {
    let ports = Ports::seeded(1);
    let held = || {
        App::new(()).bearers(
            bearers("magic-link"),
            crypto(),
            ports.clock.clone(),
            Sessions::new(),
            Arc::clone(&ports.kv),
        )
    };
    let again = held().unwrap().bearers(
        bearers("api"),
        crypto(),
        ports.clock.clone(),
        Sessions::new(),
        Arc::clone(&ports.kv),
    );
    assert_eq!(again.err(), Some(AdmitError::Bearers));
    let outliving =
        held()
            .unwrap()
            .bearers_outliving_resets(bearers("api"), crypto(), ports.clock.clone());
    assert_eq!(outliving.err(), Some(AdmitError::Bearers));
    let first =
        App::new(()).bearers_outliving_resets(bearers("api"), crypto(), ports.clock.clone());
    let again = first.unwrap().bearers(
        bearers("api"),
        crypto(),
        ports.clock.clone(),
        Sessions::new(),
        Arc::clone(&ports.kv),
    );
    assert_eq!(again.err(), Some(AdmitError::Bearers));
    let error = AdmitError::Bearers;
    assert_eq!(
        error.to_string(),
        "the application admits bearer tokens already"
    );
    let sessions =
        held()
            .unwrap()
            .sessions(Sessions::new(), Arc::clone(&ports.kv), ports.clock.clone());
    assert!(sessions.is_ok(), "a session is no bearer token");
}

#[test]
fn an_application_whose_routes_take_a_session_it_admits_none_of_does_not_start() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = ports.started(&sessions, "account-8");
    let app = App::new(())
        .bearers(
            bearers("api"),
            crypto(),
            ports.clock.clone(),
            Sessions::new(),
            Arc::clone(&ports.kv),
        )
        .unwrap()
        .get("/me", |session: Session| async move {
            session.subject().to_owned()
        })
        .unwrap()
        .get("/page", |MaybeSession(session): MaybeSession| async move {
            session.is_some().to_string()
        })
        .unwrap();
    let me = get(&app, "/me", browser(&started));
    assert_eq!(me.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let page = get(&app, "/page", browser(&started));
    assert_eq!(
        (page.status(), page.body().as_slice()),
        (StatusCode::OK, &b"false"[..])
    );
    let refused = run(app.start(Runs::nothing())).unwrap_err();
    assert_eq!(refused.kind(), "unwired");
    assert_eq!(
        refused.to_string(),
        "the application lacks what its routes take: \
         GET /me takes a session, which `AppAuth::sessions` gives; \
         GET /page takes a session, which `AppAuth::sessions` gives"
    );
}

#[test]
fn the_doctor_s_report_is_answered_past_a_bearer_token() {
    let ports = Ports::seeded(1);
    let health = Health::new("notes doctor");
    let app = App::new(())
        .bearers(
            bearers("api"),
            crypto(),
            ports.clock.clone(),
            Sessions::new(),
            Arc::clone(&ports.kv),
        )
        .unwrap()
        .doctor::<Bearer>("/doctor", &health)
        .unwrap();
    let token = ports.authorized("api-1");
    let report = get(&app, "/doctor", bearing(&token));
    assert_eq!(report.status(), StatusCode::OK);
    assert!(String::from_utf8_lossy(report.body()).contains("notes doctor"));
    let refused = get(&app, "/doctor", HeaderMap::new());
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(refused.headers()[http::header::WWW_AUTHENTICATE], "Bearer");
    assert!(run(app.start(Runs::nothing())).is_ok());
    let unwired = App::new(()).doctor::<Bearer>("/doctor", &health).unwrap();
    let faulted = get(&unwired, "/doctor", bearing(&token));
    assert_eq!(faulted.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        run(unwired.start(Runs::nothing())).unwrap_err().to_string(),
        "the application lacks what its routes take: \
         GET /doctor takes a bearer token, which `AppAuth::bearers` gives"
    );
}

#[test]
fn an_application_that_names_its_audience_takes_no_token_made_for_nobody() {
    let ports = Ports::seeded(1);
    let token = ports.authorized("api-1");
    let status = |bearers: Bearers| {
        let app = App::new(())
            .bearers_outliving_resets(bearers, crypto(), ports.clock.clone())
            .unwrap()
            .get("/api", |_: Bearer| async {})
            .unwrap();
        get(&app, "/api", bearing(&token)).status()
    };
    assert_eq!(status(bearers("api")), StatusCode::NO_CONTENT);
    let ours = bearers("api").audience("https://notes.example").unwrap();
    assert_eq!(status(ours), StatusCode::UNAUTHORIZED);
}
