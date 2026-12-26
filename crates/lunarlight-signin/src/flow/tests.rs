use lunarlight_store::Kv;
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::kept::Place;
use crate::testing::{Ports, carrying, headers, run, written};

fn flow() -> Flow {
    Flow::new("__Host-sign-in", "sign-in")
}

fn begun(ports: &Ports, flow: &Flow) -> SetCookie {
    run(flow.begin(
        &ports.kv,
        &ports.random,
        &ports.clock,
        vec![("state", New::String("kept"))],
        None,
    ))
    .unwrap()
}

#[test]
fn a_flow_is_kept_in_the_store_and_named_by_a_cookie_of_its_own() {
    let ports = Ports::seeded(1);
    let cookie = begun(&ports, &flow());
    assert_eq!(cookie.name(), "__Host-sign-in");
    assert_eq!(cookie.max_age_seconds(), Some(600));
    assert!(written(&cookie).ends_with("; Path=/; Secure; HttpOnly; SameSite=Lax"));
    let id = cookie.value().expose().clone();
    assert_eq!(id.len(), 43, "256 bits in base64url");
    let kept = run(ports.kv.list(&["auth".to_owned()])).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        kept[0].key,
        [
            "auth".to_owned(),
            "sign-in".to_owned(),
            lunarlight_token::Hash::of(&id).hex()
        ]
    );
    let record = String::from_utf8(kept[0].value.clone()).unwrap();
    assert_eq!(
        record,
        format!(
            r#"{{"state":"kept","expires":{}}}"#,
            crate::testing::NOW + 600
        )
    );
    assert!(!record.contains(&id));
}

