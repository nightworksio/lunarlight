//! One sent again that waits for the first, work that goes on once its client
//! went away, refusals given again, and what a caller's key is held to.

use std::future::poll_fn;
use std::num::NonZeroUsize;
use std::task::Poll;

use lunarlight_port::{all, poll_once};
use lunarlight_testkit::StoppedTimer;

use super::*;
use crate::{Lasting, Later, Logger, Reader, Then, Wake};

/// How long the tests' work takes, where it takes any.
const TAKES: Duration = Duration::from_secs(3);

impl Bench {
    /// A timer that waits for the bench's clock.
    pub(super) fn timer(&self) -> StoppedTimer {
        StoppedTimer::new(&self.clock)
    }

    /// The payment, with the timer its host hands it over with.
    pub(super) fn timed(&self) -> Request<Vec<u8>> {
        let mut request = payment();
        let waits = Waits(Arc::new(self.timer()));
        request.extensions_mut().insert(waits);
        request
    }

    /// An application whose `/work` takes [`TAKES`] and then answers as
    /// `answer` does, told how often the work was begun.
    pub(super) fn slow<A: Answer + Send + 'static>(
        &self,
        idempotent: Idempotent,
        answer: fn(usize) -> A,
    ) -> App<()> {
        let (done, timer) = (Arc::clone(&self.done), self.timer());
        let work = move || {
            let (before, timer) = (done.fetch_add(1, Ordering::SeqCst), timer.clone());
            async move {
                timer.sleep(TAKES).await;
                answer(before.saturating_add(1))
            }
        };
        let group = Group::new("/work").idempotent(idempotent);
        let app = App::new(()).random(FakeRandom::seeded(2));
        app.group(group, |app| app.post("", work)).unwrap()
    }

    /// What each of `apps` answers to the payment, sent to each in turn and all
    /// under way together.
    pub(super) fn together(&self, apps: &[&App<()>]) -> Vec<Response> {
        let answers = Mutex::new(Vec::new());
        let sent = apps.iter().enumerate().map(|(at, app)| {
            let (answers, request) = (&answers, self.timed());
            let work: Boxed<'_, ()> = Box::pin(async move {
                let answer = app.answer(request).await;
                answers.lock().unwrap().push((at, answer));
            });
            work
        });
        self.timer().ran(all(sent.collect())).unwrap();
        let mut answers = answers.into_inner().unwrap();
        answers.sort_by_key(|(at, _)| *at);
        answers.into_iter().map(|(_, answer)| answer).collect()
    }
}

/// What is said of an idempotency key in `lines`.
fn said(lines: &Mutex<Vec<Line>>) -> Vec<String> {
    let lines = lines.lock().unwrap();
    let texts = lines.iter().map(|line| line.text().to_owned());
    texts.filter(|text| text.contains("idempotency")).collect()
}

/// A bound of one piece of work left.
fn one_place() -> Later {
    Later::new(NonZeroUsize::MIN)
}

#[test]
fn one_sent_again_waits_for_the_first_and_is_given_its_answer() {
    let bench = Bench::default();
    let app = bench.slow(bench.idempotent().waiting(WORKING), |times| {
        format!("receipt {times}")
    });
    let answers = bench.together(&[&app, &app]);
    assert_eq!(bench.times(), 1);
    for answer in answers {
        assert_eq!(answer.body(), b"receipt 1");
    }
}

#[test]
fn one_sent_to_another_process_waits_for_the_first_over_their_store() {
    let bench = Bench::default();
    let process = |seed, answer: fn(usize) -> &'static str| {
        bench.slow(bench.process(seed).waiting(WORKING), answer)
    };
    let (one, other) = (process(1, |_| "the first"), process(2, |_| "the other"));
    let answers = bench.together(&[&one, &other]);
    assert_eq!(bench.times(), 1);
    for answer in answers {
        assert_eq!(answer.body(), b"the first");
    }
}

#[test]
fn one_sent_again_waits_no_longer_than_its_group_says() {
    let bench = Bench::default();
    let waiting = bench.idempotent().waiting(Duration::from_millis(2_000));
    let app = bench.slow(waiting, |_| "done");
    let answers = bench.together(&[&app, &app]);
    assert_eq!(answers[0].body(), b"done");
    assert_eq!(refusal(&answers[1]), refused(409, "busy"));
    assert_eq!(answers[1].headers()[RETRY_AFTER], "58");
    let waits: Vec<u128> = bench
        .timer()
        .waits()
        .iter()
        .map(Duration::as_millis)
        .collect();
    // The first two are the work's own and that of its key, which is held for longer
    // after a third of a day; and the last is what was left.
    assert_eq!(waits, [3_000, 28_800_000, 50, 100, 200, 400, 800, 450]);
}

