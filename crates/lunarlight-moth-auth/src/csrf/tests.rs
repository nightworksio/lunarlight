use std::sync::Arc;

use http::{Request, StatusCode};
use lunarlight_moth::App;

use super::*;
use crate::AppAuth;
use crate::Sessions;
use crate::testing::{Ports, carrying, headers, run};

fn csrf() -> Csrf {
    Csrf::new(["https://notes.example", "https://admin.notes.example:8443"]).unwrap()
}

fn session(ports: &Ports) -> Session {
    run(Sessions::new().start(
        &ports.kv,
        &ports.random,
        &ports.clock,
        &HeaderMap::new(),
        "a",
    ))
    .unwrap()
    .session()
    .clone()
}

fn checked(
    pairs: &[(&str, &str)],
    body: &[u8],
    session: Option<&Session>,
) -> Result<(), AuthRefusal> {
    csrf().check(&Method::POST, &headers(pairs), body, session)
}

#[test]
fn a_safe_method_changes_nothing_and_is_let_through_from_anywhere() {
    let ports = Ports::seeded(1);
    let session = session(&ports);
    let cross = headers(&[
        ("sec-fetch-site", "cross-site"),
        ("origin", "https://evil.example"),
    ]);
    for method in [Method::GET, Method::HEAD, Method::OPTIONS, Method::TRACE] {
        assert_eq!(
            csrf().check(&method, &cross, b"", Some(&session)),
            Ok(()),
            "{method}"
        );
    }
    for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
        assert_eq!(
            csrf().check(&method, &cross, b"", Some(&session)),
            Err(AuthRefusal::CrossOrigin),
            "{method}"
        );
    }
}

#[test]
fn a_browser_that_says_the_request_is_its_pages_own_is_believed() {
    let ports = Ports::seeded(1);
    let session = session(&ports);
    for site in ["same-origin", "none"] {
        assert_eq!(
            checked(&[("sec-fetch-site", site)], b"", Some(&session)),
            Ok(()),
            "{site}"
        );
    }
}

#[test]
fn a_cross_site_post_is_refused() {
    let ports = Ports::seeded(1);
    let session = session(&ports);
    for site in ["cross-site", "same-site", "something-new"] {
        assert_eq!(
            checked(&[("sec-fetch-site", site)], b"", Some(&session)),
            Err(AuthRefusal::CrossOrigin),
            "{site}"
        );
        assert_eq!(
            checked(
                &[("sec-fetch-site", site), ("origin", "https://evil.example")],
                b"",
                None
            ),
            Err(AuthRefusal::CrossOrigin),
            "{site}, with no session as well"
        );
    }
    // Even with the session's own token: a page of another site that
    // learnt it is still another site.
    let token = session.csrf().expose().to_owned();
    assert_eq!(
        checked(
            &[
                ("sec-fetch-site", "cross-site"),
                ("x-csrf-token", token.as_str())
            ],
            b"",
            Some(&session)
        ),
        Err(AuthRefusal::CrossOrigin)
    );
}

#[test]
fn another_of_the_applications_own_origins_is_its_own() {
    let ports = Ports::seeded(1);
    let session = session(&ports);
    let from_admin = [
        ("sec-fetch-site", "same-site"),
        ("origin", "https://admin.notes.example:8443"),
    ];
    assert_eq!(checked(&from_admin, b"", Some(&session)), Ok(()));
    // An origin is compared as a browser writes one, whatever its case.
    assert_eq!(
        checked(&[("origin", "HTTPS://Notes.Example")], b"", Some(&session)),
        Ok(())
    );
    assert_eq!(
        checked(
            &[("origin", "https://notes.example:443")],
            b"",
            Some(&session)
        ),
        Ok(())
    );
}

#[test]
fn an_origin_of_another_site_or_none_is_refused() {
    let ports = Ports::seeded(1);
    let session = session(&ports);
    for origin in [
        "https://evil.example",
        "http://notes.example",
        "https://notes.example:8443",
        "https://notes.example.evil.example",
        "null",
        "",
    ] {
        assert_eq!(
            checked(&[("origin", origin)], b"", Some(&session)),
            Err(AuthRefusal::CrossOrigin),
            "{origin}"
        );
    }
    let twice = [
        ("origin", "https://notes.example"),
        ("origin", "https://notes.example"),
    ];
    assert_eq!(
        checked(&twice, b"", Some(&session)),
        Err(AuthRefusal::CrossOrigin)
    );
    let mut unreadable = HeaderMap::new();
    unreadable.insert(
        ORIGIN,
        http::HeaderValue::from_bytes(b"https://n\xffotes.example").unwrap(),
    );
    assert_eq!(
        csrf().check(&Method::POST, &unreadable, b"", Some(&session)),
        Err(AuthRefusal::CrossOrigin)
    );
    let site_twice = [
        ("sec-fetch-site", "same-origin"),
        ("sec-fetch-site", "same-origin"),
    ];
    assert_eq!(
        checked(&site_twice, b"", Some(&session)),
        Err(AuthRefusal::CrossOrigin)
    );
}

