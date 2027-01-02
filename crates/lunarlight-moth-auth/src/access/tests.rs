use std::error::Error as _;
use std::sync::Arc;

use lunarlight_http::{Headers, Method, Response as Received};
use lunarlight_moth::Runs;
use lunarlight_oauth::{Client, Metadata, ProviderKeys, Reason};
use lunarlight_said::Says as _;
use lunarlight_secret::Secret;
use lunarlight_signin::{Policy, Ruling};
use lunarlight_testkit::{ScriptedHttp, StoppedClock};

use super::*;
use crate::testing::{bearing, body, crypto, get, getting, run};
use crate::{Allowed, AppAuth, AuthRefusal};

const API: &str = "https://api.example/notes";
const ISSUER: &str = "https://id.example";
const ENDPOINT: &str = "https://id.example/introspect";
const METADATA: &str = "/.well-known/oauth-protected-resource/notes";

/// The parameter each challenge of the tests names the metadata by.
const NAMED: &str =
    r#"resource_metadata="https://api.example/.well-known/oauth-protected-resource/notes""#;

/// What writing a note needs.
struct Writes;

impl Scopes for Writes {
    const SCOPES: &[&str] = &["notes:read", "notes:write"];
}

/// A scope no token could be granted, as it is two.
struct Spaced;

impl Scopes for Spaced {
    const SCOPES: &[&str] = &["two scopes"];
}

fn api() -> ProtectedResource {
    ProtectedResource::new(API).unwrap()
}

