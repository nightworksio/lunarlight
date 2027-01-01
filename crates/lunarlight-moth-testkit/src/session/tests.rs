use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_moth::{App, TestHost};
use lunarlight_moth_auth::{AppAuth, MaybeSession};
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered, sendable};

use super::*;

/// The second every test starts at.
const NOW: i64 = 1_800_000_000;

/// The ports an application is handed: a store in memory it shares with
/// the test, a clock that stands at [`NOW`] until the test moves it, and
/// random bytes without end.
struct Ports {
    kv: Arc<FakeKv>,
    clock: StoppedClock,
    random: FakeRandom,
}

impl Ports {
    /// The ports, whose random bytes are `random`'s.
    fn drawing(random: FakeRandom) -> Self {
        let clock = StoppedClock::at(Timestamp::from_second(NOW).unwrap());
        Self {
            kv: Arc::default(),
            clock,
            random,
        }
    }

    /// The clock moved on by `seconds`.
    fn later(&self, seconds: u64) {
        self.clock.advance(Duration::from_secs(seconds));
    }
}

/// What `future` answers, which every port here answers at once; it must
/// be one a host may move to another thread.
fn run<F: Future + Send>(future: F) -> F::Output {
    answered(sendable(future)).unwrap()
}

/// Whose session a request carries, or that it carries none.
async fn who(MaybeSession(session): MaybeSession) -> String {
    session.map_or_else(
        || "nobody".to_owned(),
        |session| session.subject().to_owned(),
    )
}

/// A host of an application that admits the sessions `sessions` begins,
/// kept in the store of `ports`: `/me` is for whoever is signed in, and
/// `/who` for anyone.
fn host(ports: &Ports, sessions: Sessions) -> TestHost<()> {
    let me = |session: lunarlight_moth_auth::Session| async move { session.subject().to_owned() };
    let app = App::new(())
        .sessions(sessions, Arc::clone(&ports.kv), ports.clock.clone())
        .unwrap();
    let app = app.get("/me", me).unwrap().get("/who", who).unwrap();
    run(TestHost::start(app)).unwrap()
}

/// A session begun for `subject` in the store of `ports`.
fn begun(ports: &Ports, sessions: &Sessions, subject: &str) -> TestSession {
    run(TestSession::start(
        sessions,
        &ports.kv,
        &ports.random,
        &ports.clock,
        subject,
    ))
    .unwrap()
}

#[test]
fn a_request_made_with_it_is_admitted_as_its_subjects() {
    let ports = Ports::drawing(FakeRandom::seeded(1));
    let host = host(&ports, Sessions::new());
    let account = begun(&ports, &Sessions::new(), "account-7");
    let asked = host.get("/me").acting(&account).answer().unwrap();
    asked.status(200).unwrap().text("account-7").unwrap();
    let other = begun(&ports, &Sessions::new(), "account-8");
    let asked = host.get("/who").acting(&other).answer().unwrap();
    asked.text("account-8").unwrap();
    // A request made as nobody is one that carries no session.
    host.get("/me").answer().unwrap().status(401).unwrap();
    host.get("/who").answer().unwrap().text("nobody").unwrap();
    assert_eq!(account.session().subject(), "account-7");
    assert_eq!(account.session().created(), NOW);
}

#[test]
fn it_is_a_session_the_application_holds_until_its_time_is_up() {
    let ports = Ports::drawing(FakeRandom::seeded(2));
    let host = host(&ports, Sessions::new());
    let account = begun(&ports, &Sessions::new(), "account-7");
    ports.later(lunarlight_session::IDLE.as_secs().saturating_add(1));
    let asked = host.get("/me").acting(&account).answer().unwrap();
    asked.status(401).unwrap();
    // One begun in another store is none the application holds.
    let elsewhere = begun(
        &Ports::drawing(FakeRandom::seeded(3)),
        &Sessions::new(),
        "account-7",
    );
    host.get("/me")
        .acting(&elsewhere)
        .answer()
        .unwrap()
        .status(401)
        .unwrap();
}