#[test]
fn one_that_waits_is_carried_out_where_the_first_did_nothing() {
    let bench = Bench::default();
    let app = bench.slow(bench.idempotent().waiting(WORKING), |times| {
        if times == 1 {
            Err(Refusal::Text)
        } else {
            Ok("done")
        }
    });
    let answers = bench.together(&[&app, &app]);
    assert_eq!(answers[0].status(), StatusCode::BAD_REQUEST);
    assert_eq!(answers[1].body(), b"done");
    assert_eq!(bench.times(), 2);
}

#[test]
fn a_first_that_never_ends_is_waited_for_as_long_as_its_work_may_take() {
    let bench = Bench::default();
    let process = |seed| bench.process(seed).waiting(WORKING * 2);
    let never = std::future::pending::<&'static str>;
    let group = Group::new("/work").idempotent(process(1));
    let app = App::new(())
        .group(group, |app| app.post("", never))
        .unwrap();
    // Its process stopped, or its client went away.
    assert!(poll_once(app.answer(bench.timed())).is_pending());
    let app = bench.app(process(2), |_| "done");
    let answers = bench.together(&[&app]);
    assert_eq!(refusal(&answers[0]), refused(409, "unsettled"));
    assert_eq!(bench.times(), 0);
    // But for the wait of the first's own key.
    let waits = bench.timer().waits();
    let waited: Duration = waits.iter().filter(|wait| **wait < WORKING).sum();
    assert_eq!(waited, WORKING);
}

#[test]
fn a_request_handed_over_with_no_timer_does_not_wait() {
    let bench = Bench::default();
    let app = bench.slow(bench.idempotent().waiting(WORKING), |_| "done");
    assert!(poll_once(app.answer(payment())).is_pending());
    assert_eq!(refusal(&answered(&app, payment())), refused(409, "busy"));
}

/// An application whose work goes on once its client went away, and where its
/// work is left: what its host puts beside each request.
fn finishing(bench: &Bench, app: App<()>) -> (App<()>, Leave) {
    let leave = Leave::new(one_place(), bench.timer());
    (app.leaving(&leave), leave)
}

/// The payment, with `leave` beside it.
fn leaving(leave: &Leave) -> Request<Vec<u8>> {
    let mut request = payment();
    request.extensions_mut().insert(leave.clone());
    request
}

#[test]
fn work_goes_on_where_its_client_goes_away_and_its_answer_is_there_when_it_asks_again() {
    let bench = Bench::default();
    let woken = Arc::new(Mutex::new(Vec::new()));
    let app = bench.slow(bench.idempotent().finishing(), |times| {
        let mut answer = Response::new(format!("receipt {times}").into_bytes());
        Wake::at("mail", std::time::SystemTime::UNIX_EPOCH).on(&mut answer);
        answer
    });
    let (app, leave) = finishing(&bench, app);
    let keeping = Arc::clone(&woken);
    app.waking_left(move |wake| {
        keeping.lock().unwrap().push(wake.job().to_owned());
        Box::pin(std::future::ready(()))
    });
    assert!(poll_once(app.answer(leaving(&leave))).is_pending());
    let after = app.afterwards(Then::Runs).unwrap();
    bench.timer().ran(after).unwrap();
    assert_eq!(woken.lock().unwrap().as_slice(), ["mail"]);
    let again = answered(&app, leaving(&leave));
    assert_eq!(again.body(), b"receipt 1");
    assert_eq!(bench.times(), 1);
}

/// The futures a host was handed to wait for.
type Waited = Arc<Mutex<Vec<Boxed<'static, ()>>>>;

/// `request`, of a host that waits for what lasts, and what it was handed.
fn lasting(mut request: Request<Vec<u8>>) -> (Request<Vec<u8>>, Waited) {
    let waited = Waited::default();
    let waits = Arc::clone(&waited);
    let lasting = Lasting::new(move |work| waits.lock().unwrap().push(work));
    request.extensions_mut().insert(lasting);
    (request, waited)
}

