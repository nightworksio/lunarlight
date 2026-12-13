//! What the tests of more than one module share.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// What `future` answers, polled until it does. What waits in these tests waits
/// for another future to have had its turn, so no runtime is brought in to wake
/// it, and one that never answers runs out of turns.
pub(crate) fn finished<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    (0..10_000)
        .find_map(|_| match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => Some(output),
            Poll::Pending => None,
        })
        .expect("the future answers")
}

/// Gives every other future a turn.
pub(crate) async fn a_turn() {
    let mut had = false;
    poll_fn(|_| {
        if had {
            return Poll::Ready(());
        }
        had = true;
        Poll::Pending
    })
    .await;
}

/// What `answer` says, or nothing where `deadline` passes first: a caller's
/// deadline, as a test writes one without a runtime. Only the fakes that
/// answer late, of a request and of a connection, are raced against one.
#[cfg(any(feature = "http", feature = "socket"))]
pub(crate) async fn first<T>(answer: impl Future<Output = T>, deadline: impl Future) -> Option<T> {
    let (mut answer, mut deadline) = (pin!(answer), pin!(deadline));
    poll_fn(|context| {
        if let Poll::Ready(answered) = answer.as_mut().poll(context) {
            return Poll::Ready(Some(answered));
        }
        deadline.as_mut().poll(context).map(|_| None)
    })
    .await
}
