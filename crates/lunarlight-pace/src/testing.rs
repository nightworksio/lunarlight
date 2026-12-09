//! What the tests of more than one module share.

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

use lunarlight_http::{Headers, Method, Response};
use lunarlight_testkit::{FakeClock, FakeTimer, ScriptedHttp};

/// Where the requests of the tests go.
pub(crate) const NOTES: &str = "https://api.example/notes";

/// An answer of `status`, with no headers and no body.
pub(crate) fn status(status: u16) -> Response {
    Response::new(status, Headers::new(), "")
}

/// An answer of `status` with `headers`, as they were received.
pub(crate) fn answered(status: u16, headers: &[(&str, &str)]) -> Response {
    Response::new(status, Headers::received(headers.iter().copied()), "")
}

/// A client that answers the notes with each of `statuses` in turn.
pub(crate) fn answering(statuses: &[u16]) -> ScriptedHttp {
    statuses
        .iter()
        .fold(ScriptedHttp::default(), |http, answer| {
            http.answering(Method::Get, NOTES, status(*answer))
        })
}

/// A clock at the epoch, and a timer whose waits move it.
pub(crate) fn time() -> (FakeClock, FakeTimer) {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    (clock, timer)
}

/// What `work` answers, with every wait in it let pass on fake time.
pub(crate) fn ran<F: Future>(timer: &FakeTimer, work: F) -> F::Output {
    let mut work = pin!(timer.run(work));
    let mut context = Context::from_waker(Waker::noop());
    let mut answer = None;
    for _ in 0..1000 {
        if let Poll::Ready(ready) = work.as_mut().poll(&mut context) {
            answer = Some(ready);
            break;
        }
    }
    answer.expect("the work never ended")
}

/// Every one of `works`, run side by side, with their answers in order.
pub(crate) async fn all<F: Future>(works: Vec<F>) -> Vec<F::Output> {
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

/// `value`, which the compiler lets through only where it may move to
/// another thread.
pub(crate) const fn sendable<T: Send>(value: T) -> T {
    value
}
