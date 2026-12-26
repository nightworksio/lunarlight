use std::sync::Arc;
use std::time::Duration;

use http::{Request, StatusCode};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_moth::{Health, Response, Runs};
use lunarlight_testkit::FakeRandom;
use lunarlight_token::{Keys, Mint, Signing};

use super::*;
use crate::testing::{Ports, carrying, key, run};
use crate::{Bearer, MaybeSession, Session};

fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(9))
}

/// Bearer tokens made for `purpose` under the test's key.
fn bearers(purpose: &str) -> Bearers {
    Bearers::new(Keys::new().hmac("api-1", key()).unwrap(), purpose)
}

/// A token for `api`, of `account-7`, lasting an hour.
fn minted(ports: &Ports) -> String {
    let signing = Signing::hmac("api-1", key()).unwrap();
    let mint = Mint::new("api", Duration::from_secs(3600)).subject("account-7");
    let minted = run(signing.mint(&crypto(), &ports.random, &ports.clock, &mint)).unwrap();
    minted.token().expose().to_owned()
}

/// What `app` answers a `GET` of `path` with `headers`.
fn get(app: &App<()>, path: &str, headers: http::HeaderMap) -> Response {
    let mut request = Request::get(format!("https://notes.example{path}"))
        .body(Vec::<u8>::new())
        .unwrap();
    *request.headers_mut() = headers;
    run(app.answer(request))
}

fn bearing(token: &str) -> http::HeaderMap {
    let mut headers = http::HeaderMap::new();
    let value = http::HeaderValue::from_str(&format!("Bearer {token}")).unwrap();
    headers.insert(http::header::AUTHORIZATION, value);
    headers
}

#[test]
fn an_application_admits_bearer_tokens_and_sessions_side_by_side() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = run(sessions.start(
        &*ports.kv,
        &ports.random,
        &ports.clock,
        &http::HeaderMap::new(),
        "account-8",
    ))
    .unwrap();
    let app = App::new(())
        .bearers(
            bearers("api"),
            crypto(),
            ports.clock.clone(),
            Sessions::new(),
            Arc::clone(&ports.kv),
        )
        .sessions(sessions, Arc::clone(&ports.kv), ports.clock.clone())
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
    let token = minted(&ports);
    let api = get(&app, "/api", bearing(&token));
    assert_eq!(
        (api.status(), api.body().as_slice()),
        (StatusCode::OK, &b"account-7"[..])
    );
    let page = get(&app, "/page", carrying(started.cookie()));
    assert_eq!(page.body(), b"account-8");
    let me = get(&app, "/me", carrying(started.cookie()));
    assert_eq!(me.body(), b"account-8");
    let anyone = get(&app, "/page", http::HeaderMap::new());
    assert_eq!(anyone.body(), b"anyone");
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
        .get("/api", route)
        .unwrap();
    let plain = App::new(())
        .bearers_outliving_resets(bearers("api"), crypto(), ports.clock.clone())
        .get("/api", route)
        .unwrap();
    let token = minted(&ports);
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
        document.ends_with(r#","kind":"bearer_ended"}"#),
        "{document}"
    );
    // An application whose tokens outlive a reset takes it still.
    assert_eq!(
        get(&plain, "/api", bearing(&token)).status(),
        StatusCode::OK
    );
    // One issued after the ending is taken.
    ports.later(1);
    let fresh = minted(&ports);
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
    let none = get(&held, "/api", http::HeaderMap::new());
    assert_eq!(none.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(none.headers()[http::header::WWW_AUTHENTICATE], "Bearer");
    // That read no store, whose failure is still to come; nor does an
    // application whose tokens outlive a reset, whatever it is sent.
    assert_eq!(
        get(&plain, "/api", bearing(&token)).status(),
        StatusCode::OK
    );
    assert!(run(ports.kv.get(&["auth".to_owned()])).is_err());
}

#[test]
fn bearer_tokens_admitted_again_are_admitted_as_the_last_call_says() {
    let ports = Ports::seeded(1);
    let app = App::new(())
        .bearers(
            bearers("magic-link"),
            crypto(),
            ports.clock.clone(),
            Sessions::new(),
            Arc::clone(&ports.kv),
        )
        .bearers(
            bearers("api"),
            crypto(),
            ports.clock.clone(),
            Sessions::new(),
            Arc::clone(&ports.kv),
        )
        .get("/api", |_: Bearer| async {})
        .unwrap();
    let token = minted(&ports);
    assert_eq!(
        get(&app, "/api", bearing(&token)).status(),
        StatusCode::NO_CONTENT
    );
}

#[test]
fn an_application_whose_routes_take_a_session_it_admits_none_of_does_not_start() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = run(sessions.start(
        &*ports.kv,
        &ports.random,
        &ports.clock,
        &http::HeaderMap::new(),
        "account-8",
    ))
    .unwrap();
    let app = App::new(())
        .bearers(
            bearers("api"),
            crypto(),
            ports.clock.clone(),
            Sessions::new(),
            Arc::clone(&ports.kv),
        )
        .get("/me", |session: Session| async move {
            session.subject().to_owned()
        })
        .unwrap()
        .get("/page", |MaybeSession(session): MaybeSession| async move {
            session.is_some().to_string()
        })
        .unwrap();
    let me = get(&app, "/me", carrying(started.cookie()));
    assert_eq!(me.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let page = get(&app, "/page", carrying(started.cookie()));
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
        .doctor::<Bearer>("/doctor", &health)
        .unwrap();
    let token = minted(&ports);
    let report = get(&app, "/doctor", bearing(&token));
    assert_eq!(report.status(), StatusCode::OK);
    assert!(String::from_utf8_lossy(report.body()).contains("notes doctor"));
    let refused = get(&app, "/doctor", http::HeaderMap::new());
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
