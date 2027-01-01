use std::sync::Mutex;

use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use lunarlight_log::Line;
use lunarlight_moth::{App, BodyStream};
use lunarlight_signin::Sessions;

use super::*;
use crate::testing::{Ports, browser, run};
use crate::{AppAuth, MaybeSession};

/// The application of the tests, which holds the check of its pages.
struct Context {
    csrf: Csrf,
}

impl Holds<Csrf> for Context {
    fn part(&self) -> Csrf {
        self.csrf.clone()
    }
}

/// An application that admits sessions kept in the store of `ports`, whose
/// two routes each change something: one takes a session as well.
fn app(ports: &Ports) -> App<Context> {
    let csrf = Csrf::new(["https://notes.example"]).unwrap();
    App::new(Context { csrf })
        .sessions(Sessions::new(), Arc::clone(&ports.kv), ports.clock.clone())
        .unwrap()
        .post("/notes", |_: SameOrigin, session: Session| async move {
            (StatusCode::CREATED, session.subject().to_owned())
        })
        .unwrap()
        .post("/sign-out", |_: SameOrigin| async {})
        .unwrap()
}

/// The status `app` answers a `POST` of `path` with, sent with `headers`
/// and with `pairs` beside them.
fn posted(
    app: &App<Context>,
    path: &str,
    headers: HeaderMap,
    pairs: &[(&'static str, &str)],
) -> StatusCode {
    let mut request = http::Request::post(format!("https://notes.example{path}"))
        .body(Vec::<u8>::new())
        .unwrap();
    *request.headers_mut() = headers;
    for (name, value) in pairs {
        let value = HeaderValue::from_str(value).unwrap();
        request
            .headers_mut()
            .append(HeaderName::from_static(name), value);
    }
    run(app.answer(request)).status()
}

#[test]
fn a_handler_that_changes_something_takes_same_origin_first() {
    let ports = Ports::seeded(1);
    let app = app(&ports);
    let started = ports.started(&Sessions::new(), "a");
    let noted = |pairs: &[(&'static str, &str)]| posted(&app, "/notes", browser(&started), pairs);
    assert_eq!(
        noted(&[("sec-fetch-site", "same-origin")]),
        StatusCode::CREATED
    );
    assert_eq!(
        noted(&[("sec-fetch-site", "cross-site")]),
        StatusCode::FORBIDDEN
    );
    assert_eq!(noted(&[]), StatusCode::FORBIDDEN, "nothing is said");
    let token = started.session().csrf().expose();
    assert_eq!(noted(&[("x-csrf-token", token)]), StatusCode::CREATED);
}

#[test]
fn a_route_that_takes_no_session_is_held_to_the_one_its_request_carries() {
    let ports = Ports::seeded(1);
    let app = app(&ports);
    let started = ports.started(&Sessions::new(), "a");
    let signed_out = |pairs: &[_]| posted(&app, "/sign-out", browser(&started), pairs);
    assert_eq!(signed_out(&[]), StatusCode::FORBIDDEN, "no token is sent");
    let token = started.session().csrf().expose();
    let sent = [("x-csrf-token", token)];
    assert_eq!(signed_out(&sent), StatusCode::NO_CONTENT);
}

#[test]
fn a_session_that_was_refused_carries_no_token_to_check() {
    let ports = Ports::seeded(1);
    let gone = [("cookie", "__Host-session=gone")];
    assert_eq!(
        posted(&app(&ports), "/sign-out", HeaderMap::new(), &gone),
        StatusCode::NO_CONTENT
    );
}

/// Hands its request to [`SameOrigin`], and does not say so.
struct Hasty;

impl<C: Holds<Csrf>> Extract<C> for Hasty {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        SameOrigin::extract(incoming, context).map(|_| Self)
    }
}

/// Hands its request to [`SameOriginHeader`], and does not say so.
struct HastyHeader;

impl<C: Holds<Csrf>> Extract<C> for HastyHeader {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        SameOriginHeader::extract(incoming, context).map(|_| Self)
    }
}

/// Hands its request to [`SameOrigin`], and says so.
struct Careful;

impl<C: Holds<Csrf>> Extract<C> for Careful {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        <SameOrigin as Extract<C>>::wiring()
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        SameOrigin::extract(incoming, context).map(|_| Self)
    }
}

#[test]
fn a_route_that_hides_that_it_takes_the_check_lets_no_change_through() {
    let ports = Ports::seeded(1);
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&lines);
    let routed = |app: App<Context>| {
        app.post("/hasty", |_: Hasty| async {})
            .unwrap()
            .get("/hasty", |_: Hasty| async {})
            .unwrap()
            .post("/hasty/head", |_: HastyHeader| async {})
            .unwrap()
            .post("/careful", |_: Careful| async {})
            .unwrap()
    };
    let app =
        routed(app(&ports)).log(move |line: &Line| kept.lock().unwrap().push(line.to_string()));
    let told = || {
        let lines = std::mem::take(&mut *lines.lock().unwrap());
        lines.iter().any(|line| line.contains(UNNAMED))
    };
    let started = ports.started(&Sessions::new(), "a");
    let token = started.session().csrf().expose();
    // The browser's own word is not enough, nor is the token, so that whoever
    // writes the extractor sees it at the first request.
    for sent in [
        &[][..],
        &[("sec-fetch-site", "same-origin")],
        &[("x-csrf-token", token)],
    ] {
        for path in ["/hasty", "/hasty/head"] {
            let hasty = posted(&app, path, browser(&started), sent);
            assert_eq!(hasty, StatusCode::FORBIDDEN, "{path} {sent:?}");
            assert!(told());
        }
    }
    let read = http::Request::get("https://notes.example/hasty")
        .body(Vec::<u8>::new())
        .unwrap();
    assert_eq!(run(app.answer(read)).status(), StatusCode::NO_CONTENT);
    assert!(!told());

    let careful = |sent: &[_]| posted(&app, "/careful", browser(&started), sent);
    assert_eq!(careful(&[]), StatusCode::FORBIDDEN);
    let sent = [("x-csrf-token", token)];
    assert_eq!(careful(&sent), StatusCode::NO_CONTENT);
    assert!(!told());

    // An application that admits no session has none to look for.
    let csrf = Csrf::new(["https://notes.example"]).unwrap();
    let bare = routed(App::new(Context { csrf }));
    let status = posted(&bare, "/hasty", HeaderMap::new(), &[]);
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[test]
fn a_page_s_client_knows_the_token_s_header_and_the_end_of_a_session_by_their_names() {
    assert_eq!(
        lunarlight_client::CSRF_HEADER,
        lunarlight_signin::CSRF_HEADER
    );
    let ended = [
        SignInRefusal::NoSession,
        SignInRefusal::SessionIdle,
        SignInRefusal::SessionExpired,
    ];
    assert_eq!(
        lunarlight_client::ENDED,
        ended.each_ref().map(SignInRefusal::kind)
    );
}

#[test]
fn a_page_s_field_is_not_looked_for_in_a_body_read_piece_by_piece() {
    let ports = Ports::seeded(1);
    let uploaded = |_: SameOrigin, _: BodyStream| async {};
    let app = app(&ports).post("/uploads", uploaded).unwrap();
    let runs = lunarlight_moth::Runs::nothing().streams();
    let refused = run(app.start(runs)).err().unwrap();
    assert_eq!(refused.kind(), "unwired");
    let said = refused.to_string();
    assert!(
        said.contains("a CSRF field, which needs it whole: take `SameOriginHeader`"),
        "{said}"
    );
}

#[test]
fn an_upload_is_let_in_by_its_head_alone() {
    let ports = Ports::seeded(1);
    let form = [("content-type", "application/x-www-form-urlencoded")];
    let app = app(&ports)
        .post("/uploads", |_: SameOriginHeader, _: BodyStream| async {})
        .unwrap()
        .post("/noted", |_: SameOrigin| async {})
        .unwrap();
    let started = ports.started(&Sessions::new(), "a");
    let token = started.session().csrf().expose();
    let sent = |path: &str, pairs: &[(&'static str, &str)], body: String| {
        let mut request = http::Request::post(path).body(body.into_bytes()).unwrap();
        *request.headers_mut() = browser(&started);
        for (name, value) in pairs {
            let value = HeaderValue::from_str(value).unwrap();
            request.headers_mut().append(*name, value);
        }
        run(app.answer(request)).status()
    };
    let field = format!("_csrf={token}");
    assert_eq!(sent("/noted", &form, field.clone()), StatusCode::NO_CONTENT);
    assert_eq!(sent("/uploads", &form, field), StatusCode::FORBIDDEN);
    for (pairs, status) in [
        (("x-csrf-token", token), StatusCode::NO_CONTENT),
        (("x-csrf-token", "another"), StatusCode::FORBIDDEN),
        (("sec-fetch-site", "same-origin"), StatusCode::NO_CONTENT),
        (("sec-fetch-site", "cross-site"), StatusCode::FORBIDDEN),
    ] {
        assert_eq!(
            sent("/uploads", &[pairs], String::new()),
            status,
            "{pairs:?}"
        );
    }
    // The application starts where its host streams.
    let runs = lunarlight_moth::Runs::nothing().streams();
    assert!(run(app.start(runs)).is_ok());
}

#[test]
fn a_route_that_changes_something_with_a_session_and_checks_nothing_never_starts() {
    let ports = Ports::seeded(1);
    let started = |app: App<Context>| run(app.start(lunarlight_moth::Runs::nothing()));
    let mine = |session: Session| async move { session.subject().to_owned() };
    let maybe = |_: MaybeSession| async {};
    let unchecked = app(&ports)
        .post("/naked", mine)
        .unwrap()
        .route(http::Method::DELETE, "/maybe", maybe)
        .unwrap()
        .get("/naked", mine)
        .unwrap();
    let refused = started(unchecked).err().unwrap();
    assert_eq!(refused.kind(), "unwired");
    let takes = "takes a check that its request was not forged, \
                 which `SameOrigin`, `SameOriginHeader` or `Unchecked` gives";
    assert_eq!(
        refused.to_string(),
        format!(
            "the application lacks what its routes take: \
             POST /naked {takes}; DELETE /maybe {takes}"
        )
    );
    let checked = app(&ports)
        .post("/header", |_: SameOriginHeader, _: Session| async {})
        .unwrap()
        .post("/unchecked", |_: Unchecked, session: Session| async move {
            session.subject().to_owned()
        })
        .unwrap();
    assert!(started(checked).is_ok());
}

#[test]
fn a_route_that_goes_without_the_check_on_purpose_is_answered_as_it_is() {
    let ports = Ports::seeded(1);
    let app = app(&ports)
        .post("/unchecked", |_: Unchecked, session: Session| async move {
            session.subject().to_owned()
        })
        .unwrap();
    let started = ports.started(&Sessions::new(), "a");
    let cross = [("sec-fetch-site", "cross-site")];
    assert_eq!(
        posted(&app, "/unchecked", browser(&started), &cross),
        StatusCode::OK
    );
    assert_eq!(format!("{Unchecked:?}"), "Unchecked");
}
