//! Sign-in at a provider by an application that has no store: the whole of
//! it, from the page that sends the browser on to the one behind the session.

use std::time::Duration;

use http::header::{COOKIE, LOCATION, SET_COOKIE};
use http::{HeaderValue, StatusCode};
use lunarlight_crypto::{JwkSet, SharedKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::{Headers, Method};
use lunarlight_moth::Response;
use lunarlight_oauth::Client;
use lunarlight_secret::Secret;
use lunarlight_signin::{CookieKeys, Provider, ReplayableProvider, set_cookie};
use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock};

use super::*;
use crate::{AuthRefusal, Callback, MaybeSession, Redirect, Session};

/// Where the provider redeems a code.
const TOKEN: &str = "https://id.example/token";

/// What the application's context holds of its sign-in: no store.
struct Door {
    provider: ReplayableProvider,
    sessions: IrrevocableSessions,
    sealer: RustCrypto<FakeRandom>,
    http: ScriptedHttp,
    random: FakeRandom,
    clock: StoppedClock,
}

/// The browser sent to the provider.
async fn begin(door: Arc<Door>) -> Result<Redirect, AuthRefusal> {
    let begun = door
        .provider
        .begin(&door.sealer, &door.random, &door.clock)
        .await?;
    Ok(Redirect::from(begun))
}

/// The browser back from it, and signed in.
async fn signed_in(door: Arc<Door>, callback: Callback) -> Result<Response, AuthRefusal> {
    let (sealer, clock, keys) = (&door.sealer, &door.clock, JwkSet::default());
    let finished = door
        .provider
        .finish(sealer, &door.http, sealer, clock, &callback, &keys)
        .await?;
    // Whose the token is, and what they may see, is asked of the provider's
    // API here, once: the cookie holds the answer for as long as it lasts.
    let may_see = Secret::new("notes,tasks".to_owned());
    let started = door
        .sessions
        .start(sealer, &door.random, clock, "ada", Some(&may_see))
        .await?;
    let mut response = Response::new(b"signed in".to_vec());
    started.set(&mut response)?;
    set_cookie(&mut response, finished.cleared())?;
    Ok(response)
}

/// What the person may see, as it was when they signed in.
async fn seen(session: Session) -> String {
    let may_see = session.holds().map(|held| held.expose().clone());
    format!("{} sees {}", session.subject(), may_see.unwrap_or_default())
}

/// The application, and the clock a test moves.
fn door(http: ScriptedHttp) -> (App<Door>, StoppedClock) {
    let key = SharedKey::new(Secret::new(vec![3; 32])).unwrap();
    let keys = CookieKeys::new(key).unwrap();
    let client = Client::basic("notes", Secret::new("client-secret".to_owned()));
    let provider = Provider::new(
        client,
        "https://id.example/authorize",
        TOKEN,
        "https://notes.example/signed-in",
    );
    let (sessions, clock) = (
        IrrevocableSessions::new(keys.clone()),
        StoppedClock::default(),
    );
    let door = Door {
        provider: ReplayableProvider::new(provider, keys),
        sessions: sessions.clone(),
        sealer: RustCrypto::new(FakeRandom::seeded(1)),
        http,
        random: FakeRandom::seeded(2),
        clock: clock.clone(),
    };
    let sealer = RustCrypto::new(FakeRandom::seeded(3));
    let app = App::new(door)
        .irrevocable_sessions(sessions, sealer, clock.clone())
        .unwrap()
        .get("/sign-in", begin)
        .unwrap()
        .get("/signed-in", signed_in)
        .unwrap()
        .get("/seen", seen)
        .unwrap()
        .get("/", |MaybeSession(session): MaybeSession| async move {
            session.is_some().to_string()
        })
        .unwrap();
    (app, clock)
}

/// What `app` answers a browser that carries `cookies`.
fn asked(app: &App<Door>, path: &str, cookies: &str) -> Response {
    let headers = HeaderMap::from_iter([(COOKIE, HeaderValue::from_str(cookies).unwrap())]);
    run(app.answer(crate::testing::getting(path, headers)))
}

/// The name and the value of each cookie `response` sets.
fn set(response: &Response) -> Vec<String> {
    let cookies = response.headers().get_all(SET_COOKIE).iter();
    let pair = |cookie: &HeaderValue| {
        cookie
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .map(str::to_owned)
    };
    cookies.filter_map(pair).collect()
}

#[test]
fn a_person_signs_in_at_a_provider_with_no_store_at_all() {
    let grant = r#"{"access_token":"access-1","token_type":"bearer"}"#;
    let grant = lunarlight_http::Response::new(200, Headers::new(), grant);
    let (app, clock) = door(ScriptedHttp::default().answering(Method::Post, TOKEN, grant));
    let sent = asked(&app, "/sign-in", "");
    let place = sent.headers()[LOCATION].to_str().unwrap();
    let (_, state) = place.split_once("state=").unwrap();
    let back = format!(
        "/signed-in?code=c&state={}",
        state.split('&').next().unwrap()
    );
    let flow = set(&sent).remove(0);
    // Another person's browser, which carries no cookie of this sign-in.
    assert_eq!(asked(&app, &back, "").status(), StatusCode::BAD_REQUEST);
    let answer = asked(&app, &back, &flow);
    assert_eq!(answer.status(), StatusCode::OK);
    app.context().http.finish().unwrap();
    let cookies = set(&answer);
    assert_eq!(cookies[1], "__Host-sign-in=", "taken away");
    let seen = asked(&app, "/seen", &cookies[0]);
    assert_eq!(seen.body(), b"ada sees notes,tasks");
    // It ends an hour later, however often it was used.
    clock.advance(Duration::from_hours(1));
    let late = asked(&app, "/seen", &cookies[0]);
    assert_eq!(late.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(asked(&app, "/", &cookies[0]).body(), b"false");
}
