//! What holds a key while its work runs, what frees one whose work broke off, how
//! many a caller has, and an answer kept that says it is not to be.

use std::num::NonZeroUsize;
use std::task::Poll;

use lunarlight_port::{all, poll_once};
use lunarlight_store::Fleeting;

use super::*;
use crate::{Later, Reader};

/// A second, and less than the work of a slow application takes.
const SECOND: Duration = Duration::from_secs(1);

/// `idempotent`, its keys kept for two seconds and its work thought to take one: less
/// than it does.
fn short(idempotent: Idempotent) -> Idempotent {
    idempotent.bounds(|_, _| {
        let once = OnceBounds::new()
            .keeping(Duration::from_secs(2))
            .working(SECOND);
        IdempotencyBounds::new(once)
    })
}

#[test]
fn a_first_that_runs_past_its_key_s_end_is_done_beside_itself_by_no_process() {
    let bench = Bench::default();
    let process = |seed| bench.slow(short(bench.process(seed)), |_| "done");
    let (one, other) = (process(1), process(2));
    let (timer, again) = (bench.timer(), Mutex::new(Vec::new()));
    let works: Vec<Boxed<'_, ()>> = vec![
        Box::pin(async {
            assert_eq!(one.answer(bench.timed()).await.body(), b"done");
        }),
        Box::pin(async {
            timer.sleep(SECOND * 5 / 2).await;
            for app in [&one, &other] {
                let answer = app.answer(bench.timed()).await;
                again.lock().unwrap().push(refusal(&answer));
            }
        }),
    ];
    timer.ran(all(works)).unwrap();
    let again = again.into_inner().unwrap();
    assert_eq!(
        again,
        [refused(409, "unsettled"), refused(409, "unsettled")]
    );
    assert_eq!(bench.times(), 1);
    // Its answer is there once it is done, past the end its key began with.
    assert_eq!(answered(&other, payment()).body(), b"done");
}

#[test]
fn a_first_handed_over_with_no_timer_is_known_to_run_in_its_process() {
    let bench = Bench::default();
    let app = bench.slow(short(bench.idempotent()), |_| "done");
    let mut first = Box::pin(app.answer(payment()));
    assert!(poll_once(first.as_mut()).is_pending());
    bench.clock.advance(Duration::from_hours(1));
    assert_eq!(
        refusal(&answered(&app, payment())),
        refused(409, "unsettled")
    );
    let Poll::Ready(answer) = poll_once(first) else {
        panic!("its work is long done");
    };
    assert_eq!(answer.body(), b"done");
    assert_eq!(bench.times(), 1);
}

#[test]
fn a_key_that_could_not_be_held_for_longer_is_said_in_the_log_and_tried_again() {
    let bench = Bench::default();
    let (lines, sink) = crate::log::kept();
    let app = bench.slow(short(bench.idempotent()), |_| "done");
    let app = app.log(move |line: &Line| sink.write(line));
    let mut first = Box::pin(app.answer(bench.timed()));
    assert!(poll_once(first.as_mut()).is_pending());
    bench.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(bench.timer().ran(first).unwrap().body(), b"done");
    let lines = lines.lock().unwrap();
    let unheld = lines
        .iter()
        .filter(|line| line.text().contains("could not be held for longer"));
    assert_eq!(unheld.count(), 1);
}

/// What the tests' work answers, whose first time breaks.
fn breaking(times: usize) -> &'static str {
    assert!(times > 1, "the payment broke");
    "done"
}

#[test]
fn a_first_that_panics_is_answered_so_to_who_waits_and_the_next_is_carried_out() {
    let bench = Bench::default();
    let app = bench.slow(
        bench.idempotent().waiting(WORKING).freeing_broken(),
        breaking,
    );
    for answer in bench.together(&[&app, &app]) {
        assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(kind(&answer), "panicked");
    }
    assert_eq!(bench.times(), 1);
    assert_eq!(bench.together(&[&app])[0].body(), b"done");
    assert_eq!(bench.times(), 2);
}

#[test]
fn a_first_that_panics_holds_its_key_unless_its_group_says_otherwise() {
    let bench = Bench::default();
    let app = bench.slow(bench.idempotent().waiting(WORKING), breaking);
    let answers = bench.together(&[&app, &app]);
    assert_eq!(kind(&answers[0]), "panicked");
    assert_eq!(refusal(&answers[1]), refused(409, "unsettled"));
    assert_eq!(bench.times(), 1);
}