#[test]
fn it_is_ended_with_its_subject_s_sessions_and_one_begun_after_is_held() {
    let ports = Ports::drawing(FakeRandom::seeded(7));
    let sessions = Sessions::new();
    let host = host(&ports, sessions.clone());
    let before = begun(&ports, &sessions, "account-7");
    let other = begun(&ports, &sessions, "account-8");
    run(sessions.end_all(&*ports.kv, &ports.clock, "account-7")).unwrap();
    let asked = host.get("/me").acting(&before).answer().unwrap();
    asked.status(401).unwrap();
    // One begun since is begun under the subject's epoch as it stands.
    let after = begun(&ports, &sessions, "account-7");
    let asked = host.get("/me").acting(&after).answer().unwrap();
    asked.status(200).unwrap().text("account-7").unwrap();
    let asked = host.get("/me").acting(&other).answer().unwrap();
    asked.text("account-8").unwrap();
}

#[test]
fn its_cookie_is_the_one_its_sessions_name_beside_the_requests_own() {
    let ports = Ports::drawing(FakeRandom::seeded(4));
    let named = || Sessions::new().cookie("__Host-notes").unwrap();
    let account = begun(&ports, &named(), "account-7");
    let mut headers = HeaderMap::new();
    headers.insert(COOKIE, HeaderValue::from_static("theme=dark"));
    account.signs(&mut headers);
    let carried: Vec<_> = headers.get_all(COOKIE).iter().collect();
    assert_eq!(carried.len(), 2);
    assert_eq!(carried[0], "theme=dark");
    let pair = carried[1].to_str().unwrap();
    let (name, id) = pair.split_once('=').unwrap();
    assert_eq!((name, id.len()), ("__Host-notes", 43));
    assert!(carried[1].is_sensitive());
    assert!(!carried[0].is_sensitive());
    // The application that names its cookie so admits it, and one that
    // names another does not.
    let host = host(&ports, named());
    host.get("/me")
        .acting(&account)
        .answer()
        .unwrap()
        .text("account-7")
        .unwrap();
    let other = self::host(&ports, Sessions::new());
    other
        .get("/me")
        .acting(&account)
        .answer()
        .unwrap()
        .status(401)
        .unwrap();
}

#[test]
fn a_session_for_nobody_is_not_begun() {
    let ports = Ports::drawing(FakeRandom::seeded(5));
    let refused = run(TestSession::start(
        &Sessions::new(),
        &ports.kv,
        &ports.random,
        &ports.clock,
        "",
    ));
    assert!(matches!(refused, Err(SignInRefusal::Setting { .. })));
}

#[test]
fn it_shows_its_session_and_nothing_of_its_cookie() {
    let ports = Ports::drawing(FakeRandom::seeded(6));
    let account = begun(&ports, &Sessions::new(), "account-7");
    let mut headers = HeaderMap::new();
    account.signs(&mut headers);
    let pair = headers[COOKIE].to_str().unwrap().to_owned();
    let id = pair.split_once('=').unwrap().1;
    let shown = format!("{account:?}");
    assert!(
        shown.starts_with("TestSession(Session { subject: \"account-7\""),
        "{shown}"
    );
    assert!(!shown.contains(id), "{shown}");
    assert!(
        !shown.contains(account.session().csrf().expose()),
        "{shown}"
    );
}

#[test]
fn a_session_a_test_began_itself_acts_as_whose_it_is() {
    let ports = Ports::drawing(FakeRandom::seeded(1));
    let host = host(&ports, Sessions::new());
    let (sessions, browser) = (Sessions::new(), HeaderMap::new());
    let proven = run(sessions.proving(&*ports.kv, "account-7"))
        .unwrap()
        .held();
    let started = run(sessions.start(&*ports.kv, &ports.random, &ports.clock, &browser, &proven));
    let account = TestSession::from(started.unwrap());
    let asked = host.get("/me").acting(&account).answer().unwrap();
    asked.status(200).unwrap().text("account-7").unwrap();
}
