use http::Request;
use lunarlight_testkit::{FakeClock, FakeKv, answered};

use super::*;
use crate::TestHost;

/// The application, started by a test host over a store in memory.
fn hosted() -> TestHost<()> {
    let limiter = Limiter::new(
        FakeKv::default(),
        FakeClock::default(),
        vec!["limits".to_owned()],
    );
    answered(TestHost::start(application(limiter).unwrap()))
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
fn the_limit_holds_its_own_route_alone() {
    let host = hosted();
    for _ in 0..=BURST {
        assert_eq!(got(&host, "/items/7"), (200, "7".to_owned()));
    }
    assert_eq!(got(&host, "/limited").0, 200);
    assert_eq!(got(&host, "/limited").0, 200);
    assert_eq!(got(&host, "/limited").0, 429);
}
