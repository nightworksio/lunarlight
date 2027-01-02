//! A second factor asked for by an application's own routes: the whole of
//! it, from the password to the page behind the session.

use http::header::{COOKIE, SET_COOKIE};
use http::{HeaderValue, Request};
use lunarlight_crypto::SharedKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_moth::{Response, Text};
use lunarlight_secret::Secret;
use lunarlight_signin::{FactorPorts, Notice, SecondFactor};
use lunarlight_testkit::{FakeContacts, FakeKv, FakeNotices, FakeRandom, StoppedClock};
use lunarlight_token::Totp;

use super::*;
use crate::{AuthRefusal, Outbox};

/// The account that signs in.
const ADA: &str = "account-7";

/// What a second factor's work is handed here.
type Handed<'d> =
    FactorPorts<'d, FakeContacts, FakeKv, RustCrypto<FakeRandom>, FakeRandom, StoppedClock>;

/// What the application's context holds of its sign-in.
struct Desk {
    ports: Ports,
    sealer: RustCrypto<FakeRandom>,
    factor: SecondFactor,
    contacts: FakeContacts,
}

impl Desk {
    /// The ports, with the outbox a handler was given.
    fn ports<'d>(&'d self, outbox: &'d Outbox) -> Handed<'d> {
        FactorPorts {
            contacts: &self.contacts,
            outbox,
            kv: &*self.ports.kv,
            sealer: &self.sealer,
            random: &self.ports.random,
            clock: &self.ports.clock,
        }
    }
}

/// The password is [`ADA`]'s, as `Passwords::prove` says of one: a session,
/// or a half sign-in where the account has a second factor.
async fn password(
    desk: Arc<Desk>,
    outbox: Outbox,
    headers: HeaderMap,
) -> Result<Response, AuthRefusal> {
    let proving = Sessions::new().proving(&*desk.ports.kv, ADA).await?;
    let step = desk
        .factor
        .begin(&desk.ports(&outbox), &headers, &proving.held())
        .await?;
    let mut response = Response::new(Vec::new());
    step.set(&mut response)?;
    Ok(response)
}

/// The code of the person's app.
async fn code(
    desk: Arc<Desk>,
    outbox: Outbox,
    headers: HeaderMap,
    Text(typed): Text,
) -> Result<Response, AuthRefusal> {
    let typed = Secret::new(typed);
    let held = desk
        .factor
        .answer(&desk.ports(&outbox), &headers, &typed)
        .await?;
    let mut response = Response::new(Vec::new());
    held.set(&mut response)?;
    Ok(response)
}

/// The secret an app reads, shown once.
async fn enrol(desk: Arc<Desk>, outbox: Outbox, session: Session) -> Result<String, AuthRefusal> {
    let enrolling = desk
        .factor
        .enrol(&desk.ports(&outbox), &session, "ada@example.test")
        .await?;
    Ok(enrolling.secret().expose().clone())
}

/// The first code of the app, and the recovery codes, shown once.
async fn confirm(
    desk: Arc<Desk>,
    outbox: Outbox,
    session: Session,
    Text(typed): Text,
) -> Result<Response, AuthRefusal> {
    let typed = Secret::new(typed);
    let enrolled = desk
        .factor
        .confirm(&desk.ports(&outbox), &session, &typed)
        .await?;
    let codes = enrolled.codes().codes().iter();
    let page: Vec<&str> = codes.map(|code| code.expose().as_str()).collect();
    let mut response = Response::new(page.join("\n").into_bytes());
    enrolled.started().set(&mut response)?;
    Ok(response)
}

/// What the application answers a `POST` of `text` to `path` from a browser
/// that carries `cookie`.
fn posted(app: &App<Desk>, path: &str, cookie: &str, text: &str) -> Response {
    let uri = format!("https://notes.example{path}");
    let mut request = Request::post(uri).body(text.as_bytes().to_vec()).unwrap();
    let headers = request.headers_mut();
    headers.insert(COOKIE, HeaderValue::from_str(cookie).unwrap());
    headers.insert("content-type", HeaderValue::from_static("text/plain"));
    run(app.answer(request))
}

/// The first cookie `response` sets, as a browser carries it back.
fn cookie(response: &Response) -> String {
    let set = response.headers()[SET_COOKIE].to_str().unwrap();
    set.split(';').next().unwrap().to_owned()
}

#[test]
fn a_sign_in_with_a_second_factor_opens_nothing_until_its_code_holds() {
    let ports = Ports::seeded(1);
    let clock = ports.clock.clone();
    let kv = Arc::clone(&ports.kv);
    let key = SharedKey::new(Secret::new(vec![7; 32])).unwrap();
    let desk = Desk {
        ports,
        sealer: RustCrypto::new(FakeRandom::seeded(3)),
        factor: SecondFactor::new("Notes", key, Sessions::new()).unwrap(),
        contacts: FakeContacts::default(),
    };
    desk.contacts.reach(ADA, "ada@example.test");
    let told = Arc::new(FakeNotices::default());
    let outbox = lunarlight_signin::Outbox::new(Arc::clone(&told), |_| {});
    let app = App::new(desk)
        .outbox(outbox.clone())
        .sessions(Sessions::new(), kv, clock.clone())
        .unwrap()
        .post("/password", password)
        .unwrap()
        .post("/code", code)
        .unwrap()
        .post("/enrol", enrol)
        .unwrap()
        .post("/confirm", confirm)
        .unwrap()
        .post("/me", |session: Session| async move {
            session.subject().to_owned()
        })
        .unwrap();
    let text = |response: &Response| String::from_utf8(response.body().clone()).unwrap();
    let now = |totp: &Totp| {
        let step = Totp::step_of(lunarlight_clock::Clock::now(&clock)).unwrap();
        totp.code(step).unwrap().expose().to_owned()
    };
    // With no second factor the password signs in.
    let session = cookie(&posted(&app, "/password", "", ""));
    assert_eq!(text(&posted(&app, "/me", &session, "")), ADA);
    let secret = text(&posted(&app, "/enrol", &session, ""));
    let totp = Totp::from_base32(&secret).unwrap();
    let enrolled = posted(&app, "/confirm", &session, &now(&totp));
    assert_eq!(text(&enrolled).lines().count(), 10);
    let gone = posted(&app, "/me", &session, "");
    assert_eq!(gone.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(text(&posted(&app, "/me", &cookie(&enrolled), "")), ADA);
    // From here on it begins a half sign-in, which is no session.
    clock.advance(std::time::Duration::from_secs(30));
    let half = cookie(&posted(&app, "/password", "", ""));
    assert!(half.starts_with("__Host-second-factor="), "{half}");
    for path in ["/me", "/enrol", "/confirm"] {
        let refused = posted(&app, path, &half, "");
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
    let wrong = posted(&app, "/code", &half, "no");
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
    assert!(!wrong.headers().contains_key(SET_COOKIE));
    let held = posted(&app, "/code", &half, &now(&totp));
    assert_eq!(text(&posted(&app, "/me", &cookie(&held), "")), ADA);
    // The person was told that the app was enrolled.
    run(outbox.finish().unwrap());
    let kinds: Vec<&str> = told.sent().iter().map(Notice::kind).collect();
    assert_eq!(kinds, ["factor_on"]);
}
