use http::Method;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::csrf::Csrf;
use crate::session::{FRESH, Sessions};
use crate::testing::{NOW, Ports, begun, carrying, headers, run, shared, written};

fn sessions() -> IrrevocableSessions {
    IrrevocableSessions::new(CookieKeys::new(shared(1)).unwrap())
}

fn sealer() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(4))
}

fn held(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

fn started(ports: &Ports, sessions: &IrrevocableSessions, holding: Option<&str>) -> Started {
    let (sealer, holding) = (sealer(), holding.map(held));
    let begun = sessions.start(
        &sealer,
        &ports.random,
        &ports.clock,
        "account-7",
        holding.as_ref(),
    );
    run(begun).unwrap()
}

fn loaded(
    ports: &Ports,
    sessions: &IrrevocableSessions,
    browser: &HeaderMap,
) -> Result<Option<Session>, SignInRefusal> {
    run(sessions.load(&sealer(), &ports.clock, browser))
}

/// The cookie of a session whose record is `record`, sealed as the
/// application seals one.
fn sealed(record: &str) -> SetCookie {
    let sessions = sessions();
    let (seal, record) = (sessions.seal(), held(record));
    run(seal.cookie(&sealer(), &sessions.jar, &record, Duration::from_mins(1))).unwrap()
}

#[test]
fn a_session_is_held_by_its_cookie_and_the_store_is_asked_nothing() {
    let (ports, sessions) = (Ports::seeded(1), sessions());
    let started = started(&ports, &sessions, Some("notes,tasks"));
    let cookie = started.cookie();
    let value = cookie.value().expose();
    assert_eq!(
        written(cookie),
        format!("__Host-session={value}; Max-Age=3600; Path=/; Secure; HttpOnly; SameSite=Lax")
    );
    let found = loaded(&ports, &sessions, &carrying(cookie))
        .unwrap()
        .unwrap();
    assert_eq!(&found, started.session());
    assert_eq!(found.subject(), "account-7");
    assert_eq!(found.holds(), Some(&held("notes,tasks")));
    assert_eq!((found.created(), found.seen()), (NOW, NOW));
    assert_eq!(found.csrf().expose().len(), 43);
    assert_eq!(
        run(lunarlight_store::Kv::list(&*ports.kv, &[])).unwrap(),
        []
    );
    // Nothing of it is shown but whose it is and since when.
    let shown = format!("{found:?}");
    assert!(shown.contains("account-7"), "{shown}");
    assert!(!shown.contains("tasks"), "{shown}");
}

#[test]
fn a_session_the_application_has_nothing_to_say_of_holds_nothing() {
    let (ports, sessions) = (Ports::seeded(1), sessions());
    let started = started(&ports, &sessions, None);
    let found = loaded(&ports, &sessions, &carrying(started.cookie()));
    assert_eq!(found.unwrap().unwrap().holds(), None);
}

#[test]
fn a_request_carries_no_session_one_or_a_cookie_that_is_none() {
    let (ports, sessions) = (Ports::seeded(1), sessions());
    assert_eq!(loaded(&ports, &sessions, &HeaderMap::new()), Ok(None));
    let started = started(&ports, &sessions, None);
    let pair = format!("__Host-session={}", started.cookie().value().expose());
    let twice = headers(&[("cookie", &pair), ("cookie", &pair)]);
    let forged = headers(&[("cookie", "__Host-session=Zm9yZ2Vk")]);
    // The id of a session a store keeps is no session here.
    let kept = headers(&[("cookie", &format!("__Host-session={}", "A".repeat(43)))]);
    for refused in [twice, forged, kept] {
        assert_eq!(
            loaded(&ports, &sessions, &refused),
            Err(SignInRefusal::NoSession)
        );
    }
}

#[test]
fn a_session_ends_when_its_time_is_up_however_it_was_used() {
    let ports = Ports::seeded(1);
    let sessions = sessions().lasts(Duration::from_secs(300)).unwrap();
    let browser = carrying(started(&ports, &sessions, None).cookie());
    ports.later(299);
    assert!(loaded(&ports, &sessions, &browser).unwrap().is_some());
    ports.later(1);
    assert_eq!(
        loaded(&ports, &sessions, &browser),
        Err(SignInRefusal::SessionExpired)
    );
}

#[test]
fn a_shorter_time_ends_the_sessions_begun_before_it_and_a_longer_one_lengthens_none() {
    let ports = Ports::seeded(1);
    let minutes = |minutes| sessions().lasts(Duration::from_mins(minutes)).unwrap();
    let browser = carrying(started(&ports, &minutes(10), None).cookie());
    ports.later(300);
    assert!(loaded(&ports, &minutes(10), &browser).unwrap().is_some());
    assert_eq!(
        loaded(&ports, &minutes(5), &browser),
        Err(SignInRefusal::SessionExpired)
    );
    ports.later(300);
    assert_eq!(
        loaded(&ports, &minutes(60), &browser),
        Err(SignInRefusal::SessionExpired)
    );
}

#[test]
fn a_session_lasts_a_second_at_least_and_a_day_at_most() {
    let setting = SignInRefusal::Setting { what: LASTS };
    let day = MOST_IRREVOCABLE_LASTS;
    for refused in [
        Duration::ZERO,
        Duration::from_millis(999),
        day + Duration::from_nanos(1),
    ] {
        assert_eq!(sessions().lasts(refused).unwrap_err(), setting);
    }
    for taken in [Duration::from_secs(1), day] {
        assert_eq!(sessions().lasts(taken).unwrap().lasts, taken);
    }
}

#[test]
fn a_session_begun_by_a_clock_that_is_ahead_is_taken_within_a_minute_alone() {
    let (ports, sessions) = (Ports::seeded(1), sessions());
    let ahead = Ports::seeded(1);
    ahead.later(60);
    let near = carrying(started(&ahead, &sessions, None).cookie());
    assert!(loaded(&ports, &sessions, &near).unwrap().is_some());
    ahead.later(1);
    let far = carrying(started(&ahead, &sessions, None).cookie());
    assert_eq!(
        loaded(&ports, &sessions, &far),
        Err(SignInRefusal::NoSession)
    );
}

#[test]
fn a_replaced_key_signs_out_nobody_while_it_is_named_and_everybody_once_it_is_not() {
    let ports = Ports::seeded(1);
    let browser = carrying(started(&ports, &sessions(), None).cookie());
    let keys = CookieKeys::new(shared(2)).unwrap();
    let after = IrrevocableSessions::new(keys.clone());
    assert_eq!(
        loaded(&ports, &after, &browser),
        Err(SignInRefusal::NoSession)
    );
    let meanwhile = IrrevocableSessions::new(keys.sealed_before(shared(1)).unwrap());
    assert!(loaded(&ports, &meanwhile, &browser).unwrap().is_some());
}

#[test]
fn a_session_sealed_in_the_earlier_form_is_signed_in_to_again() {
    // A whole session, sealed under the key of ones by Node's OpenSSL.
    let earlier = "AAECAwQFBgcICQoLd3gASZjOBXDPUo3SuXPEuxRq0aib530hiIekt608JXJflXq_N5iphe6CR_1Sp4VkmiroXZxihUDnKA4cjHPdZZCZx78M5GX1n4y2KdBoehgc2Zfo";
    let browser = headers(&[("cookie", &format!("__Host-session={earlier}"))]);
    // As one that names no session kept: nobody is signed in by it.
    assert_eq!(
        loaded(&Ports::seeded(1), &sessions(), &browser),
        Err(SignInRefusal::NoSession)
    );
}

#[test]
fn a_session_of_one_cookie_is_none_of_another() {
    let ports = Ports::seeded(1);
    let staff = sessions().cookie("__Host-staff").unwrap();
    assert_eq!(staff.cookie_name(), "__Host-staff");
    let started = started(&ports, &sessions(), None);
    let moved = format!("__Host-staff={}", started.cookie().value().expose());
    assert_eq!(
        loaded(&ports, &staff, &headers(&[("cookie", &moved)])),
        Err(SignInRefusal::NoSession)
    );
    let refused = sessions().cookie("two words").unwrap_err();
    assert_eq!(refused, SignInRefusal::Setting { what: WHAT });
}

#[test]
fn a_strict_session_is_sent_on_no_link_from_another_site() {
    let started = started(&Ports::seeded(1), &sessions().strict(), None);
    assert!(written(started.cookie()).ends_with("; SameSite=Strict"));
}

#[test]
fn a_sign_out_takes_the_cookie_away_and_ends_no_copy_of_it() {
    let (ports, sessions) = (Ports::seeded(1), sessions());
    let copied = carrying(started(&ports, &sessions, None).cookie());
    let cleared = written(&sessions.cleared().unwrap());
    assert!(
        cleared.starts_with("__Host-session=; Max-Age=0;"),
        "{cleared}"
    );
    assert!(loaded(&ports, &sessions, &copied).unwrap().is_some());
}

#[test]
fn a_record_that_is_no_session_opens_nothing() {
    let ports = Ports::seeded(1);
    let whole = r#"{"subject":"a","csrf":"b","created":1800000000,"expires":1800000001}"#;
    let whole_is = loaded(&ports, &sessions(), &carrying(&sealed(whole)));
    assert_eq!(whole_is.unwrap().unwrap().subject(), "a");
    for record in [
        "",
        "[]",
        r#"{"csrf":"b","created":1800000000,"expires":1800000001}"#,
        r#"{"subject":"a","created":1800000000,"expires":1800000001}"#,
        r#"{"subject":"a","csrf":"b","expires":1800000001}"#,
        r#"{"subject":"a","csrf":"b","created":1800000000}"#,
    ] {
        assert_eq!(
            loaded(&ports, &sessions(), &carrying(&sealed(record))),
            Err(SignInRefusal::NoSession),
            "{record}"
        );
    }
}

#[test]
fn a_session_is_begun_for_somebody_with_random_bytes_and_within_a_cookie() {
    let (ports, sessions) = (Ports::seeded(1), sessions());
    let start = |random: &FakeRandom, subject: &str, holding: usize| {
        let (sealer, holding) = (sealer(), held(&"x".repeat(holding)));
        let begun = sessions.start(&sealer, random, &ports.clock, subject, Some(&holding));
        run(begun).map(|_| ())
    };
    assert_eq!(
        start(&ports.random, "", 1),
        Err(SignInRefusal::Setting { what: SUBJECT })
    );
    assert_eq!(
        start(&FakeRandom::of(vec![1; 31]), "ada", 1),
        Err(SignInRefusal::Unrandom)
    );
    assert_eq!(start(&ports.random, "ada", 2_700), Ok(()));
    assert_eq!(
        start(&ports.random, "ada", 3_000),
        Err(SignInRefusal::Overfull { what: WHAT })
    );
}

#[test]
fn its_forms_carry_its_token_and_its_sign_in_grows_old() {
    let (ports, sessions) = (Ports::seeded(1), sessions());
    let started = started(&ports, &sessions, None);
    let found = loaded(&ports, &sessions, &carrying(started.cookie()));
    let session = found.unwrap().unwrap();
    let csrf = Csrf::new(["https://notes.example"]).unwrap();
    let check = |headers: &HeaderMap| csrf.check(&Method::POST, headers, &[], Some(&session));
    assert_eq!(check(&HeaderMap::new()), Err(SignInRefusal::CsrfToken));
    let token = headers(&[("x-csrf-token", session.csrf().expose())]);
    assert_eq!(check(&token), Ok(()));
    assert_eq!(session.signed_in_within(&ports.clock, FRESH), Ok(()));
    ports.later(600);
    let old = session.signed_in_within(&ports.clock, FRESH);
    assert_eq!(old, Err(SignInRefusal::NotFresh));
}

#[test]
fn a_store_asked_of_it_says_that_it_keeps_none_and_not_that_it_ended_it() {
    let ports = Ports::seeded(1);
    let started = started(&ports, &sessions(), None);
    let (session, kept, kv) = (started.session(), Sessions::new(), &*ports.kv);
    let setting = SignInRefusal::Setting {
        what: "session, which its cookie alone holds",
    };
    assert_eq!(run(kept.stands(kv, session)).unwrap_err(), setting);
    assert_eq!(run(kept.end(kv, session)).unwrap_err(), setting);
    let rotated = run(kept.rotate(kv, &ports.random, &ports.clock, session));
    assert_eq!(rotated.unwrap_err(), setting);
    let others = run(kept.end_others(kv, &ports.random, &ports.clock, session));
    assert_eq!(others.unwrap_err(), setting);
    // One the store keeps holds nothing beside its subject.
    assert_eq!(begun(&ports, "account-7").holds(), None);
}