/// Whether each future `waited` holds is over.
fn over(waited: &Waited) -> Vec<bool> {
    let mut waited = waited.lock().unwrap();
    let over = waited
        .iter_mut()
        .map(|work| poll_once(work.as_mut()).is_ready());
    over.collect()
}

#[test]
fn a_host_is_told_of_work_that_goes_on_and_waits_until_it_is_done_or_let_go_of() {
    let bench = Bench::default();
    let app = bench.slow(bench.idempotent().finishing(), |_| "done");
    let (app, leave) = finishing(&bench, app);
    let (request, waited) = lasting(leaving(&leave));
    {
        let mut answer = Box::pin(app.answer(request));
        assert!(poll_once(answer.as_mut()).is_pending());
        assert_eq!(over(&waited), [false]);
        bench.timer().ran(answer.as_mut()).unwrap();
        assert_eq!(over(&waited), [true], "it is done");
    }
    let (mut request, waited) = lasting(leaving(&leave));
    let key = HeaderValue::from_static("b");
    request.headers_mut().insert(HEADER, key);
    assert!(poll_once(app.answer(request)).is_pending());
    assert_eq!(over(&waited), [true], "the host let go of it");
}

#[test]
fn a_host_is_told_before_the_key_is_looked_up_and_not_where_no_place_is_left() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent().finishing(), |_| "done");
    let (app, leave) = finishing(&bench, app);
    let held = leave.place().unwrap();
    let (request, waited) = lasting(leaving(&leave));
    assert_eq!(kind(&answered(&app, request)), "busy");
    assert_eq!(over(&waited).len(), 0);
    drop(held);
    bench.kv.fail_next(StoreError::unavailable("down"));
    let (request, waited) = lasting(leaving(&leave));
    assert_eq!(
        refusal(&answered(&app, request)),
        refused(503, "unavailable")
    );
    assert_eq!(over(&waited), [true]);
}

#[test]
fn a_host_is_told_of_no_other_request() {
    let bench = Bench::default();
    let told = |app: &App<()>, leave: &Leave, method, keys: &[&str]| {
        let mut request = sending(method, "/work", keys, "5 EUR");
        request.extensions_mut().insert(leave.clone());
        let (request, waited) = lasting(request);
        assert_eq!(answered(app, request).body(), b"done");
        over(&waited).len()
    };
    let optional = bench.idempotent().optional();
    let app = bench.app(optional.finishing(), |_| "done");
    let (app, leave) = finishing(&bench, app);
    assert_eq!(told(&app, &leave, Method::POST, &[]), 0, "it has no key");
    assert_eq!(
        told(&app, &leave, Method::PUT, &["a"]),
        0,
        "it asks for none"
    );
    assert_eq!(told(&app, &leave, Method::POST, &["a"]), 1);
    let app = bench.app(bench.process(2), |_| "done");
    let (app, leave) = finishing(&bench, app);
    assert_eq!(told(&app, &leave, Method::POST, &["b"]), 0, "none goes on");
}

#[test]
fn work_that_is_answered_leaves_nothing_and_one_that_finds_no_place_is_not_begun() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent().finishing(), |_| "done");
    let (app, leave) = finishing(&bench, app);
    let held = leave.place().unwrap();
    let full = answered(&app, leaving(&leave));
    assert_eq!(full.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(kind(&full), "busy");
    assert_eq!(bench.times(), 0);
    drop(held);
    // The one place is free again after each.
    for _ in 0..2 {
        assert_eq!(answered(&app, leaving(&leave)).body(), b"done");
    }
    assert!(app.afterwards(Then::Runs).is_none());
    assert_eq!(bench.times(), 1);
}

#[test]
fn work_whose_client_went_away_is_cut_at_its_deadline_and_its_key_is_held() {
    let bench = Bench::default();
    let (lines, sink) = crate::log::kept();
    let app = bench.slow(bench.idempotent().finishing(), |_| "done");
    let later = one_place().deadline(TAKES / 3);
    let leave = Leave::new(later, bench.timer());
    let app = app.leaving(&leave).log(move |line: &Line| sink.write(line));
    assert!(poll_once(app.answer(leaving(&leave))).is_pending());
    let after = app.afterwards(Then::Runs).unwrap();
    bench.timer().ran(after).unwrap();
    assert_eq!(
        said(&lines),
        [
            "the work of an idempotency key was not finished once its client went away, so its \
             key is held until it ends: it ran for its deadline and was cut"
        ]
    );
    bench.clock.advance(WORKING);
    let again = answered(&app, leaving(&leave));
    assert_eq!(refusal(&again), refused(409, "unsettled"));
}

