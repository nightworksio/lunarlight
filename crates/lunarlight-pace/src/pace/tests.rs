use lunarlight_http::{DynHttp, Headers, Method};
use lunarlight_port::poll_once;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::conformance::together;
use lunarlight_testkit::{ScriptedHttp, sendable};

use super::*;
use crate::testing::time;

const SECOND: Duration = Duration::from_secs(1);
const NOTES: &str = "https://api.example/notes";

fn get(url: &str) -> Request {
    Request::new(Method::Get, url.into())
}

fn answer(body: &str) -> Response {
    Response::new(200, Headers::new(), body)
}

/// A client that answers `count` requests for the notes, each with `body`.
fn answering(count: usize, body: &str) -> ScriptedHttp {
    (0..count).fold(ScriptedHttp::default(), |http, _| {
        http.answering(Method::Get, NOTES, answer(body))
    })
}

#[test]
fn a_full_bucket_lets_its_burst_go_at_once_and_then_one_each_interval() {
    let http = answering(5, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND).burst(3),
        Budget::UNLIMITED,
    );
    for _ in 0..5 {
        assert_eq!(timer.ran(pace.send(get(NOTES))).unwrap(), Ok(answer("[]")));
    }
    assert_eq!(timer.waits(), [SECOND, SECOND]);
    assert_eq!(clock.now().as_second(), 2);
    assert_eq!(pace.sent(), 5);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_no_client_sends_takes_no_turn_and_spends_nothing() {
    let http = answering(1, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND),
        Budget::UNLIMITED,
    );
    let mut held = get(NOTES);
    held.addresses = Some(Vec::new());
    let refused = timer.ran(pace.send(held.clone())).unwrap().unwrap_err();
    assert_eq!(Some(refused), held.unsendable());
    assert_eq!(pace.sent(), 0);
    assert_eq!(timer.ran(pace.send(get(NOTES))).unwrap(), Ok(answer("[]")));
    assert_eq!(timer.waits(), []);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn requests_that_arrive_together_take_their_turns_in_the_order_they_came() {
    let http = ["/a", "/b", "/c"]
        .into_iter()
        .fold(ScriptedHttp::default(), |http, path| {
            http.answering(Method::Get, format!("{NOTES}{path}"), answer(path))
        });
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND),
        Budget::UNLIMITED,
    );
    let sends = ["/a", "/b", "/c"].map(|path| pace.send(get(&format!("{NOTES}{path}"))));
    let answers = timer.ran(together(sends)).unwrap();
    assert_eq!(
        answers,
        [Ok(answer("/a")), Ok(answer("/b")), Ok(answer("/c"))]
    );
    assert_eq!(timer.waits(), [SECOND, SECOND * 2]);
    let sent: Vec<String> = http
        .sent()
        .iter()
        .map(|request| request.url.redacted())
        .collect();
    assert_eq!(
        sent,
        ["/a", "/b", "/c"].map(|path| format!("{NOTES}{path}"))
    );
    assert_eq!(clock.now().as_second(), 2);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_quiet_spell_fills_the_bucket_up_to_its_burst_and_no_further() {
    let http = answering(5, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND).burst(2),
        Budget::UNLIMITED,
    );
    for _ in 0..2 {
        assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    }
    assert_eq!(timer.waits(), []);
    clock.advance(SECOND * 10);
    for _ in 0..3 {
        assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    }
    assert_eq!(timer.waits(), [SECOND]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_clock_set_back_counts_as_no_time_and_holds_no_request_up_for_the_step() {
    let http = answering(4, "[]");
    let (clock, timer) = time();
    let every = SECOND * 10;
    let start = Timestamp::from_second(1_700_000_000).unwrap();
    clock.set(start);
    let pace = Pace::new(&http, &clock, &timer, Rate::every(every), Budget::UNLIMITED);
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    clock.set(Timestamp::from_second(1_700_000_000 - 3600).unwrap());
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    assert_eq!(timer.waits(), [every]);
    // A step forward is time that passed, as far as the bucket can tell,
    // and fills it no further than its burst.
    clock.set(
        start
            .checked_add(jiff::SignedDuration::from_hours(1))
            .unwrap(),
    );
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    assert_eq!(timer.waits(), [every]);
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    assert_eq!(timer.waits(), [every, every]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn an_interval_is_whole_milliseconds_as_backoff_s_bucket_keeps_it_rounded_up() {
    let http = answering(2, "[]");
    let (clock, timer) = time();
    let every = Duration::from_micros(1500);
    let pace = Pace::new(&http, &clock, &timer, Rate::every(every), Budget::UNLIMITED);
    let sends = (0..2).map(|_| pace.send(get(NOTES)));
    let answers = timer.ran(together(sends)).unwrap();
    assert!(answers.iter().all(Result::is_ok));
    assert_eq!(timer.waits(), [Duration::from_millis(2)]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn an_unpaced_pace_never_asks_the_timer_to_wait() {
    let http = answering(3, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(&http, &clock, &timer, Rate::UNPACED, Budget::UNLIMITED);
    let sends = (0..3).map(|_| pace.send(get(NOTES)));
    let answers = timer.ran(together(sends)).unwrap();
    assert!(answers.iter().all(Result::is_ok));
    assert_eq!(timer.waits(), []);
    assert_eq!(clock.now().as_second(), 0);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn past_its_budget_of_requests_a_request_is_refused_and_not_sent() {
    let http = answering(2, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND),
        Budget::UNLIMITED.requests(2),
    );
    assert_eq!((pace.sent(), pace.read(), pace.spent()), (0, 0, None));
    for _ in 0..2 {
        assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    }
    assert_eq!(pace.spent(), Some(BudgetError::Requests(2)));
    let refused = timer.ran(pace.send(get(NOTES))).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(refused.reason(), "the budget of 2 requests is spent");
    assert_eq!(
        refused.to_string(),
        "https://api.example/notes may not be reached: the budget of 2 requests is spent"
    );
    // Neither the client nor the timer heard of it, and it took no turn.
    assert_eq!(timer.waits(), [SECOND]);
    assert_eq!((pace.sent(), pace.read()), (2, 4));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn past_its_budget_of_bytes_a_request_is_refused_and_the_answer_that_crossed_is_kept() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, answer("abc"))
        .answering(Method::Get, NOTES, answer("defgh"));
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::UNPACED,
        Budget::UNLIMITED.bytes(5),
    );
    assert_eq!(timer.ran(pace.send(get(NOTES))).unwrap(), Ok(answer("abc")));
    assert_eq!((pace.read(), pace.spent()), (3, None));
    assert_eq!(
        timer.ran(pace.send(get(NOTES))).unwrap(),
        Ok(answer("defgh"))
    );
    assert_eq!(
        (pace.read(), pace.spent()),
        (8, Some(BudgetError::Bytes(5)))
    );
    let refused = timer.ran(pace.send(get(NOTES))).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(refused.reason(), "the budget of 5 bytes is spent");
    assert_eq!(pace.sent(), 2);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn an_answer_without_a_body_reads_nothing_and_a_request_nothing_answered_still_counts() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, answer("a longer body").within(4))
        .failing(Method::Get, NOTES, UnansweredKind::TimedOut);
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::UNPACED,
        Budget::UNLIMITED.requests(2).bytes(1),
    );
    let answered = timer.ran(pace.send(get(NOTES))).unwrap().unwrap();
    assert_eq!(answered.body, None);
    let unanswered = timer.ran(pace.send(get(NOTES))).unwrap().unwrap_err();
    assert_eq!(unanswered.unanswered(), UnansweredKind::TimedOut);
    assert_eq!((pace.sent(), pace.read()), (2, 0));
    assert_eq!(pace.spent(), Some(BudgetError::Requests(2)));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_given_up_while_it_waits_gives_back_its_count_and_its_turn() {
    let http = answering(2, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND),
        Budget::UNLIMITED.requests(2),
    );
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    assert!(poll_once(pace.send(get(NOTES))).is_pending(), "given up");
    assert_eq!(pace.sent(), 1);
    assert_eq!(pace.spent(), None);
    // The third takes the turn the second gave back, and the budget the
    // second did not spend.
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    assert_eq!(timer.waits(), [SECOND, SECOND]);
    assert_eq!(pace.sent(), 2);
    assert_eq!(http.sent().len(), 2);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_turn_a_later_request_waits_behind_is_left_empty() {
    let http = answering(2, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND),
        Budget::UNLIMITED,
    );
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    let mut second = Box::pin(pace.send(get(NOTES)));
    assert!(poll_once(second.as_mut()).is_pending());
    let mut third = Box::pin(pace.send(get(NOTES)));
    assert!(poll_once(third.as_mut()).is_pending());
    drop(second);
    assert_eq!(pace.sent(), 2);
    assert!(timer.ran(third).unwrap().is_ok());
    // The third took the turn after the second's, which stays empty.
    assert_eq!(timer.waits(), [SECOND, SECOND * 2]);
    assert_eq!(pace.sent(), 2);
    assert_eq!(http.sent().len(), 2);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_sent_keeps_its_count_and_its_turn() {
    let http = answering(2, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND),
        Budget::UNLIMITED,
    );
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    assert!(timer.ran(pace.send(get(NOTES))).unwrap().is_ok());
    assert_eq!(timer.waits(), [SECOND]);
    assert_eq!(pace.sent(), 2);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_refusal_prints_no_secret_of_the_request() {
    let http = ScriptedHttp::default();
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::UNPACED,
        Budget::UNLIMITED.requests(0),
    );
    let url = SecretText::plain("https://api.example/notes?key=")
        .and_secret(Secret::new("hunter2-secret-key".to_owned()));
    let refused = timer
        .ran(pace.send(Request::new(Method::Get, url)))
        .unwrap()
        .unwrap_err();
    for shown in [
        refused.to_string(),
        format!("{refused:?}"),
        format!("{pace:?}"),
    ] {
        assert!(!shown.contains("hunter2"), "{shown}");
    }
    assert_eq!(http.sent().len(), 0);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_pace_is_a_client_a_trait_object_and_a_future_another_thread_may_take() {
    let http = answering(2, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(&http, &clock, &timer, Rate::UNPACED, Budget::UNLIMITED);
    let erased: &dyn DynHttp = &pace;
    assert!(timer.ran(erased.send_boxed(get(NOTES))).unwrap().is_ok());
    assert!(timer.ran(sendable(pace.send(get(NOTES)))).unwrap().is_ok());
    assert_eq!(http.finish(), Ok(()));
}
