use std::future::Future;

use lunarlight_store::{Current, Kv, Pair, Stamped, StoreError, Versionstamp};
use lunarlight_testkit::{FakeKv, FakeRandom, FalselyCurrent, LaggingKv};

use super::*;
use crate::testing::{Between, NOW, Ports, carrying, headers, proven, run, written};

mod ended;
mod renewed;

fn started(ports: &Ports, sessions: &Sessions, before: &HeaderMap, subject: &str) -> Started {
    let proven = proven(ports, sessions, subject);
    run(sessions.start(&ports.kv, &ports.random, &ports.clock, before, &proven)).unwrap()
}

fn loaded(
    ports: &Ports,
    sessions: &Sessions,
    browser: &HeaderMap,
) -> Result<Option<Session>, SignInRefusal> {
    run(sessions.load(&ports.kv, &ports.clock, browser))
}

#[test]
fn a_session_is_begun_under_an_opaque_id_in_a_host_cookie() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let cookie = started.cookie();
    let id = cookie.value().expose().clone();
    assert_eq!(id.len(), 43, "256 random bits in base64url");
    assert_eq!(
        written(cookie),
        format!("__Host-session={id}; Max-Age=86400; Path=/; Secure; HttpOnly; SameSite=Lax")
    );
    let mut response = Response::new(());
    started.set(&mut response).unwrap();
    let set = &response.headers()[http::header::SET_COOKIE];
    assert_eq!(set.to_str().unwrap(), written(cookie));
    assert!(set.is_sensitive());
    let session = started.session();
    assert_eq!(session.subject(), "account-7");
    assert_eq!((session.created(), session.seen()), (NOW, NOW));
    assert_eq!(session.csrf().expose().len(), 43);
    assert_ne!(session.csrf().expose(), &id);
    assert_eq!(format!("{:?}", session.csrf()), "FormToken([REDACTED])");
    // Kept under the id's hash, and holding neither the id nor its hash.
    let kept = run(ports.kv.list(&[])).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        kept[0].key,
        [
            "auth".to_owned(),
            "session".to_owned(),
            SessionKey::of(&id).hex()
        ]
    );
    let value = String::from_utf8(kept[0].value.clone()).unwrap();
    assert!(!value.contains(&id));
    assert_eq!(
        value,
        format!(
            r#"{{"subject":"account-7","csrf":"{}","epoch":0,"created":{NOW},"seen":{NOW}}}"#,
            session.csrf().expose()
        )
    );
}

#[test]
fn a_session_is_found_by_the_cookie_that_carries_it() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let found = loaded(&ports, &sessions, &carrying(started.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(started.session()));
    assert_eq!(loaded(&ports, &sessions, &HeaderMap::new()), Ok(None));
    assert_eq!(
        loaded(&ports, &sessions, &headers(&[("cookie", "theme=dark")])),
        Ok(None),
        "other cookies are no session"
    );
}

#[test]
fn a_planted_session_id_is_never_the_one_signed_in_under() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    // An id nobody was given is refused, and no session is made for it.
    let planted = headers(&[("cookie", "__Host-session=chosen-by-an-attacker")]);
    assert_eq!(
        loaded(&ports, &sessions, &planted),
        Err(SignInRefusal::NoSession)
    );
    let signed_in = started(&ports, &sessions, &planted, "victim");
    assert_ne!(signed_in.cookie().value().expose(), "chosen-by-an-attacker");
    assert_eq!(
        loaded(&ports, &sessions, &planted),
        Err(SignInRefusal::NoSession)
    );
    // An attacker's own session, planted in the victim's browser, is ended
    // as the victim signs in, and the victim's is under an id of its own.
    let attackers = started(&ports, &sessions, &HeaderMap::new(), "attacker");
    let fixed = carrying(attackers.cookie());
    let victims = started(&ports, &sessions, &fixed, "victim");
    assert_ne!(
        victims.cookie().value().expose(),
        attackers.cookie().value().expose()
    );
    assert_eq!(
        loaded(&ports, &sessions, &fixed),
        Err(SignInRefusal::NoSession)
    );
    let found = loaded(&ports, &sessions, &carrying(victims.cookie())).unwrap();
    assert_eq!(found.unwrap().subject(), "victim");
}

#[test]
fn a_stolen_cookie_is_of_no_use_once_the_session_is_rotated() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let stolen = carrying(started.cookie());
    ports.later(3600);
    let session = loaded(&ports, &sessions, &stolen).unwrap().unwrap();
    let rotated = run(sessions.rotate(&ports.kv, &ports.random, &ports.clock, &session)).unwrap();
    assert_eq!(
        loaded(&ports, &sessions, &stolen),
        Err(SignInRefusal::NoSession)
    );
    assert_ne!(rotated.session().csrf(), session.csrf());
    assert_eq!(rotated.session().subject(), "account-7");
    // The sign-in's time is kept, so the session ends when it would have,
    // and the browser keeps the cookie as long.
    assert_eq!(rotated.session().created(), NOW);
    assert_eq!(rotated.cookie().max_age_seconds(), Some(86400 - 3600));
    let found = loaded(&ports, &sessions, &carrying(rotated.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(rotated.session()));
    ports.later(86400 - 3600);
    assert_eq!(
        loaded(&ports, &sessions, &carrying(rotated.cookie())),
        Err(SignInRefusal::SessionExpired)
    );
}