#[test]
fn a_page_of_a_panic_that_is_not_to_be_kept_is_not_given_to_who_waits() {
    let bench = Bench::default();
    let page = |refusal: &Refusal, _: &Parts, _: Option<&dyn Reader>| {
        let mut page = Response::new(b"hunter2".to_vec());
        *page.status_mut() = refusal.status();
        let no_store = HeaderValue::from_static("no-store");
        page.headers_mut().insert(CACHE_CONTROL, no_store);
        (refusal.kind() == "panicked").then_some(page)
    };
    let app = bench.slow(
        bench.idempotent().waiting(WORKING).freeing_broken(),
        breaking,
    );
    let answers = bench.together(&[&app.refusals(page); 2]);
    assert_eq!(answers[0].body(), b"hunter2");
    assert_eq!(refusal(&answers[1]), refused(409, "broken"));
}

#[test]
fn a_first_that_was_let_go_of_is_told_to_who_waits_and_the_next_is_carried_out() {
    let bench = Bench::default();
    let app = bench.slow(
        bench.idempotent().waiting(WORKING).freeing_broken(),
        |times| times.to_string(),
    );
    let mut first = Box::pin(app.answer(bench.timed()));
    assert!(poll_once(first.as_mut()).is_pending());
    let mut waits = Box::pin(app.answer(bench.timed()));
    assert!(poll_once(waits.as_mut()).is_pending());
    drop(first);
    let told = bench.timer().ran(waits).unwrap();
    assert_eq!(refusal(&told), refused(409, "broken"));
    assert_eq!(bench.together(&[&app])[0].body(), b"2");
}

#[test]
fn a_caller_with_as_many_keys_as_it_may_is_refused_with_nothing_done() {
    let bench = Bench::default();
    let one = bench
        .idempotent()
        .bounds(|_, _| IdempotencyBounds::new(OnceBounds::new().attempts(NonZeroUsize::MIN)));
    let app = bench.slow(one, |times| times.to_string());
    let with = |key: &str| sending(Method::POST, "/work", &[key], "5 EUR");
    let mut first = Box::pin(app.answer(with("a")));
    assert!(poll_once(first.as_mut()).is_pending());
    assert_eq!(refusal(&answered(&app, with("b"))), refused(429, "full"));
    assert_eq!(bench.times(), 1);
    bench.timer().ran(first).unwrap();
    // The one that was answered makes room.
    let second = bench.timer().ran(app.answer(with("b"))).unwrap();
    assert_eq!(second.body(), b"2");
}

#[test]
fn an_answer_that_says_no_store_is_kept_in_memory_where_its_group_says_so() {
    /// That the tests' store is this process's alone.
    fn fleeting<K: Fleeting>(kv: K) -> K {
        kv
    }
    let bench = Bench::default();
    let kv = fleeting(Arc::clone(&bench.kv));
    let keys = vec!["once".to_owned()];
    let once = Once::new(kv, Arc::clone(&bench.clock), FakeRandom::seeded(1), keys);
    let idempotent = Idempotent::keeping_no_store(once, |Account(name): Account| name);
    let app = bench.app(idempotent, |times| {
        let mut answer = Response::new(times.to_string().into_bytes());
        let headers = answer.headers_mut();
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert("set-cookie", HeaderValue::from_static("session=hunter2"));
        answer
    });
    for given in 0..2 {
        let answer = answered(&app, payment());
        assert_eq!(answer.body(), b"1");
        // An answer with a cookie is its one client's besides.
        let (kept, cookie) = [("private, no-store", true), ("no-store", false)][given];
        assert_eq!(answer.headers()[CACHE_CONTROL], kept);
        assert_eq!(answer.headers().contains_key("set-cookie"), cookie);
    }
}

#[test]
fn a_panic_of_what_says_which_answers_are_given_again_is_answered_as_one() {
    let bench = Bench::default();
    let (lines, sink) = crate::log::kept();
    let broken = bench
        .idempotent()
        .finishing()
        .giving_again(|_| panic!("no status is known"));
    let leave = Leave::new(Later::new(NonZeroUsize::MIN), bench.timer());
    let app = bench.app(broken, |_| Refusal::Text).leaving(&leave);
    let app = app.log(move |line: &Line| sink.write(line));
    let mut request = payment();
    request.extensions_mut().insert(leave);
    assert_eq!(kind(&answered(&app, request)), "panicked");
    let lines = lines.lock().unwrap();
    let said = lines
        .iter()
        .filter(|line| line.text().contains("no status is known"));
    assert_eq!(said.count(), 1);
}