#[test]
fn a_flow_is_taken_once_from_the_browser_that_began_it() {
    let ports = Ports::seeded(1);
    let flow = flow();
    let cookie = begun(&ports, &flow);
    let taken = run(flow.take(&ports.kv, &ports.clock, &carrying(&cookie))).unwrap();
    assert!(taken.expose().starts_with(r#"{"state":"kept","#));
    assert_eq!(
        run(flow.take(&ports.kv, &ports.clock, &carrying(&cookie))).unwrap_err(),
        SignInRefusal::NoFlow,
        "a replayed answer finds its flow taken"
    );
}

#[test]
fn a_browser_that_names_no_flow_of_this_kind_finds_none() {
    let ports = Ports::seeded(1);
    let flow = flow();
    let cookie = begun(&ports, &flow);
    let take = |headers: &HeaderMap| run(flow.take(&ports.kv, &ports.clock, headers)).unwrap_err();
    assert_eq!(take(&HeaderMap::new()), SignInRefusal::NoFlow, "no cookie");
    let value = cookie.value().expose();
    let named = |pairs: &str| headers(&[("cookie", pairs)]);
    assert_eq!(take(&named("__Host-sign-in=forged")), SignInRefusal::NoFlow);
    assert_eq!(
        take(&named(&format!(
            "__Host-sign-in={value}; __Host-sign-in=other"
        ))),
        SignInRefusal::NoFlow,
        "two cookies"
    );
    // The same token under another kind's cookie names nothing there.
    let other = Flow::new("__Host-passkey", "passkey");
    let under_other = named(&format!("__Host-passkey={value}"));
    assert_eq!(
        run(other.take(&ports.kv, &ports.clock, &under_other)).unwrap_err(),
        SignInRefusal::NoFlow
    );
    // None of these took the flow.
    assert!(run(flow.take(&ports.kv, &ports.clock, &carrying(&cookie))).is_ok());
}

#[test]
fn a_flow_stands_until_it_ends_and_is_gone_after() {
    let ports = Ports::seeded(1);
    let flow = flow().lasts(Duration::from_secs(60));
    let cookie = begun(&ports, &flow);
    assert_eq!(cookie.max_age_seconds(), Some(60));
    ports.later(59);
    let standing = begun(&ports, &flow);
    assert!(run(flow.take(&ports.kv, &ports.clock, &carrying(&standing))).is_ok());
    ports.later(1);
    assert_eq!(
        run(flow.take(&ports.kv, &ports.clock, &carrying(&cookie))).unwrap_err(),
        SignInRefusal::FlowExpired
    );
    assert_eq!(
        run(flow.take(&ports.kv, &ports.clock, &carrying(&cookie))).unwrap_err(),
        SignInRefusal::NoFlow,
        "taken as it was found to have ended"
    );
}

#[test]
fn a_flow_begun_for_a_time_of_its_own_lasts_that_long() {
    let ports = Ports::seeded(1);
    let flow = flow();
    let cookie = run(flow.begin(
        &ports.kv,
        &ports.random,
        &ports.clock,
        Vec::new(),
        Some(Duration::from_mins(15)),
    ))
    .unwrap();
    assert_eq!(cookie.max_age_seconds(), Some(900));
    ports.later(899);
    let held = run(flow.hold(&ports.kv, &ports.clock, &carrying(&cookie))).unwrap();
    assert_eq!(
        held.record(),
        format!(r#"{{"expires":{}}}"#, crate::testing::NOW + 900)
    );
}

#[test]
fn a_held_flow_is_written_again_keeping_its_end_and_ended_once() {
    let ports = Ports::seeded(1);
    let flow = flow();
    let cookie = begun(&ports, &flow);
    let browser = carrying(&cookie);
    let held = run(flow.hold(&ports.kv, &ports.clock, &browser)).unwrap();
    let stale = run(flow.hold(&ports.kv, &ports.clock, &browser)).unwrap();
    let again = run(Flow::rewrite(
        &ports.kv,
        held,
        vec![("state", New::String("again"))],
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        again.record(),
        format!(
            r#"{{"state":"again","expires":{}}}"#,
            crate::testing::NOW + 600
        )
    );
    assert!(
        run(Flow::rewrite(&ports.kv, stale, Vec::new()))
            .unwrap()
            .is_none(),
        "written since it was read"
    );
    let twice = run(Flow::rewrite(
        &ports.kv,
        again,
        vec![("state", New::String("twice"))],
    ));
    assert!(twice.unwrap().is_some(), "held again as it was written");
    let held = run(flow.hold(&ports.kv, &ports.clock, &browser)).unwrap();
    assert_eq!(
        held.record(),
        format!(
            r#"{{"state":"twice","expires":{}}}"#,
            crate::testing::NOW + 600
        )
    );
    let stale = run(flow.hold(&ports.kv, &ports.clock, &browser)).unwrap();
    run(Flow::end(&ports.kv, &held)).unwrap();
    assert_eq!(
        run(Flow::end(&ports.kv, &stale)).unwrap_err(),
        SignInRefusal::NoFlow
    );
    assert_eq!(
        run(flow.hold(&ports.kv, &ports.clock, &browser)).unwrap_err(),
        SignInRefusal::NoFlow
    );
}

#[test]
fn a_held_flow_whose_time_is_up_is_no_longer_kept() {
    let ports = Ports::seeded(1);
    let flow = flow();
    let cookie = begun(&ports, &flow);
    ports.later(600);
    assert_eq!(
        run(flow.hold(&ports.kv, &ports.clock, &carrying(&cookie))).unwrap_err(),
        SignInRefusal::FlowExpired
    );
    assert_eq!(
        run(ports.kv.list(&[])).unwrap(),
        Vec::<lunarlight_store::Pair>::new()
    );
}

#[test]
fn a_record_that_is_no_flow_is_none() {
    let ports = Ports::seeded(1);
    let flow = flow();
    let headers = headers(&[("cookie", "__Host-sign-in=planted")]);
    let key = Place::new("auth", "sign-in").of_token("planted");
    for kept in [b"not json".to_vec(), b"{}".to_vec(), vec![0xff]] {
        run(ports.kv.set_if(&key, kept.clone(), None)).unwrap();
        assert_eq!(
            run(flow.hold(&ports.kv, &ports.clock, &headers)).unwrap_err(),
            SignInRefusal::NoFlow
        );
        assert_eq!(
            run(flow.take(&ports.kv, &ports.clock, &headers)).unwrap_err(),
            SignInRefusal::NoFlow
        );
    }
}

#[test]
fn a_flow_is_named_and_kept_as_the_application_says() {
    let ports = Ports::seeded(1);
    let flow = flow().cookie("__Host-mine").unwrap().prefix("app");
    let cookie = begun(&ports, &flow);
    assert_eq!(cookie.name(), "__Host-mine");
    let kept = run(ports.kv.list(&["app".to_owned()])).unwrap();
    assert_eq!(kept.len(), 1);
    assert!(run(flow.take(&ports.kv, &ports.clock, &carrying(&cookie))).is_ok());
    assert_eq!(
        flow.cookie("no good"),
        Err(SignInRefusal::Setting {
            what: "flow's cookie"
        })
    );
    assert_eq!(
        written(&Flow::new("__Host-x", "x").cleared().unwrap()),
        "__Host-x=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
}

#[test]
fn no_flow_is_begun_without_random_bytes() {
    let ports = Ports::seeded(1);
    let refused = run(flow().begin(
        &ports.kv,
        &FakeRandom::of(Vec::new()),
        &ports.clock,
        Vec::new(),
        None,
    ));
    assert_eq!(refused.unwrap_err(), SignInRefusal::Unrandom);
    assert_eq!(
        run(ports.kv.list(&[])).unwrap(),
        Vec::<lunarlight_store::Pair>::new()
    );
}