#[test]
fn a_session_left_unused_for_its_idle_time_is_ended() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new().idle(Duration::from_secs(600));
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let browser = carrying(started.cookie());
    ports.later(599);
    assert!(loaded(&ports, &sessions, &browser).unwrap().is_some());
    // Used at 599, it is kept until 1199.
    ports.later(599);
    assert!(loaded(&ports, &sessions, &browser).unwrap().is_some());
    ports.later(600);
    assert_eq!(
        loaded(&ports, &sessions, &browser),
        Err(SignInRefusal::SessionIdle)
    );
    assert_eq!(
        loaded(&ports, &sessions, &browser),
        Err(SignInRefusal::NoSession),
        "ended as it was found"
    );
}

#[test]
fn a_session_older_than_its_absolute_lifetime_is_ended_however_much_it_is_used() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new()
        .idle(Duration::from_secs(600))
        .absolute(Duration::from_secs(1000));
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    assert_eq!(started.cookie().max_age_seconds(), Some(1000));
    let browser = carrying(started.cookie());
    for _ in 0..3 {
        ports.later(333);
        assert!(loaded(&ports, &sessions, &browser).unwrap().is_some());
    }
    ports.later(1);
    assert_eq!(
        loaded(&ports, &sessions, &browser),
        Err(SignInRefusal::SessionExpired)
    );
    assert_eq!(
        loaded(&ports, &sessions, &browser),
        Err(SignInRefusal::NoSession)
    );
}

#[test]
fn a_session_is_written_as_used_at_most_once_a_minute() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let browser = carrying(started.cookie());
    let stamp = || run(ports.kv.list(&[])).unwrap()[0].value.clone();
    let first = stamp();
    ports.later(59);
    assert_eq!(
        loaded(&ports, &sessions, &browser).unwrap().unwrap().seen(),
        NOW
    );
    assert_eq!(stamp(), first, "not written within the minute");
    ports.later(1);
    assert_eq!(
        loaded(&ports, &sessions, &browser).unwrap().unwrap().seen(),
        NOW + 60
    );
    assert_ne!(stamp(), first);
    // A session idle for less than two minutes is written at half of it.
    let short = Sessions::new().idle(Duration::from_secs(40));
    let started = self::started(&ports, &short, &HeaderMap::new(), "a");
    let browser = carrying(started.cookie());
    ports.later(19);
    assert_eq!(
        loaded(&ports, &short, &browser).unwrap().unwrap().seen(),
        NOW + 60
    );
    ports.later(1);
    assert_eq!(
        loaded(&ports, &short, &browser).unwrap().unwrap().seen(),
        NOW + 80
    );
}

#[test]
fn a_use_another_request_wrote_first_is_not_written_again() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let browser = carrying(started.cookie());
    ports.later(60);
    let racing = Racing(&ports.kv);
    let found = run(sessions.load(&racing, &ports.clock, &browser))
        .unwrap()
        .unwrap();
    assert_eq!(found.seen(), NOW, "the other request's write stands");
}

/// Why a store is asked for that is `Current`: over one that only says so,
/// whoever signed out is let in.
#[test]
fn over_a_store_that_lags_whoever_signed_out_is_let_in() {
    let (ports, sessions) = (Ports::seeded(1), Sessions::new());
    let kv = FalselyCurrent(LaggingKv::new(1));
    let (random, clock) = (&ports.random, &ports.clock);
    let ada = proven(&ports, &sessions, "account-7");
    let begun = run(sessions.start(&kv, random, clock, &HeaderMap::new(), &ada)).unwrap();
    let browser = carrying(begun.cookie());
    let opens = || match run(sessions.load(&kv, clock, &browser)) {
        Ok(found) => found.is_some(),
        Err(refused) => {
            assert_eq!(refused, SignInRefusal::NoSession);
            false
        }
    };
    // The first read is of before the sign-in.
    assert_eq!((opens(), opens()), (false, true));
    run(sessions.sign_out(&kv, clock, &browser)).unwrap();
    assert_eq!((opens(), opens()), (true, false));
}

#[test]
fn an_ended_session_is_gone_and_its_cookie_cleared() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let cleared = run(sessions.end(&ports.kv, started.session())).unwrap();
    assert_eq!(
        written(&cleared),
        "__Host-session=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
    assert_eq!(cleared, sessions.cleared().unwrap());
    assert_eq!(
        loaded(&ports, &sessions, &carrying(started.cookie())),
        Err(SignInRefusal::NoSession)
    );
    assert_eq!(
        run(ports.kv.list(&[])).unwrap(),
        Vec::<lunarlight_store::Pair>::new()
    );
}

