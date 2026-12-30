use std::sync::Arc;
use std::time::Duration;

use http::header::{CACHE_CONTROL, WWW_AUTHENTICATE};
use http::{HeaderMap, StatusCode};
use lunarlight_moth::{App, Runs};
use lunarlight_signin::{KeyPorts, Maker, NewKey, Outbox, Policy, Ruling, Sessions};
use lunarlight_testkit::{FakeContacts, FakeNotices};

use super::*;
use crate::testing::{Ports, bearers, bearing, body, crypto, get, getting, run};
use crate::{Allowed, AppAuth, Bearer};

/// The application's access keys.
fn access_keys() -> AccessKeys {
    AccessKeys::new("acme", Sessions::new()).unwrap()
}

/// The `Authorization` of a key of `account-7`'s that has `scope`.
fn keyed(ports: &Ports, scope: &str) -> String {
    let started = ports.started(&Sessions::new(), "account-7");
    let maker = Maker::signed_in(started.session(), [scope]);
    let asked = NewKey::new("a script", Duration::from_hours(1)).scope(scope);
    let outbox = Outbox::new(FakeNotices::default(), |_| {});
    let with = KeyPorts {
        contacts: &FakeContacts::default(),
        outbox: &outbox,
        kv: &*ports.kv,
        random: &ports.random,
        clock: &ports.clock,
    };
    let made = run(access_keys().make(&with, &maker, &asked)).unwrap();
    format!("Bearer {}", made.secret().expose())
}

/// An application whose one route says whose key a request carries.
fn app(ports: &Ports) -> App<()> {
    App::new(())
        .access_keys(access_keys(), Arc::clone(&ports.kv), ports.clock.clone())
        .get("/me", |key: AccessKey| async move {
            format!("{} by {}", key.subject(), key.name())
        })
        .unwrap()
}

