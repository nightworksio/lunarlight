use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

use lunarlight_http::{DynHttp, Headers, Method};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::{FakeClock, FakeTimer, ScriptedHttp};

use super::*;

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

/// A clock at the epoch, and a timer whose waits move it.
fn time() -> (FakeClock, FakeTimer) {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    (clock, timer)
}

/// What `work` answers, with every wait in it let pass on fake time.
fn ran<F: Future>(timer: &FakeTimer, work: F) -> F::Output {
    let mut work = pin!(timer.run(work));
    let mut context = Context::from_waker(Waker::noop());
    for _ in 0..1000 {
        if let Poll::Ready(answer) = work.as_mut().poll(&mut context) {
            return answer;
        }
    }
    panic!("the work never ended")
}

/// Every one of `works`, run side by side, with their answers in order.
async fn all<F: Future>(works: Vec<F>) -> Vec<F::Output> {
    let mut works: Vec<Pin<Box<F>>> = works.into_iter().map(Box::pin).collect();
    let mut answers: Vec<Option<F::Output>> = works.iter().map(|_| None).collect();
    poll_fn(|context| {
        for (work, answer) in works.iter_mut().zip(answers.iter_mut()) {
            if answer.is_none()
                && let Poll::Ready(done) = work.as_mut().poll(context)
            {
                *answer = Some(done);
            }
        }
        if answers.iter().all(Option::is_some) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    answers.into_iter().flatten().collect()
}

fn sendable<T: Send>(value: T) -> T {
    value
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
        assert_eq!(ran(&timer, pace.send(get(NOTES))), Ok(answer("[]")));
    }
    assert_eq!(timer.waits(), [SECOND, SECOND]);
    assert_eq!(clock.now().as_second(), 2);
    assert_eq!(pace.sent(), 5);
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
    let answers = ran(&timer, all(sends.into()));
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
        assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    }
    assert_eq!(timer.waits(), []);
    clock.advance(SECOND * 10);
    for _ in 0..3 {
        assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    }
    assert_eq!(timer.waits(), [SECOND]);
}

#[test]
fn a_clock_set_back_counts_as_no_time_and_holds_no_request_up_for_the_step() {
    let http = answering(4, "[]");
    let (clock, timer) = time();
    let every = SECOND * 10;
    let start = Timestamp::from_second(1_700_000_000).unwrap();
    clock.set(start);
    let pace = Pace::new(&http, &clock, &timer, Rate::every(every), Budget::UNLIMITED);
    assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    clock.set(Timestamp::from_second(1_700_000_000 - 3600).unwrap());
    assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    assert_eq!(timer.waits(), [every]);
    // A step forward is time that passed, as far as the bucket can tell,
    // and fills it no further than its burst.
    clock.set(
        start
            .checked_add(jiff::SignedDuration::from_hours(1))
            .unwrap(),
    );
    assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    assert_eq!(timer.waits(), [every]);
    assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    assert_eq!(timer.waits(), [every, every]);
}

#[test]
fn an_unpaced_pace_never_asks_the_timer_to_wait() {
    let http = answering(3, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(&http, &clock, &timer, Rate::UNPACED, Budget::UNLIMITED);
    let sends = (0..3).map(|_| pace.send(get(NOTES))).collect();
    let answers = ran(&timer, all(sends));
    assert!(answers.iter().all(Result::is_ok));
    assert_eq!(timer.waits(), []);
    assert_eq!(clock.now().as_second(), 0);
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
        assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    }
    assert_eq!(pace.spent(), Some(Spent::Requests(2)));
    let refused = ran(&timer, pace.send(get(NOTES))).unwrap_err();
    assert_eq!(refused.unanswered(), Unanswered::Refused);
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
    assert_eq!(ran(&timer, pace.send(get(NOTES))), Ok(answer("abc")));
    assert_eq!((pace.read(), pace.spent()), (3, None));
    assert_eq!(ran(&timer, pace.send(get(NOTES))), Ok(answer("defgh")));
    assert_eq!((pace.read(), pace.spent()), (8, Some(Spent::Bytes(5))));
    let refused = ran(&timer, pace.send(get(NOTES))).unwrap_err();
    assert_eq!(refused.unanswered(), Unanswered::Refused);
    assert_eq!(refused.reason(), "the budget of 5 bytes is spent");
    assert_eq!(pace.sent(), 2);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn an_answer_without_a_body_reads_nothing_and_a_request_nothing_answered_still_counts() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, answer("a longer body").within(4))
        .failing(Method::Get, NOTES, Unanswered::TimedOut);
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::UNPACED,
        Budget::UNLIMITED.requests(2).bytes(1),
    );
    let answered = ran(&timer, pace.send(get(NOTES))).unwrap();
    assert_eq!(answered.body, None);
    let unanswered = ran(&timer, pace.send(get(NOTES))).unwrap_err();
    assert_eq!(unanswered.unanswered(), Unanswered::TimedOut);
    assert_eq!((pace.sent(), pace.read()), (2, 0));
    assert_eq!(pace.spent(), Some(Spent::Requests(2)));
}

#[test]
fn a_request_given_up_while_it_waits_keeps_its_turn_and_its_count() {
    let http = answering(2, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::every(SECOND),
        Budget::UNLIMITED,
    );
    assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    {
        let mut given_up = pin!(pace.send(get(NOTES)));
        let polled = given_up
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
        assert!(polled.is_pending());
    }
    assert!(ran(&timer, pace.send(get(NOTES))).is_ok());
    assert_eq!(timer.waits(), [SECOND, SECOND * 2]);
    assert_eq!(pace.sent(), 3);
    assert_eq!(http.sent().len(), 2);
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
        .then_secret(Secret::new("hunter2-secret-key".to_owned()));
    let refused = ran(&timer, pace.send(Request::new(Method::Get, url))).unwrap_err();
    for shown in [
        refused.to_string(),
        format!("{refused:?}"),
        format!("{pace:?}"),
    ] {
        assert!(!shown.contains("hunter2"), "{shown}");
    }
    assert_eq!(http.sent().len(), 0);
}

#[test]
fn a_pace_is_a_client_a_trait_object_and_a_future_another_thread_may_take() {
    let http = answering(2, "[]");
    let (clock, timer) = time();
    let pace = Pace::new(&http, &clock, &timer, Rate::UNPACED, Budget::UNLIMITED);
    let erased: &dyn DynHttp = &pace;
    assert!(ran(&timer, erased.send_boxed(get(NOTES))).is_ok());
    assert!(ran(&timer, sendable(pace.send(get(NOTES)))).is_ok());
    assert_eq!(http.finish(), Ok(()));
}