#[test]
fn a_request_is_signed_out_by_the_cookie_it_carries_or_as_it_is() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let here = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let left = |browser: &HeaderMap| run(sessions.sign_out(&ports.kv, &ports.clock, browser));
    let id = here.cookie().value().expose();
    let twice = format!("__Host-session={id}; __Host-session=other");
    let twice = headers(&[("cookie", twice.as_str())]);
    assert_eq!(left(&twice), Err(SignInRefusal::NoSession));
    let unknown = headers(&[("cookie", "__Host-session=nobody-s")]);
    for none in [HeaderMap::new(), unknown] {
        assert_eq!(left(&none), sessions.cleared());
    }
    let browser = carrying(here.cookie());
    let found = loaded(&ports, &sessions, &browser).unwrap();
    assert_eq!(found.as_ref(), Some(here.session()));
    assert_eq!(left(&browser), sessions.cleared());
    let gone = loaded(&ports, &sessions, &browser);
    assert_eq!(gone, Err(SignInRefusal::NoSession));
}

#[test]
fn a_cookie_twice_or_a_record_that_is_no_session_is_no_session() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let id = started.cookie().value().expose();
    let twice = format!("__Host-session={id}; __Host-session=other");
    let twice = headers(&[("cookie", twice.as_str())]);
    assert_eq!(
        loaded(&ports, &sessions, &twice),
        Err(SignInRefusal::NoSession)
    );
    let key = Place::new("auth", "session").of_session(&SessionKey::of("garbled"));
    run(ports.kv.set_if(&key, b"{\"subject\":7}".to_vec(), None)).unwrap();
    let garbled = headers(&[("cookie", "__Host-session=garbled")]);
    assert_eq!(
        loaded(&ports, &sessions, &garbled),
        Err(SignInRefusal::NoSession)
    );
    assert!(
        run(ports.kv.get(&key)).unwrap().is_none(),
        "removed as it was found"
    );
    run(ports.kv.set_if(&key, vec![0xff], None)).unwrap();
    assert_eq!(
        loaded(&ports, &sessions, &garbled),
        Err(SignInRefusal::NoSession)
    );
}

#[test]
fn sessions_are_named_timed_and_kept_as_the_application_says() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::default()
        .cookie("__Host-notes")
        .unwrap()
        .strict()
        .prefix("notes");
    assert_eq!(sessions.cookie_name(), "__Host-notes");
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    assert!(written(started.cookie()).starts_with("__Host-notes="));
    assert!(written(started.cookie()).ends_with("; SameSite=Strict"));
    assert_eq!(run(ports.kv.list(&["notes".to_owned()])).unwrap().len(), 1);
    assert_eq!(
        Sessions::new().cookie("no good"),
        Err(SignInRefusal::Setting {
            what: "session's cookie"
        })
    );
}

#[test]
fn no_session_is_begun_for_nobody_or_without_random_bytes() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let none = HeaderMap::new();
    assert_eq!(
        run(sessions.proving(&ports.kv, "")).unwrap_err(),
        SignInRefusal::Setting {
            what: "session's subject"
        }
    );
    let proven = proven(&ports, &sessions, "a");
    for drawn in [0, 32] {
        let random = FakeRandom::of(vec![7; drawn]);
        assert_eq!(
            run(sessions.start(&ports.kv, &random, &ports.clock, &none, &proven)).unwrap_err(),
            SignInRefusal::Unrandom
        );
    }
    assert_eq!(
        run(ports.kv.list(&[])).unwrap(),
        Vec::<lunarlight_store::Pair>::new()
    );
}

#[test]
fn a_store_that_does_not_answer_refuses_the_session() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let started = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    ports.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(
        loaded(&ports, &sessions, &carrying(started.cookie())),
        Err(SignInRefusal::Store {
            failed: lunarlight_store::FailedKind::Unavailable
        })
    );
}

#[test]
fn a_session_shows_whose_it_is_and_never_its_id_or_token() {
    let ports = Ports::seeded(1);
    let started = started(&ports, &Sessions::new(), &HeaderMap::new(), "account-7");
    let id = started.cookie().value().expose().clone();
    let csrf = started.session().csrf().expose().to_owned();
    let shown = format!("{started:?}");
    assert!(shown.contains("account-7"));
    assert!(!shown.contains(&id));
    assert!(!shown.contains(&csrf));
    assert!(!shown.contains(&SessionKey::of(&id).hex()));
}

/// A store beside which another request writes every session as used
/// between its read and its write.
struct Racing<'k>(&'k FakeKv);

impl Current for Racing<'_> {}

impl Kv for Racing<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let read = self.0.get(key).await?;
        if let Some(stamped) = &read {
            let stamp = Some(stamped.versionstamp.clone());
            self.0.set_if(key, stamped.value.clone(), stamp).await?;
        }
        Ok(read)
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.0.set_if(key, value, expected)
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.0.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.0.list(prefix)
    }
}
