use std::future::{Future, ready};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use lunarlight_http::{DynHttp, Headers, Method, UnansweredKind};
use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, StoppedTimer, sendable};

use super::*;
use crate::Jitter;
use crate::Rate;
use crate::budget::Budget;
use crate::hint::Hint;
use crate::pace::Pace;
use crate::retry::Decision;
use crate::testing::{NOTES, answering, status, time};

const SECOND: Duration = Duration::from_secs(1);
const QUERY: &str = "https://api.example/graphql";

fn get() -> Request {
    Request::new(Method::Get, NOTES.into())
}

/// The status `retrying` answered `request` with, with the waits it took.
fn sent<H: Http>(
    retrying: &Retrying<H, &StoppedClock, &StoppedTimer>,
    timer: &StoppedTimer,
    request: Request,
) -> Result<u16, HttpError> {
    timer
        .ran(retrying.send(request))
        .unwrap()
        .map(|response| response.status)
}

#[test]
fn a_request_that_repeats_is_sent_again_after_a_failure_that_may_pass() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, status(502))
        .failing(Method::Get, NOTES, UnansweredKind::Broken)
        .answering(Method::Get, NOTES, status(200));
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
    assert_eq!(sent(&retrying, &timer, get()), Ok(200));
    assert_eq!(timer.waits(), [SECOND, SECOND * 2]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_that_timed_out_is_not_sent_again_and_one_that_never_connected_is() {
    let http = ScriptedHttp::default()
        .failing(Method::Get, NOTES, UnansweredKind::Unconnected)
        .failing(Method::Get, NOTES, UnansweredKind::TimedOut);
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
    let error = sent(&retrying, &timer, get()).unwrap_err();
    assert_eq!(error.unanswered(), UnansweredKind::TimedOut);
    assert_eq!(error.attempts(), 2);
    assert_eq!(timer.waits(), [SECOND]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_that_timed_out_is_sent_again_a_second_two_and_four_apart_where_asked() {
    let http = (0..3)
        .fold(ScriptedHttp::default(), |http, _| {
            http.failing(Method::Get, NOTES, UnansweredKind::TimedOut)
        })
        .answering(Method::Get, NOTES, status(200));
    let (clock, timer) = time();
    let asked = Retry {
        attempts: 4,
        timed_out: true,
        ..Retry::STANDARD
    };
    let retrying = Retrying::new(&http, &clock, &timer, asked);
    assert_eq!(sent(&retrying, &timer, get()), Ok(200));
    assert_eq!(timer.waits(), [SECOND, SECOND * 2, SECOND * 4]);
    assert_eq!(http.finish(), Ok(()));

    // Once its tries run out, it says how many there were; and a request
    // that does not repeat is sent once all the same.
    let http = (0..4).fold(ScriptedHttp::default(), |http, _| {
        http.failing(Method::Get, NOTES, UnansweredKind::TimedOut)
    });
    let retrying = Retrying::new(&http, &clock, &timer, asked);
    let error = sent(&retrying, &timer, get()).unwrap_err();
    assert_eq!(error.unanswered(), UnansweredKind::TimedOut);
    assert_eq!(error.attempts(), 4);
    assert_eq!(http.finish(), Ok(()));
    let http = ScriptedHttp::default().failing(Method::Post, NOTES, UnansweredKind::TimedOut);
    let retrying = Retrying::new(&http, &clock, &timer, asked);
    let post = Request::new(Method::Post, NOTES.into());
    assert!(sent(&retrying, &timer, post).is_err());
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_that_does_not_repeat_is_sent_once() {
    let http = ScriptedHttp::default().answering(Method::Post, NOTES, status(503));
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
    let post = Request::new(Method::Post, NOTES.into());
    assert_eq!(sent(&retrying, &timer, post), Ok(503));
    assert_eq!(timer.waits(), []);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_retrying_client_with_no_timer_sends_each_request_once_and_reads_nothing_for_a_wait() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    let (_, timer) = time();
    let reads = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&reads);
    let once = |http| {
        let counted = Arc::clone(&counted);
        Retrying::once(http)
            .hinted(Hint::seconds(["retry_after"]))
            .until_read(move || {
                counted.fetch_add(1, Ordering::SeqCst);
                None
            })
            .jittered(Jitter::TENTH, FakeRandom::of([]))
    };
    let http = answering(&[503]);
    assert_eq!(sent(&once(&http), &timer, get()), Ok(503));
    assert_eq!(http.finish(), Ok(()));
    let http = ScriptedHttp::default().failing(Method::Get, NOTES, UnansweredKind::Unconnected);
    let error = sent(&once(&http), &timer, get()).unwrap_err();
    assert_eq!(error.attempts(), 1);
    assert_eq!(http.finish(), Ok(()));
    let named = Response::new(429, Headers::received([("Retry-After", "1")]), "");
    let http = ScriptedHttp::default().answering(Method::Get, NOTES, named);
    assert_eq!(sent(&once(&http), &timer, get()), Ok(429));
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(timer.waits(), []);
    assert_eq!(reads.load(Ordering::SeqCst), 0);
    let shown = format!(
        "{:?}",
        Retrying::<_, &StoppedClock, &StoppedTimer>::once(())
    );
    assert!(
        shown.starts_with("Retrying { client: (), time: None, decision: Retry { attempts: 1,"),
        "{shown}"
    );
}

#[test]
fn a_request_said_to_be_repeatable_is_sent_again_whatever_its_method() {
    let http = ScriptedHttp::default()
        .answering(Method::Post, QUERY, status(503))
        .answering(Method::Post, QUERY, status(200));
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
    let query = Request::new(Method::Post, QUERY.into())
        .body("{}")
        .repeatable();
    assert_eq!(sent(&retrying, &timer, query), Ok(200));
    assert_eq!(timer.waits(), [SECOND]);
    let bodies: Vec<Vec<u8>> = http.sent().into_iter().map(|sent| sent.body).collect();
    assert_eq!(bodies, [b"{}".to_vec(), b"{}".to_vec()]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn once_its_tries_run_out_the_last_answer_is_the_answer() {
    let http = answering(&[503, 503, 503]);
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
    assert_eq!(sent(&retrying, &timer, get()), Ok(503));
    assert_eq!(timer.waits(), [SECOND, SECOND * 2]);
    assert_eq!(http.finish(), Ok(()));

    let never = answering(&[503]);
    let retrying = Retrying::new(&never, &clock, &timer, Retry::NEVER);
    assert_eq!(sent(&retrying, &timer, get()), Ok(503));
    assert_eq!(never.finish(), Ok(()));
}

#[test]
fn a_request_nothing_ever_answered_says_how_many_times_it_was_sent() {
    let http = (0..3).fold(ScriptedHttp::default(), |http, _| {
        http.failing(Method::Get, NOTES, UnansweredKind::Unconnected)
    });
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
    let error = sent(&retrying, &timer, get()).unwrap_err();
    assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
    assert_eq!(error.attempts(), 3);
    assert_eq!(http.finish(), Ok(()));
}

/// A client whose every answer is a failure it already tried `attempts`
/// times to get past.
struct Tried {
    unanswered: UnansweredKind,
    attempts: u32,
}

impl Http for Tried {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let error = HttpError::new(self.unanswered, &request.url, "it tried").after(self.attempts);
        ready(Err(error))
    }
}

#[test]
fn a_failure_not_sent_again_is_handed_on_as_it_came() {
    let (clock, timer) = time();
    for (unanswered, retry) in [
        (UnansweredKind::Refused, Retry::STANDARD),
        (UnansweredKind::TimedOut, Retry::STANDARD),
        (UnansweredKind::Broken, Retry::NEVER),
    ] {
        let tried = Tried {
            unanswered,
            attempts: 5,
        };
        let retrying = Retrying::new(&tried, &clock, &timer, retry);
        let error = sent(&retrying, &timer, get()).unwrap_err();
        assert_eq!(error.attempts(), 5, "{unanswered:?}");
    }
    assert_eq!(timer.waits(), []);
}

#[test]
fn no_wait_is_taken_that_ends_at_or_past_the_deadline() {
    let start = Timestamp::from_second(1_700_000_000).unwrap();
    let at = |seconds| {
        start
            .checked_add(SignedDuration::from_secs(seconds))
            .unwrap()
    };
    // Each run is answered `sends` times, and is to ask no more and no less.
    let run = |deadline: Option<Timestamp>, sends: usize| {
        let http = answering(&[503; 3][..sends]);
        let clock = StoppedClock::at(start);
        let timer = StoppedTimer::new(&clock);
        let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
        let retrying = match deadline {
            Some(deadline) => retrying.until(deadline),
            None => retrying,
        };
        assert_eq!(sent(&retrying, &timer, get()), Ok(503));
        assert_eq!(http.finish(), Ok(()), "{deadline:?}");
        timer.waits()
    };
    assert_eq!(run(None, 3), [SECOND, SECOND * 2]);
    assert_eq!(run(Some(at(4)), 3), [SECOND, SECOND * 2]);
    // The second wait would end as the run is to stop.
    assert_eq!(run(Some(at(3)), 2), [SECOND]);
    assert_eq!(run(Some(at(2)), 2), [SECOND]);
    assert_eq!(run(Some(at(1)), 1), []);
    assert_eq!(run(Some(start), 1), []);
}

#[test]
fn a_deadline_read_from_a_source_is_read_again_before_each_wait() {
    use std::sync::{Arc, Mutex};

    let start = Timestamp::from_second(1_700_000_000).unwrap();
    let at = |seconds| {
        start
            .checked_add(SignedDuration::from_secs(seconds))
            .unwrap()
    };
    // What the source answers from each moment on, as runs come and go,
    // and how many times the run is answered, which it asks no more and no
    // less.
    let run = |from: Vec<(i64, Option<Timestamp>)>, sends: usize| {
        let http = answering(&[503; 3][..sends]);
        let clock = StoppedClock::at(start);
        let timer = StoppedTimer::new(&clock);
        let reads = Arc::new(Mutex::new(0_u32));
        let (read, counted) = (clock.clone(), Arc::clone(&reads));
        let retrying =
            Retrying::new(&http, &clock, &timer, Retry::STANDARD).until_read(move || {
                *counted.lock().unwrap() += 1;
                let passed = read.now().duration_since(start).as_secs();
                from.iter()
                    .rev()
                    .find(|(since, _)| *since <= passed)
                    .and_then(|(_, deadline)| *deadline)
            });
        assert_eq!(sent(&retrying, &timer, get()), Ok(503));
        assert_eq!(http.finish(), Ok(()));
        let reads = *reads.lock().unwrap();
        (timer.waits(), reads)
    };
    assert_eq!(run(vec![], 3), (vec![SECOND, SECOND * 2], 2));
    // A run that must end soon starts after the first wait.
    assert_eq!(run(vec![(0, None), (1, Some(at(2)))], 2), (vec![SECOND], 2));
    // The run that bound the first wait ends after it.
    assert_eq!(
        run(vec![(0, Some(at(2))), (1, None)], 3),
        (vec![SECOND, SECOND * 2], 2)
    );
    // An earlier one comes to bound the second.
    assert_eq!(
        run(vec![(0, Some(at(10))), (1, Some(at(3)))], 2),
        (vec![SECOND], 2)
    );
    assert_eq!(run(vec![(0, Some(start))], 1), (vec![], 1));
}

#[test]
fn the_last_deadline_set_is_the_one_read() {
    let start = Timestamp::from_second(1_700_000_000).unwrap();
    let clock = StoppedClock::at(start);
    let timer = StoppedTimer::new(&clock);
    let http = answering(&[503, 503, 503]);
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD)
        .until(start)
        .until_read(|| None);
    assert_eq!(format!("{:?}", retrying.deadline), "Read(..)");
    assert_eq!(sent(&retrying, &timer, get()), Ok(503));
    assert_eq!(http.sent().len(), 3);
    let http = answering(&[503]);
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD)
        .until_read(|| None)
        .until(start);
    assert_eq!(format!("{:?}", retrying.deadline), format!("At({start:?})"));
    assert_eq!(sent(&retrying, &timer, get()), Ok(503));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_wait_too_long_to_reach_the_deadline_by_is_not_taken() {
    let http = answering(&[503]);
    let (clock, timer) = time();
    let endless = Retry {
        attempts: 2,
        wait: Duration::MAX,
        longest: Duration::MAX,
        ..Retry::STANDARD
    };
    let retrying = Retrying::new(&http, &clock, &timer, endless).until(Timestamp::MAX);
    assert_eq!(sent(&retrying, &timer, get()), Ok(503));
    assert_eq!(http.finish(), Ok(()));
    // A wait that fits, from a moment so late no wait can be added to it.
    let late = StoppedClock::at(Timestamp::MAX);
    let http = answering(&[503]);
    let retrying = Retrying::new(&http, &late, &timer, Retry::STANDARD).until(Timestamp::MAX);
    assert_eq!(sent(&retrying, &timer, get()), Ok(503));
    assert_eq!(timer.waits(), []);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_wait_an_answer_s_body_names_is_read_through_the_hints_it_was_given() {
    let limited = Response::new(429, Headers::new(), r#"{"retry_after": 3}"#);
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, limited.clone())
        .answering(Method::Get, NOTES, status(200));
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD)
        .hinted(Hint::millis(["retry_after_ms"]))
        .hinted(Hint::seconds(["retry_after"]));
    assert_eq!(sent(&retrying, &timer, get()), Ok(200));
    assert_eq!(timer.waits(), [SECOND * 3]);

    // Without them, a rate limit that names no wait elsewhere is the answer.
    let http = ScriptedHttp::default().answering(Method::Get, NOTES, limited);
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
    assert_eq!(sent(&retrying, &timer, get()), Ok(429));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn each_sending_counts_against_a_budget_inside_and_its_refusal_is_not_sent_again() {
    let http = answering(&[503]);
    let (clock, timer) = time();
    let pace = Pace::new(
        &http,
        &clock,
        &timer,
        Rate::UNPACED,
        Budget::UNLIMITED.requests(1),
    );
    let retrying = Retrying::new(&pace, &clock, &timer, Retry::STANDARD);
    let error = sent(&retrying, &timer, get()).unwrap_err();
    assert_eq!(error.unanswered(), UnansweredKind::Refused);
    assert_eq!(error.attempts(), 2);
    assert_eq!(timer.waits(), [SECOND]);
    assert_eq!(pace.sent(), 1);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_retrying_client_is_a_client_a_trait_object_and_a_future_another_thread_may_take() {
    let http = answering(&[200, 200]);
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
    let erased: &dyn DynHttp = &retrying;
    assert!(timer.ran(erased.send_boxed(get())).unwrap().is_ok());
    assert!(timer.ran(sendable(retrying.send(get()))).unwrap().is_ok());
    let shown = format!("{retrying:?}");
    assert!(shown.starts_with("Retrying { client: "), "{shown}");
    assert!(shown.contains("hints: [], deadline: None"), "{shown}");
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_wait_it_chose_is_moved_by_a_draw_and_held_to_the_longest() {
    let http = answering(&[503, 503, 503, 200]);
    let (clock, timer) = time();
    let retry = Retry {
        attempts: 4,
        wait: SECOND,
        longest: Duration::from_millis(4_100),
        ..Retry::STANDARD
    };
    // Drawn: the least, the middle and the most.
    let random = FakeRandom::of([0x00, 0x00, 0x80, 0x00, 0xFF, 0xFF]);
    let all = Jitter::percent(100).unwrap();
    let retrying = Retrying::new(&http, &clock, &timer, retry).jittered(all, random);
    assert_eq!(sent(&retrying, &timer, get()), Ok(200));
    assert_eq!(
        timer.waits(),
        [Duration::ZERO, SECOND * 2, Duration::from_millis(4_100)]
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_wait_the_answer_named_is_not_moved_and_no_draw_is_made_for_it() {
    let named = Response::new(503, Headers::received([("Retry-After", "3")]), "");
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, named)
        .answering(Method::Get, NOTES, status(503))
        .answering(Method::Get, NOTES, status(200));
    let (clock, timer) = time();
    let random = FakeRandom::of([0x00, 0x00]);
    let retrying =
        Retrying::new(&http, &clock, &timer, Retry::STANDARD).jittered(Jitter::TENTH, random);
    assert_eq!(sent(&retrying, &timer, get()), Ok(200));
    // The named three seconds, then two less a tenth, by the one draw.
    assert_eq!(timer.waits(), [SECOND * 3, Duration::from_millis(1_800)]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_draw_that_cannot_be_made_leaves_the_wait_as_it_was() {
    let http = answering(&[503, 200]);
    let (clock, timer) = time();
    let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD)
        .jittered(Jitter::TENTH, FakeRandom::of([0x00]));
    assert_eq!(sent(&retrying, &timer, get()), Ok(200));
    assert_eq!(timer.waits(), [SECOND]);
    let shown = format!("{retrying:?}");
    assert!(
        shown.contains("jitter: Some(Jittering { jitter: Jitter(10), .. })"),
        "{shown}"
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_moved_wait_is_held_to_the_deadline() {
    let start = Timestamp::from_second(1_700_000_000).unwrap();
    let deadline = start.checked_add(SignedDuration::from_secs(1)).unwrap();
    // Each run is answered with `statuses`, which it asks for each of.
    let run = |draw: [u8; 2], statuses: &[u16]| {
        let http = answering(statuses);
        let clock = StoppedClock::at(start);
        let timer = StoppedTimer::new(&clock);
        let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD)
            .until(deadline)
            .jittered(Jitter::TENTH, FakeRandom::of(draw));
        let answer = sent(&retrying, &timer, get());
        assert_eq!(http.finish(), Ok(()));
        (answer, timer.waits())
    };
    assert_eq!(
        run([0x00, 0x00], &[503, 200]),
        (Ok(200), vec![Duration::from_millis(900)])
    );
    assert_eq!(run([0x80, 0x00], &[503]), (Ok(503), vec![]));
}

/// `Retry::STANDARD`'s rule, but for an answer whose body was too long to
/// read, which is not asked again; it counts each time it is asked.
struct ReadAnswers(Arc<AtomicU32>);

impl Decision for ReadAnswers {
    fn decide(
        &self,
        sent: u32,
        answer: &Result<Response, HttpError>,
        hints: &[Hint],
    ) -> Option<Wait> {
        self.0.fetch_add(1, Ordering::Relaxed);
        match answer {
            Ok(response) if response.body.is_none() => None,
            _ => Retry::STANDARD.decide(sent, answer, hints),
        }
    }
}

#[test]
fn a_decision_of_the_caller_s_is_asked_of_every_sending_in_place_of_a_retry() {
    let unread = Response::new(503, Headers::new(), "a page of apology").within(4);
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, status(503))
        .answering(Method::Get, NOTES, unread);
    let (clock, timer) = time();
    let asked = Arc::new(AtomicU32::new(0));
    let decision = ReadAnswers(Arc::clone(&asked));
    let retrying = Retrying::deciding(&http, &clock, &timer, decision);
    let answer = timer
        .ran(retrying.send(get()))
        .unwrap()
        .map(|response| response.body);
    assert_eq!(answer, Ok(None));
    assert_eq!(timer.waits(), [SECOND]);
    assert_eq!(asked.load(Ordering::Relaxed), 2);
    assert_eq!(http.finish(), Ok(()));
    // A request that does not repeat is sent once, and nothing is asked.
    let post = ScriptedHttp::default().answering(Method::Post, NOTES, status(503));
    let asked = Arc::new(AtomicU32::new(0));
    let retrying = Retrying::deciding(&post, &clock, &timer, ReadAnswers(Arc::clone(&asked)));
    let once = timer
        .ran(retrying.send(Request::new(Method::Post, NOTES.into())))
        .unwrap();
    assert_eq!(once.map(|response| response.status), Ok(503));
    assert_eq!(asked.load(Ordering::Relaxed), 0);
    assert_eq!(post.finish(), Ok(()));
}

/// A decision that waits as it is told, whatever the answer, until its
/// waits run out.
struct Waits(Vec<Wait>);

impl Decision for Waits {
    fn decide(&self, sent: u32, _: &Result<Response, HttpError>, _: &[Hint]) -> Option<Wait> {
        self.0.get(usize::try_from(sent).ok()?).copied()
    }
}

#[test]
fn a_wait_the_caller_s_decision_chose_is_moved_and_held_to_its_longest_and_a_named_one_is_not() {
    let http = answering(&[503, 503, 503, 200]);
    let (clock, timer) = time();
    let waits = Waits(vec![
        Wait::Named(SECOND * 10),
        Wait::Chosen {
            after: SECOND,
            longest: SECOND * 2,
        },
        // Longer than its longest: held to it.
        Wait::Chosen {
            after: SECOND * 5,
            longest: SECOND * 3,
        },
    ]);
    // The most a draw can be, for each wait it chose: each moved up by a
    // tenth, less a millisecond.
    let random = FakeRandom::of([0xFF; 4]);
    let retrying = Retrying::deciding(&http, &clock, &timer, waits).jittered(Jitter::TENTH, random);
    assert_eq!(sent(&retrying, &timer, get()), Ok(200));
    assert_eq!(
        timer.waits(),
        [SECOND * 10, Duration::from_millis(1_099), SECOND * 3]
    );
    assert_eq!(http.finish(), Ok(()));
    let shown = format!("{retrying:?}");
    assert!(shown.contains("decision: Decision { .. }"), "{shown}");
    let standard = format!(
        "{:?}",
        Retrying::new(&http, &clock, &timer, Retry::STANDARD)
    );
    assert!(
        standard.contains("decision: Retry { attempts: 3,"),
        "{standard}"
    );
}

#[test]
fn a_retrying_client_with_no_clock_waits_through_its_timer_and_sends_again_as_one_with_a_clock() {
    let named = Response::new(503, Headers::received([("Retry-After", "3")]), "");
    let run = |with_clock: bool| {
        let (clock, timer) = time();
        let mut answers = Vec::new();
        for (http, request) in [
            (answering(&[503, 503, 503]), get()),
            (
                (0..3).fold(ScriptedHttp::default(), |http, _| {
                    http.failing(Method::Get, NOTES, UnansweredKind::Broken)
                }),
                get(),
            ),
            (
                ScriptedHttp::default()
                    .answering(Method::Get, NOTES, named.clone())
                    .answering(Method::Get, NOTES, status(200)),
                get(),
            ),
            (
                ScriptedHttp::default().answering(Method::Post, NOTES, status(503)),
                Request::new(Method::Post, NOTES.into()),
            ),
        ] {
            let answer = if with_clock {
                let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
                timer.ran(retrying.send(request)).unwrap()
            } else {
                let retrying = Retrying::without_clock(&http, &timer, Retry::STANDARD);
                timer.ran(retrying.send(request)).unwrap()
            };
            let answer = answer
                .map(|response| response.status)
                .map_err(|error| (error.unanswered(), error.attempts()));
            answers.push((answer, http.sent().len()));
            assert_eq!(http.finish(), Ok(()));
        }
        (answers, timer.waits())
    };
    let without = run(false);
    assert_eq!(without, run(true));
    assert_eq!(
        without,
        (
            vec![
                (Ok(503), 3),
                (Err((UnansweredKind::Broken, 3)), 3),
                (Ok(200), 2),
                (Ok(503), 1),
            ],
            vec![SECOND, SECOND * 2, SECOND, SECOND * 2, SECOND * 3],
        )
    );
}

#[test]
fn a_retrying_client_with_no_clock_reads_hints_and_moves_its_waits() {
    let limited = Response::new(429, Headers::new(), r#"{"retry_after": 3}"#);
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, limited)
        .answering(Method::Get, NOTES, status(503))
        .answering(Method::Get, NOTES, status(200));
    let (_, timer) = time();
    let retrying = Retrying::without_clock(&http, &timer, Retry::STANDARD)
        .hinted(Hint::seconds(["retry_after"]))
        .jittered(Jitter::TENTH, FakeRandom::of([0x00, 0x00]));
    let answer = timer
        .ran(retrying.send(get()))
        .unwrap()
        .map(|response| response.status);
    assert_eq!(answer, Ok(200));
    // The named three seconds, then two less a tenth, by the one draw.
    assert_eq!(timer.waits(), [SECOND * 3, Duration::from_millis(1_800)]);
    assert_eq!(http.finish(), Ok(()));
    let shown = format!("{:?}", Retrying::without_clock((), (), Retry::NEVER));
    assert!(
        shown.starts_with("Retrying { client: (), time: Some(Time { clock: NoClock, timer: () }),"),
        "{shown}"
    );
    assert!(shown.contains("deadline: None"), "{shown}");
}

/// A decision that sends every request again at once, whatever it came to.
struct Endless;

impl Decision for Endless {
    fn decide(&self, _: u32, _: &Result<Response, HttpError>, _: &[Hint]) -> Option<Wait> {
        Some(Wait::Named(Duration::ZERO))
    }
}

#[test]
fn no_request_is_sent_more_than_the_most_times_whatever_the_decision_says() {
    let most = usize::try_from(MOST_SENDINGS).unwrap();
    let http = answering(&vec![503; most]);
    let (clock, timer) = time();
    let retrying = Retrying::deciding(&http, &clock, &timer, Endless);
    assert_eq!(sent(&retrying, &timer, get()), Ok(503));
    assert_eq!(timer.waits().len(), most - 1);
    assert_eq!(http.finish(), Ok(()));
    let unanswered = (0..most).fold(ScriptedHttp::default(), |http, _| {
        http.failing(Method::Get, NOTES, UnansweredKind::Broken)
    });
    let (_, timer) = time();
    let retrying = Retrying::deciding_without_clock(&unanswered, &timer, Endless);
    let error = timer.ran(retrying.send(get())).unwrap().unwrap_err();
    assert_eq!(error.attempts(), MOST_SENDINGS);
    assert_eq!(unanswered.finish(), Ok(()));
}

#[test]
fn a_decision_of_the_caller_s_with_no_clock_waits_as_one_with_a_clock_does() {
    let waits = || {
        Waits(vec![
            Wait::Named(SECOND * 10),
            Wait::Chosen {
                after: SECOND,
                longest: SECOND * 2,
            },
        ])
    };
    let (clock, timer) = time();
    let http = answering(&[503, 503, 200]);
    let retrying = Retrying::deciding(&http, &clock, &timer, waits());
    assert_eq!(
        timer
            .ran(retrying.send(get()))
            .unwrap()
            .map(|response| response.status),
        Ok(200)
    );
    let with_clock = timer.waits();
    let (_, timer) = time();
    let http = answering(&[503, 503, 200]);
    let retrying = Retrying::deciding_without_clock(&http, &timer, waits());
    assert_eq!(
        timer
            .ran(retrying.send(get()))
            .unwrap()
            .map(|response| response.status),
        Ok(200)
    );
    assert_eq!(timer.waits(), with_clock);
    assert_eq!(timer.waits(), [SECOND * 10, SECOND]);
    assert_eq!(http.finish(), Ok(()));
    let shown = format!("{retrying:?}");
    assert!(shown.contains("clock: NoClock"), "{shown}");
    assert!(shown.contains("decision: Decision { .. }"), "{shown}");
}
