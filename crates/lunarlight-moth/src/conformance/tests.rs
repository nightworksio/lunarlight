use http::Request;
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};

use super::*;
use crate::TestHost;

mod suite;

/// Its rate limit's store and its receipts', in memory.
fn stores() -> (
    Limiter<FakeKv, StoppedClock>,
    Once<FakeKv, StoppedClock, FakeRandom>,
) {
    let limiter = Limiter::new(
        FakeKv::default(),
        StoppedClock::default(),
        vec!["limits".to_owned()],
    );
    let once = Once::new(
        FakeKv::default(),
        StoppedClock::default(),
        FakeRandom::seeded(1),
        vec!["receipts".to_owned()],
    );
    (limiter, once)
}

/// The application, over a store in memory.
fn kept() -> App<()> {
    let (limiter, once) = stores();
    application(limiter, once).unwrap()
}

#[test]
fn a_body_is_read_within_a_minute_unless_the_host_s_test_asks_for_less() {
    assert_eq!(kept().most_read().within(), READ_WITHIN);
    assert_eq!(READ_WITHIN, Duration::from_secs(60));
    let (limiter, once) = stores();
    let hurried = reading_within(limiter, once, Duration::from_secs(5)).unwrap();
    assert_eq!(hurried.most_read().within(), Duration::from_secs(5));
    assert_eq!(hurried.most_read().most(), MOST_STREAMED);
    assert_eq!(hurried.most_body(), Some(MOST_BODY));
}

/// The application, started by a test host.
fn hosted() -> TestHost<()> {
    answered(TestHost::start(kept())).unwrap().unwrap()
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
fn a_piece_of_work_that_panics_is_told_so_and_its_one_place_takes_another() {
    let app = later(kept()).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let post = |path: &str| {
        let request = Request::post(path).header("host", "localhost");
        let answer = answered(host.answer(request.body(Vec::new()).unwrap())).unwrap();
        answer.status().as_u16()
    };
    assert_eq!(got(&host, "/later/told"), (200, "nothing".to_owned()));
    assert_eq!(post("/later/panicked"), 200);
    assert_eq!(got(&host, "/later/told"), (200, "panicked".to_owned()));
    assert_eq!(post("/later"), 200);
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
    assert_eq!(panicking::panicking(true), "calm");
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

#[test]
fn an_answer_that_says_its_length_is_as_long_as_it_says() {
    let app = streaming(kept()).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    for (path, length) in [("/sized", 6), ("/large", LARGE)] {
        let request = Request::get(path).header("host", "localhost");
        let answer = answered(host.answer(request.body(Vec::new()).unwrap())).unwrap();
        assert_eq!(answer.headers()["content-length"], length.to_string());
        assert_eq!(u64::try_from(answer.body().len()), Ok(length), "{path}");
    }
}

#[cfg(all(feature = "sse", feature = "socket"))]
#[test]
fn a_host_that_holds_a_connection_is_told_ticks_and_talked_with() {
    use lunarlight_secret::SecretText;
    use lunarlight_socket::{Received, WebSocket as _};

    let app = holding(kept()).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let ticks = host.get("/ticks").answer().unwrap();
    let wrote = "data: one\n\ndata: two\n\ndata: three\n\n";
    ticks.status(200).unwrap().text(wrote).unwrap();
    let answer = host.get("/talk").upgrading().answer().unwrap();
    answer.status(101).unwrap();
    let mut socket = answer.socket().unwrap();
    answered(socket.send(SecretText::plain("hi")))
        .unwrap()
        .unwrap();
    let said = answered(socket.receive()).unwrap().unwrap();
    assert_eq!(said, Received::Text("hi".to_owned()));
    answered(socket.finished()).unwrap();
}