#[test]
fn a_refusal_nobody_waited_for_wakes_nothing() {
    let bench = Bench::default();
    let app = bench.slow(bench.idempotent().finishing(), |_| Refusal::Text);
    let (app, leave) = finishing(&bench, app);
    assert!(poll_once(app.answer(leaving(&leave))).is_pending());
    let after = app.afterwards(Then::Runs).unwrap();
    bench.timer().ran(after).unwrap();
    // It did nothing, so its key is free.
    assert!(poll_once(app.answer(leaving(&leave))).is_pending());
    assert_eq!(bench.times(), 2);
}

#[test]
fn work_that_panics_is_answered_as_a_panic_and_is_not_gone_on_with() {
    let bench = Bench::default();
    let (lines, sink) = crate::log::kept();
    let work = || poll_fn(|_| -> Poll<&'static str> { panic!("the payment broke") });
    let group = Group::new("/work").idempotent(bench.idempotent().finishing());
    let app = App::new(()).random(FakeRandom::seeded(2));
    let app = app.group(group, |app| app.post("", work)).unwrap();
    let (app, leave) = finishing(&bench, app);
    let app = app.log(move |line: &Line| sink.write(line));
    let broken = answered(&app, leaving(&leave));
    assert_eq!(broken.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(kind(&broken), "panicked");
    assert!(app.afterwards(Then::Runs).is_none());
    let held = answered(&app, leaving(&leave));
    assert_eq!(refusal(&held), refused(409, "unsettled"));
    let lines = lines.lock().unwrap();
    let panicked = "the application panicked: the payment broke";
    assert!(lines.iter().any(|line| line.text() == panicked));
}

#[test]
fn work_that_goes_on_needs_an_application_with_a_place_for_it() {
    let bench = Bench::default();
    let app = || {
        let app = bench.app(bench.idempotent().finishing(), |_| "done");
        app.admitting(Accounts)
    };
    let lacking = unwired(app());
    assert_ne!(lacking.len(), 0);
    for route in &lacking {
        assert!(route.contains("which App::later gives"), "{route}");
    }
    assert_eq!(unwired(app().later(one_place())), Vec::<String>::new());
    // A host that hands over no place is told, and nothing is done.
    let unplaced = answered(&app(), payment());
    assert_eq!(kind(&unplaced), "unwired");
    assert_eq!(bench.times(), 0);
}

#[test]
fn a_refusal_is_given_again_as_the_application_wrote_it() {
    let bench = Bench::default();
    let idempotent = bench.idempotent().giving_again(|_| true);
    let page = |refusal: &Refusal, asked: &Parts, reader: Option<&dyn Reader>| {
        assert!(reader.is_none());
        let words = format!("{} at {}", refusal.kind(), asked.uri.path());
        let mut answer = Response::new(words.into_bytes());
        *answer.status_mut() = refusal.status();
        Some(answer)
    };
    let app = bench.app(idempotent, |_| Refusal::Text).refusals(page);
    for _ in 0..2 {
        let answer = answered(&app, payment());
        assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
        assert_eq!(answer.body(), b"text at /work");
    }
    assert_eq!(bench.times(), 1);
}

#[test]
fn an_answer_that_failed_is_given_again_where_its_status_is_named() {
    for (status, times) in [
        (StatusCode::PAYMENT_REQUIRED, 1),
        (StatusCode::CONFLICT, 2),
        // One that says nothing of what was done is not asked about.
        (StatusCode::CONTINUE, 1),
    ] {
        let bench = Bench::default();
        let named = |status: StatusCode| status != StatusCode::CONFLICT;
        let app = bench.app(bench.idempotent().giving_again(named), move |_| status);
        answered(&app, payment());
        let again = answered(&app, payment());
        assert_eq!(bench.times(), times);
        if status == StatusCode::CONTINUE {
            assert_eq!(refusal(&again), refused(409, "unsettled"));
        } else {
            assert_eq!(again.status(), status);
        }
    }
}

#[test]
fn a_failure_that_shows_a_secret_once_is_not_given_again() {
    let bench = Bench::default();
    let idempotent = bench.idempotent().giving_again(|_| true);
    let app = bench.app(idempotent, |_| {
        let mut answer = Response::new(b"hunter2".to_vec());
        *answer.status_mut() = StatusCode::BAD_GATEWAY;
        let no_store = HeaderValue::from_static("no-store");
        answer.headers_mut().insert(CACHE_CONTROL, no_store);
        answer
    });
    assert_eq!(answered(&app, payment()).body(), b"hunter2");
    assert_eq!(refusal(&answered(&app, payment())), refused(409, "unkept"));
    assert_eq!(bench.times(), 1);
}

#[cfg(feature = "problem")]
#[test]
fn a_problem_is_given_again_as_it_was_written() {
    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        DECLINED = "ACME-3" { status: 402, title: "Declined", docs: "The bank said no." },
    }

    let bench = Bench::default();
    let app = bench.app(bench.idempotent().giving_again(|_| true), |times| {
        let what = format!("It was declined, {times}.");
        lunarlight_problem::Problem::new(DECLINED, what, "Nothing was paid.", "Use another card.")
    });
    let first = answered(&app, payment());
    let again = answered(&app, payment());
    assert_eq!(bench.times(), 1);
    assert_eq!(again.status(), StatusCode::PAYMENT_REQUIRED);
    assert_eq!(again.body(), first.body());
    assert_eq!(
        again.headers()["content-type"],
        first.headers()["content-type"]
    );
}

#[test]
fn a_request_is_told_from_another_by_what_the_application_says() {
    let bench = Bench::default();
    let idempotent = bench.idempotent().fingerprint(|caller, asked| {
        let order = asked.headers().get("x-order");
        vec![
            caller.as_bytes().to_vec(),
            order.map_or_else(Vec::new, |order| order.as_bytes().to_vec()),
        ]
    });
    let app = bench.app(idempotent, |_| "done");
    let order = |order: &'static str, body: &str| {
        let mut request = sending(Method::POST, "/work", &["a"], body);
        let order = HeaderValue::from_static(order);
        request.headers_mut().insert("x-order", order);
        answered(&app, request)
    };
    assert_eq!(order("7", "sent at noon").body(), b"done");
    assert_eq!(order("7", "sent at one").body(), b"done");
    assert_eq!(refusal(&order("8", "sent at noon")), refused(422, "reused"));
    assert_eq!(bench.times(), 1);
}

