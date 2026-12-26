use http::Request;
use lunarlight_testkit::{FakeClock, FakeKv, FakeRandom, answered};

use super::*;
use crate::TestHost;

/// The application, started by a test host over a store in memory.
fn hosted() -> TestHost<()> {
    let limiter = Limiter::new(
        FakeKv::default(),
        FakeClock::default(),
        vec!["limits".to_owned()],
    );
    let once = Once::new(
        FakeKv::default(),
        FakeClock::default(),
        FakeRandom::seeded(1),
        vec!["receipts".to_owned()],
    );
    answered(TestHost::start(application(limiter, once).unwrap()))
        .unwrap()
        .unwrap()
}

/// The status and the text `host` answers a `GET` of `path` with.
fn got(host: &TestHost<()>, path: &str) -> (u16, String) {
    let request = Request::get(path)
        .header("host", "localhost")
        .body(Vec::new());
    let answer = answered(host.answer(request.unwrap())).unwrap();
    let status = answer.status().as_u16();
    (status, String::from_utf8(answer.into_body()).unwrap())
}

#[test]
fn a_host_that_names_no_client_is_told_apart_and_its_requests_go_unlimited() {
    let host = hosted().peer(None);
    assert_eq!(got(&host, "/peer"), (200, "unknown".to_owned()));
    for _ in 0..=BURST {
        assert_eq!(got(&host, "/limited"), (200, "counted".to_owned()));
    }
}

#[test]
fn what_the_suite_asks_to_panic_answers_where_nothing_is_wrong() {
    assert_eq!(panicking(true), "calm");
}

#[test]
fn a_missing_note_is_refused_in_the_application_s_words_and_no_other_refusal_is() {
    let host = hosted();
    assert_eq!(got(&host, "/noted?note=milk"), (200, "milk".to_owned()));
    let missing = got(&host, "/noted");
    assert_eq!(missing, (400, "a note is missing".to_owned()));
    let (status, repeated) = got(&host, "/noted?note=a&note=b");
    assert_eq!(status, 400);
    assert!(repeated.contains(r#""kind":"repeated""#), "{repeated}");
}

#[test]
fn a_path_no_route_matches_is_answered_under_elsewhere_alone() {
    let host = hosted();
    assert_eq!(
        got(&host, "/elsewhere/a/b"),
        (200, "GET a/b of 0 bytes".to_owned())
    );
    for path in ["/elsewhere", "/nowhere"] {
        let (status, missing) = got(&host, path);
        assert_eq!(status, 404, "{path}");
        assert!(missing.contains(r#""kind":"not_found""#), "{missing}");
    }
}

#[test]
fn the_limit_holds_its_own_route_alone() {
    let host = hosted();
    for _ in 0..=BURST {
        assert_eq!(got(&host, "/items/7"), (200, "7".to_owned()));
    }
    assert_eq!(got(&host, "/limited").0, 200);
    assert_eq!(got(&host, "/limited").0, 200);
    assert_eq!(got(&host, "/limited").0, 429);
}