/// What the issuer says of a token granted `scope`.
fn active(scope: &str) -> Received {
    let says = format!(r#"{{"active":true,"sub":"ada","scope":"{scope}"}}"#);
    Received::new(200, Headers::new(), says)
}

/// The API, whose issuer is asked after each token through `http`.
fn asking(http: &Arc<ScriptedHttp>) -> ApiAccess {
    let client = Client::basic("notes-api", Secret::new("s3cr3t".to_owned()));
    let issuer = Introspector::new(ENDPOINT, client).unwrap();
    let resource = api().authorization_server(ISSUER);
    ApiAccess::introspected(resource, issuer, Arc::clone(http), StoppedClock::default()).unwrap()
}

/// The API, whose tokens are JWTs of the issuer, for `resource`.
fn signed(resource: ProtectedResource) -> ApiAccess {
    let document = format!(r#"{{"issuer":"{ISSUER}","jwks_uri":"{ISSUER}/keys"}}"#);
    let document = Received::new(200, Headers::new(), document);
    let keys = ProviderKeys::new(&Metadata::read(&document, ISSUER).unwrap()).unwrap();
    let algorithms = [lunarlight_crypto::Algorithm::EcdsaP256Sha256];
    let tokens = AccessTokens::new(keys, API, &algorithms);
    // Its issuer is asked for no key, as no token here could pass.
    let http = ScriptedHttp::default().strays_answered();
    ApiAccess::signed(resource, tokens, http, StoppedClock::default(), crypto()).unwrap()
}

/// An application with a route that needs no scope and one that needs two.
fn routed() -> App<()> {
    let subject =
        |token: AccessToken| async move { token.subject().unwrap_or_default().to_owned() };
    let write = |token: AccessToken<Writes>| async move { token.scopes().join(" ") };
    App::new(())
        .get("/me", subject)
        .unwrap()
        .get("/write", write)
        .unwrap()
}

/// The challenge `response` names, where it names one.
fn challenge(response: &Response) -> Option<&str> {
    let value = response.headers().get(WWW_AUTHENTICATE)?;
    Some(value.to_str().unwrap())
}

#[test]
fn a_handler_takes_the_access_token_a_request_was_admitted_with() {
    let http = Arc::new(
        ScriptedHttp::default()
            .answering(Method::Post, ENDPOINT, active("notes:read"))
            .answering(Method::Post, ENDPOINT, active("notes:write notes:read")),
    );
    let app = routed().access_tokens(asking(&http)).unwrap();
    let me = get(&app, "/me", bearing("Bearer reading"));
    assert_eq!((me.status(), body(&me).as_str()), (StatusCode::OK, "ada"));
    // What whoever holds the token is answered is theirs alone.
    assert_eq!(me.headers()["cache-control"], "private, no-store");
    // The answer the issuer gave is kept, so it is not asked again.
    let lacking = get(&app, "/write", bearing("Bearer reading"));
    assert_eq!(lacking.status(), StatusCode::FORBIDDEN);
    let scoped = r#"scope="notes:read notes:write""#;
    let expected = format!(r#"Bearer error="insufficient_scope", {scoped}, {NAMED}"#);
    assert_eq!(challenge(&lacking), Some(expected.as_str()));
    let wrote = get(&app, "/write", bearing("Bearer writing"));
    assert_eq!(body(&wrote), "notes:write notes:read");
    http.finish().unwrap();
}

#[test]
fn an_issuer_is_asked_only_for_a_route_that_takes_an_access_token() {
    let http = ScriptedHttp::default().answering(Method::Post, ENDPOINT, active("notes:read"));
    let http = Arc::new(http);
    let app = routed().access_tokens(asking(&http)).unwrap();
    let app = app.get("/open", || async { "open" }).unwrap();
    for path in ["/open", METADATA, "/nowhere"] {
        get(&app, path, bearing("Bearer reading"));
        assert_eq!(http.sent().len(), 0, "{path}");
    }
    let me = get(&app, "/me", bearing("Bearer reading"));
    assert_eq!(body(&me), "ada");
    http.finish().unwrap();
}

/// Ada alone archives, with a token that may write.
struct Archive;

impl Policy for Archive {
    type Subject = AccessToken<Writes>;
    type Resource = ();

    const ABILITY: &str = "note.archive";

    fn rules(token: &AccessToken<Writes>, (): &()) -> Ruling {
        Ruling::allowed_if(token.subject() == Some("ada"))
    }
}

#[test]
fn a_policy_is_asked_for_a_token_with_its_scopes_as_for_a_session() {
    let bo = r#"{"active":true,"sub":"bo","scope":"notes:read notes:write"}"#;
    let http = Arc::new(
        ScriptedHttp::default()
            .answering(Method::Post, ENDPOINT, active("notes:read notes:write"))
            .answering(
                Method::Post,
                ENDPOINT,
                Received::new(200, Headers::new(), bo),
            )
            .answering(Method::Post, ENDPOINT, active("notes:read")),
    );
    let archive = |gate: Allowed<Archive>| async move {
        gate.on(&())?;
        let who = gate.subject().subject().unwrap_or_default();
        Ok::<_, AuthRefusal>(format!("archived by {who}"))
    };
    let app = App::new(()).get("/archive", archive).unwrap();
    assert_eq!(
        run(app.start(Runs::nothing())).unwrap_err().to_string(),
        "the application lacks what its routes take: \
         GET /archive takes an access token, which `AppAuth::access_tokens` gives"
    );
    let app = App::new(()).get("/archive", archive).unwrap();
    let app = app.access_tokens(asking(&http)).unwrap();
    let ada = get(&app, "/archive", bearing("Bearer adas"));
    assert_eq!(body(&ada), "archived by ada");
    let bo = get(&app, "/archive", bearing("Bearer bos"));
    assert_eq!(bo.status(), StatusCode::FORBIDDEN);
    assert_eq!(challenge(&bo), None, "no other scope would let Bo past");
    // A token that lacks a scope is told so by its own challenge.
    let lacking = get(&app, "/archive", bearing("Bearer reading"));
    assert_eq!(lacking.status(), StatusCode::FORBIDDEN);
    let scoped = r#"scope="notes:read notes:write""#;
    let expected = format!(r#"Bearer error="insufficient_scope", {scoped}, {NAMED}"#);
    assert_eq!(challenge(&lacking), Some(expected.as_str()));
    http.finish().unwrap();
}

#[test]
fn a_request_without_a_good_token_is_told_what_to_send_and_no_more() {
    let inactive = Received::new(200, Headers::new(), r#"{"active":false}"#);
    let http = Arc::new(ScriptedHttp::default().answering(Method::Post, ENDPOINT, inactive));
    let app = routed().access_tokens(asking(&http)).unwrap();
    let none = get(&app, "/me", HeaderMap::new());
    assert_eq!(none.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(challenge(&none), Some(format!("Bearer {NAMED}").as_str()));
    // A route's scopes are named before a token is sent.
    let none = get(&app, "/write", HeaderMap::new());
    let expected = format!(r#"Bearer scope="notes:read notes:write", {NAMED}"#);
    assert_eq!(challenge(&none), Some(expected.as_str()));
    // Credentials of another scheme are no token.
    let basic = get(&app, "/me", bearing("Basic YTpi"));
    assert_eq!(basic.status(), StatusCode::UNAUTHORIZED);
    let unread = get(&app, "/me", bearing("Bearer"));
    assert_eq!(unread.status(), StatusCode::BAD_REQUEST);
    let expected = format!(r#"Bearer error="invalid_request", {NAMED}"#);
    assert_eq!(challenge(&unread), Some(expected.as_str()));
    let refused = get(&app, "/me", bearing("Bearer revoked"));
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    let expected = format!(r#"Bearer error="invalid_token", {NAMED}"#);
    assert_eq!(challenge(&refused), Some(expected.as_str()));
    assert!(!body(&refused).contains("inactive"));
    http.finish().unwrap();
}

#[test]
fn a_token_whose_issuer_does_not_answer_is_not_called_bad() {
    let http = Arc::new(ScriptedHttp::default().unreached(Method::Post, ENDPOINT));
    let app = routed().access_tokens(asking(&http)).unwrap();
    let unchecked = get(&app, "/me", bearing("Bearer reading"));
    assert_eq!(unchecked.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(challenge(&unchecked), None);
    http.finish().unwrap();
}

#[test]
fn a_signed_token_is_held_to_what_the_api_accepts() {
    let app = routed().access_tokens(signed(api())).unwrap();
    let refused = get(&app, "/me", bearing("Bearer made-up"));
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    let expected = format!(r#"Bearer error="invalid_token", {NAMED}"#);
    assert_eq!(challenge(&refused), Some(expected.as_str()));
}

#[test]
fn the_metadata_names_each_issuer_once_at_the_path_of_the_api() {
    let expected = concat!(
        r#"{"resource":"https://api.example/notes","#,
        r#""authorization_servers":["https://id.example"],"#,
        r#""bearer_methods_supported":["header"]}"#,
    );
    let named = api().authorization_server(ISSUER);
    let told = api().bearer_method("header");
    for resource in [api(), named, told] {
        let app = App::new(()).access_tokens(signed(resource)).unwrap();
        let answer = get(&app, METADATA, HeaderMap::new());
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(answer.headers()[CONTENT_TYPE], "application/json");
        assert_eq!(body(&answer), expected);
    }
}

#[test]
fn the_metadata_of_an_api_at_a_host_or_with_a_query_is_at_a_path_with_neither() {
    for (resource, path) in [
        (
            "https://api.example/",
            "/.well-known/oauth-protected-resource",
        ),
        ("https://api.example/notes?v=2", METADATA),
    ] {
        let access = signed(ProtectedResource::new(resource).unwrap());
        assert_eq!(access.path, path);
        assert_eq!(
            format!("{access:?}"),
            format!("ApiAccess {{ resource: {resource:?}, metadata: {path:?}, .. }}")
        );
    }
}

#[test]
fn what_an_api_cannot_say_of_itself_is_refused_as_it_is_set() {
    let client = Client::basic("notes-api", Secret::new("s3cr3t".to_owned()));
    let issuer = Introspector::new(ENDPOINT, client).unwrap();
    let resource = api().scope("two scopes");
    let http = Arc::new(ScriptedHttp::default());
    let refused =
        ApiAccess::introspected(resource, issuer, Arc::clone(&http), StoppedClock::default());
    assert_eq!(refused.unwrap_err().reason(), Reason::Setting);
    http.finish().unwrap();
}

#[test]
fn an_application_that_admits_none_or_asks_for_what_is_no_scope_does_not_start() {
    let refused = get(&routed(), "/me", bearing("Bearer reading"));
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let unwired = run(routed().start(Runs::nothing())).unwrap_err();
    let lacks = "GET /me takes an access token, which `AppAuth::access_tokens` gives";
    assert!(unwired.to_string().contains(lacks), "{unwired}");

    let app = App::new(())
        .get("/me", |_: AccessToken<Spaced>| async {})
        .unwrap()
        .access_tokens(signed(api()))
        .unwrap();
    let refused = run(app.start(Runs::nothing())).unwrap_err().to_string();
    assert!(refused.contains("one of which is no scope"), "{refused}");
    assert!(refused.contains("Spaced"), "{refused}");
    let started = routed().access_tokens(signed(api())).unwrap();
    assert!(run(started.start(Runs::nothing())).is_ok());
}

#[test]
fn a_token_is_read_from_the_extensions_of_a_request_admitted_past_the_router() {
    let http =
        Arc::new(ScriptedHttp::default().answering(Method::Post, ENDPOINT, active("notes:read")));
    let ApiAccess { admission, .. } = asking(&http);
    let (mut head, _) = getting("/socket", bearing("Bearer reading")).into_parts();
    run(admission.admit(&mut head));
    let token = AccessToken::<()>::admitted(&head.extensions).unwrap();
    assert_eq!(token.clone().subject(), Some("ada"));
    let shown = format!("{token:?}");
    assert!(shown.starts_with("AccessToken {"), "{shown}");
    assert!(!shown.contains("ada"), "{shown}");
    let lacking = AccessToken::<Writes>::admitted(&head.extensions).unwrap_err();
    assert_eq!(lacking.kind(), "insufficient_scope");
    http.finish().unwrap();
}

#[test]
fn each_refusal_says_its_kind_and_its_status_and_keeps_its_cause_for_the_log() {
    let http = Arc::new(ScriptedHttp::default().unreached(Method::Post, ENDPOINT));
    let ApiAccess { admission, .. } = asking(&http);
    let unchecked = run(admission.found(&bearing("Bearer reading"))).unwrap_err();
    let expired = AccessError::Refused(AccessTokenError::Expired);
    let scope = AccessError::Refused(AccessTokenError::Scope);
    for (refused, kind, status, cause) in [
        (AccessError::Absent, "no_access_token", 401, None),
        (AccessError::Unread, "unread_authorization", 400, None),
        (scope, "insufficient_scope", 403, Some("insufficient_scope")),
        (expired, "refused_access_token", 401, Some("expired")),
        (unchecked, "unchecked_access_token", 503, Some("unanswered")),
    ] {
        assert_eq!(refused.kind(), kind);
        assert_eq!(refused.status(), status);
        assert_eq!(refused.cause(), cause);
        assert_eq!(refused.source().is_some(), cause.is_some());
        for said in refused.explanation() {
            assert!(said.ends_with('.'), "{said:?}");
        }
        assert!(!refused.to_string().contains("expired"));
    }
    let said = |refused: AccessError| (refused.explanation(), refused.to_string());
    let [absent, unread] = [said(AccessError::Absent), said(AccessError::Unread)];
    assert_ne!(absent, unread);
    http.finish().unwrap();
}

#[test]
fn a_refusal_that_may_pass_says_the_token_may_be_good() {
    let http = Arc::new(ScriptedHttp::default().unreached(Method::Post, ENDPOINT));
    let ApiAccess { admission, .. } = asking(&http);
    let unchecked = run(admission.found(&bearing("Bearer reading"))).unwrap_err();
    http.finish().unwrap();
    assert_eq!(
        unchecked.explanation(),
        [
            "The access token could not be checked.",
            "Nothing was done, and the token may be good.",
            "Send the request again later."
        ]
    );
    assert_eq!(unchecked.said().id(), "moth_auth.access.unchecked");
    let refused = AccessError::Refused(AccessTokenError::Expired);
    assert_eq!(refused.explanation()[1], "Nothing was done.");
    assert_eq!(refused.said().id(), "moth_auth.access.refused");
}