#[test]
fn a_caller_s_key_is_held_to_bounds_read_at_each_request() {
    let bench = Bench::default();
    let hours = Arc::new(AtomicUsize::new(1));
    let read = Arc::clone(&hours);
    let idempotent = bench.idempotent().bounds(move |caller, asked| {
        assert_eq!((caller, asked.uri().path()), ("7", "/work"));
        let hours = u64::try_from(read.load(Ordering::SeqCst)).unwrap();
        let once = OnceBounds::new().keeping(Duration::from_hours(hours));
        IdempotencyBounds::new(once).waiting(WORKING)
    });
    let app = bench.slow(idempotent, |times| times.to_string());
    for answer in bench.together(&[&app, &app]) {
        assert_eq!(answer.body(), b"1", "it waits as its caller's bounds say");
    }
    bench.clock.advance(Duration::from_hours(1));
    hours.store(2, Ordering::SeqCst);
    assert_eq!(bench.together(&[&app])[0].body(), b"2");
    bench.clock.advance(Duration::from_hours(1));
    assert_eq!(bench.together(&[&app])[0].body(), b"2");
}

/// A line of the handler's own is the first's alone.
#[test]
fn what_is_given_again_runs_nothing_of_the_handler() {
    let bench = Bench::default();
    let (lines, sink) = crate::log::kept();
    let work = |logger: Logger| async move {
        logger.info("an idempotency test paid");
        "done"
    };
    let group = Group::new("/work").idempotent(bench.idempotent());
    let app = App::new(()).random(FakeRandom::seeded(2));
    let app = app.group(group, |app| app.post("", work)).unwrap();
    let app = app.log(move |line: &Line| sink.write(line));
    for _ in 0..2 {
        assert_eq!(answered(&app, payment()).body(), b"done");
    }
    assert_eq!(said(&lines), ["an idempotency test paid"]);
}