#[test]
fn a_handler_takes_the_access_key_a_request_was_admitted_with() {
    let ports = Ports::seeded(1);
    let app = app(&ports);
    let key = keyed(&ports, "notes:read");
    let admitted = get(&app, "/me", bearing(&key));
    assert_eq!(admitted.status(), StatusCode::OK);
    assert_eq!(body(&admitted), "account-7 by a script");
    assert_eq!(admitted.headers()[CACHE_CONTROL], "private, no-store");
    let none = get(&app, "/me", HeaderMap::new());
    assert_eq!(none.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(none.headers()[WWW_AUTHENTICATE], "Bearer");
    let bad = get(&app, "/me", bearing("Bearer acme_no"));
    assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
    let invalid = "Bearer error=\"invalid_token\"";
    assert_eq!(bad.headers()[WWW_AUTHENTICATE], invalid);
    assert!(!bad.headers().contains_key(CACHE_CONTROL));
    // Why is the log's, and no part of what is answered.
    assert!(!body(&bad).contains("mistyped"), "{}", body(&bad));
    assert!(run(app.start(Runs::nothing())).is_ok());
}

#[test]
fn a_password_reset_ends_a_key_with_the_sessions() {
    let ports = Ports::seeded(1);
    let app = app(&ports);
    let key = keyed(&ports, "notes:read");
    run(Sessions::new().end_all(&*ports.kv, &ports.clock, "account-7")).unwrap();
    let ended = get(&app, "/me", bearing(&key));
    assert_eq!(ended.status(), StatusCode::UNAUTHORIZED);
}

#[test]
fn access_keys_and_bearer_tokens_are_admitted_side_by_side() {
    let ports = Ports::seeded(1);
    let (clock, kv) = (ports.clock.clone(), Arc::clone(&ports.kv));
    let app = app(&ports)
        .bearers(bearers("api"), crypto(), clock, Sessions::new(), kv)
        .unwrap()
        .get("/service", |bearer: Bearer| async move {
            bearer.subject().unwrap_or_default().to_owned()
        })
        .unwrap();
    let (key, token) = (keyed(&ports, "notes:read"), ports.authorized("api-1"));
    let status = |path: &str, credential: &str| get(&app, path, bearing(credential)).status();
    assert_eq!(status("/me", &key), StatusCode::OK);
    assert_eq!(status("/service", &token), StatusCode::OK);
    // Neither opens the other's route.
    assert_eq!(status("/me", &token), StatusCode::UNAUTHORIZED);
    assert_eq!(status("/service", &key), StatusCode::UNAUTHORIZED);
}

/// Whoever holds a key named so exports.
struct Export;

impl Policy for Export {
    type Subject = AccessKey<Writes>;
    type Resource = ();

    const ABILITY: &str = "note.export";

    fn rules(key: &AccessKey<Writes>, (): &()) -> Ruling {
        Ruling::allowed_if(key.name() == "a script")
    }
}

#[test]
fn a_policy_is_asked_for_a_key_as_for_a_session() {
    let ports = Ports::seeded(1);
    let app = app(&ports)
        .get("/export", |gate: Allowed<Export>| async move {
            gate.on(&())?;
            Ok::<_, AuthRefusal>(gate.subject().subject().to_owned())
        })
        .unwrap();
    let key = keyed(&ports, "notes:write");
    assert_eq!(body(&get(&app, "/export", bearing(&key))), "account-7");
    let lacks = get(&app, "/export", bearing(&keyed(&ports, "notes:read")));
    assert_eq!(lacks.status(), StatusCode::FORBIDDEN);
    let none = get(&app, "/export", HeaderMap::new());
    assert_eq!(none.status(), StatusCode::UNAUTHORIZED);
}

#[test]
fn an_application_that_admits_no_access_key_does_not_start_with_a_route_that_takes_one() {
    let ports = Ports::seeded(1);
    let app = App::new(())
        .get("/me", |_: AccessKey| async {})
        .unwrap()
        .get("/export", |_: Allowed<Export>| async {})
        .unwrap();
    let faulted = get(&app, "/me", bearing(&keyed(&ports, "notes:read")));
    assert_eq!(faulted.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        run(app.start(Runs::nothing())).unwrap_err().to_string(),
        "the application lacks what its routes take: \
         GET /me takes an access key, which `AppAuth::access_keys` gives; \
         GET /export takes an access key, which `AppAuth::access_keys` gives"
    );
    assert_eq!(
        <AccessKey>::admitted(&Extensions::new()).unwrap_err(),
        AuthRefusal(SignInRefusal::Setting {
            what: "admission of access keys"
        })
    );
}

#[test]
fn a_key_is_read_from_the_extensions_of_a_request_admitted_past_the_router() {
    let ports = Ports::seeded(1);
    let admission = KeyAdmission::new(access_keys(), Arc::clone(&ports.kv), ports.clock.clone());
    let (mut head, _) = getting("/socket", bearing(&keyed(&ports, "a"))).into_parts();
    run(admission.admit(&mut head));
    let key = <AccessKey>::admitted(&head.extensions).unwrap();
    assert_eq!(key.scopes(), ["a"]);
    // A policy's test makes one of the engine's.
    let made: AccessKey = (*key).clone().into();
    assert_eq!(*made, *key);
    assert_eq!(*made.clone(), *key);
    assert_eq!(format!("{made:?}"), format!("{:?}", *key));
    let lacks = AccessKey::<Writes>::admitted(&head.extensions).unwrap_err();
    let needs = Writes::SCOPES;
    assert_eq!(lacks, AuthRefusal(SignInRefusal::Scope { needs }));
}

/// What writing a note needs.
struct Writes;

impl Scopes for Writes {
    const SCOPES: &[&str] = &["notes:write"];
}

/// The notes a script writes, for whoever made its key.
async fn write(key: AccessKey<Writes>) -> String {
    format!("written for {}", key.subject())
}

#[test]
fn a_route_names_the_scopes_it_needs() {
    let ports = Ports::seeded(1);
    let app = app(&ports).get("/write", write).unwrap();
    let writes = get(&app, "/write", bearing(&keyed(&ports, "notes:write")));
    assert_eq!(body(&writes), "written for account-7");
    // No key, and one that is not taken, are each asked for one that is.
    let none = get(&app, "/write", HeaderMap::new());
    assert_eq!(none.status(), StatusCode::UNAUTHORIZED);
    let scoped = "Bearer scope=\"notes:write\"";
    assert_eq!(none.headers()[WWW_AUTHENTICATE], scoped);
    let unread = get(&app, "/write", bearing("Bearer"));
    assert_eq!(unread.status(), StatusCode::BAD_REQUEST);
    let invalid = "Bearer error=\"invalid_request\"";
    assert_eq!(unread.headers()[WWW_AUTHENTICATE], invalid);
    let bad = get(&app, "/write", bearing("Bearer acme_no"));
    assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
    // A key that lacks the scope is told which.
    let lacks = get(&app, "/write", bearing(&keyed(&ports, "notes:read")));
    assert_eq!(lacks.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        lacks.headers()[WWW_AUTHENTICATE],
        "Bearer error=\"insufficient_scope\", scope=\"notes:write\""
    );
    assert_eq!(lacks.headers()[CACHE_CONTROL], "private, no-store");
    let document = body(&lacks);
    assert!(
        document.contains(r#","kind":"insufficient_scope","message":{"#),
        "{document}"
    );
    assert!(run(app.start(Runs::nothing())).is_ok());
}

/// Two scopes, one of which is none.
struct Odd;

impl Scopes for Odd {
    const SCOPES: &[&str] = &["notes:read", "notes write"];
}

#[test]
fn a_route_that_needs_what_is_no_scope_does_not_start() {
    let ports = Ports::seeded(1);
    let app = app(&ports)
        .get("/odd", |_: AccessKey<Odd>| async {})
        .unwrap();
    let scopes = type_name::<Odd>();
    assert_eq!(
        run(app.start(Runs::nothing())).unwrap_err().to_string(),
        format!(
            "the application lacks what its routes take: GET /odd takes an \
             access key with the scopes of `{scopes}`, one of which is no scope"
        )
    );
}