#[test]
fn a_request_that_says_nothing_of_where_it_is_from_carries_its_sessions_token() {
    let ports = Ports::seeded(1);
    let session = session(&ports);
    let token = session.csrf().expose().to_owned();
    assert_eq!(
        checked(&[("x-csrf-token", token.as_str())], b"", Some(&session)),
        Ok(())
    );
    let form = [(
        "content-type",
        "application/x-www-form-urlencoded; charset=UTF-8",
    )];
    let body = format!("title=Buy+milk&_csrf={token}&done=");
    assert_eq!(checked(&form, body.as_bytes(), Some(&session)), Ok(()));
    let escaped = format!("%5Fcsrf={token}");
    assert_eq!(checked(&form, escaped.as_bytes(), Some(&session)), Ok(()));
    // Missing, wrong, given twice, or in a body that is no form.
    let refused = |pairs: &[(&str, &str)], body: &str| {
        assert_eq!(
            checked(pairs, body.as_bytes(), Some(&session)),
            Err(AuthRefusal::CsrfToken),
            "{body}"
        );
    };
    refused(&[], "");
    refused(&[("x-csrf-token", "guessed")], "");
    refused(
        &[
            ("x-csrf-token", token.as_str()),
            ("x-csrf-token", token.as_str()),
        ],
        "",
    );
    refused(&form, "title=Buy+milk");
    refused(&form, &format!("_csrf={token}x"));
    refused(&form, &format!("_csrf={token}&_csrf={token}"));
    refused(&form, &format!("_csrf={token}&%ff=1"));
    refused(&form, &format!("_csrf={token}%"));
    refused(
        &[("content-type", "application/json")],
        &format!("_csrf={token}"),
    );
    refused(&[], &format!("_csrf={token}"));
    assert_eq!(
        checked(&form, &[0xff], Some(&session)),
        Err(AuthRefusal::CsrfToken),
        "a body that is no text"
    );
    // The header is read before the form, and the form not where the
    // header is there.
    let both = [form[0], ("x-csrf-token", "guessed")];
    refused(&both, &format!("_csrf={token}"));
}

#[test]
fn a_request_with_no_session_carries_nothing_another_site_could_use() {
    assert_eq!(checked(&[], b"", None), Ok(()));
}

#[test]
fn the_token_is_read_where_the_application_says() {
    let ports = Ports::seeded(1);
    let session = session(&ports);
    let token = session.csrf().expose().to_owned();
    let csrf = csrf().field("authenticity").header("X-Token").unwrap();
    let form = headers(&[("content-type", "application/x-www-form-urlencoded")]);
    let body = format!("authenticity={token}");
    assert_eq!(
        csrf.check(&Method::POST, &form, body.as_bytes(), Some(&session)),
        Ok(())
    );
    let header = headers(&[("x-token", token.as_str())]);
    assert_eq!(
        csrf.check(&Method::POST, &header, b"", Some(&session)),
        Ok(())
    );
    assert_eq!(
        csrf.clone().header("no good"),
        Err(AuthRefusal::Setting {
            what: "synchronizer token's header"
        })
    );
}

#[test]
fn a_trusted_origin_is_an_origin_a_browser_names() {
    assert_eq!(
        Csrf::new(["notes.example"]),
        Err(AuthRefusal::Setting {
            what: "trusted origin"
        })
    );
    assert_eq!(
        Csrf::new(["ftp://notes.example"]),
        Err(AuthRefusal::Setting {
            what: "trusted origin"
        })
    );
    // A path is no part of an origin.
    let csrf = Csrf::new(["https://notes.example/app/"]).unwrap();
    assert_eq!(
        csrf.check(
            &Method::POST,
            &headers(&[("origin", "https://notes.example")]),
            b"",
            None
        ),
        Ok(())
    );
}

/// The application of the tests that check by the extractor.
struct Context {
    csrf: Csrf,
}

impl Holds<Csrf> for Context {
    fn part(&self) -> Csrf {
        self.csrf.clone()
    }
}

#[test]
fn a_handler_that_changes_something_takes_same_origin_first() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let none = HeaderMap::new();
    let started = run(sessions.start(&ports.kv, &ports.random, &ports.clock, &none, "a")).unwrap();
    let app = App::new(Context { csrf: csrf() })
        .sessions(sessions.clone(), Arc::clone(&ports.kv), ports.clock.clone())
        .post("/notes", |_: SameOrigin, session: Session| async move {
            (StatusCode::CREATED, session.subject().to_owned())
        })
        .unwrap();
    let posted = |pairs: &[(&str, &str)]| {
        let mut request = Request::post("https://notes.example/notes")
            .body(Vec::<u8>::new())
            .unwrap();
        let mut sent = carrying(started.cookie());
        for (name, value) in pairs {
            sent.append(
                http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                http::HeaderValue::from_str(value).unwrap(),
            );
        }
        *request.headers_mut() = sent;
        run(app.answer(request)).status()
    };
    assert_eq!(
        posted(&[("sec-fetch-site", "same-origin")]),
        StatusCode::CREATED
    );
    assert_eq!(
        posted(&[("sec-fetch-site", "cross-site")]),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        posted(&[]),
        StatusCode::FORBIDDEN,
        "no token, and nothing said"
    );
    let token = started.session().csrf().expose().to_owned();
    assert_eq!(
        posted(&[("x-csrf-token", token.as_str())]),
        StatusCode::CREATED
    );
}

#[test]
fn a_session_that_was_refused_carries_no_token_to_check() {
    let ports = Ports::seeded(1);
    let app = App::new(Context { csrf: csrf() })
        .sessions(Sessions::new(), Arc::clone(&ports.kv), ports.clock.clone())
        .post("/sign-out", |_: SameOrigin| async {})
        .unwrap();
    let mut request = Request::post("https://notes.example/sign-out")
        .body(Vec::<u8>::new())
        .unwrap();
    *request.headers_mut() = headers(&[("cookie", "__Host-session=gone")]);
    assert_eq!(run(app.answer(request)).status(), StatusCode::NO_CONTENT);
}
