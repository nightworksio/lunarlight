//! Futures that a test polls by hand, with no runtime.
//!
//! Every fake answers at once, and a component made of them does too. A test of
//! one polls its future a single time with a waker that does nothing: what has
//! not answered by then waits for something no fake will ever wake, and that is
//! the failure. So no runtime is brought in, and a core crate's tests build
//! wherever the crate does.

use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use lunarlight_port::poll_once;

/// What `future` answers when it is polled once: for a future made of fakes,
/// which answer at once.
///
/// # Errors
///
/// When it has not answered, and so waits for something.
pub fn answered<F: Future>(future: F) -> Result<F::Output, StillWaiting> {
    match poll_once(future) {
        Poll::Ready(answer) => Ok(answer),
        Poll::Pending => Err(StillWaiting),
    }
}

/// What `future` answers when it is polled once with `waker`: for the test
/// of what a wait is woken by, which keeps the future to poll it again.
pub fn poll_with<F: Future + ?Sized>(future: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(waker))
}

/// Gives every other future a turn, as a runtime's `yield_now` does: it waits
/// when it is first polled, having asked to be polled again, and is done when
/// it is.
///
/// A fake that waits a turn before it answers makes calls that run together
/// take turns, as they do over a network, so a test sees what one of them
/// does between another's request and its answer.
///
/// ```
/// use std::pin::pin;
/// use std::task::Poll;
///
/// use lunarlight_port::poll_once;
/// use lunarlight_testkit::a_turn;
///
/// let mut turn = pin!(a_turn());
/// assert_eq!(poll_once(turn.as_mut()), Poll::Pending);
/// assert_eq!(poll_once(turn), Poll::Ready(()));
/// ```
pub async fn a_turn() {
    let mut given = false;
    poll_fn(|context| {
        if std::mem::replace(&mut given, true) {
            return Poll::Ready(());
        }
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// What `future` answers, the calling thread parked between polls until the
/// future wakes it: for a future whose work is done on a thread of its own,
/// as a program run by the machine is, which no fake answers at once.
pub fn waited<F: Future>(future: F) -> F::Output {
    let waker = Waker::from(Arc::new(Unparks(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(answer) = future.as_mut().poll(&mut context) {
            return answer;
        }
        // A wake that came before the park leaves the thread a token, so
        // the park returns at once and the future is polled again.
        thread::park();
    }
}

/// A waker that unparks the thread that waits on a future.
struct Unparks(Thread);

impl Wake for Unparks {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// A waker that counts how often it was woken: for the test of whom a wait
/// that ends wakes, and how often, where a waker that does nothing would
/// say nothing of it.
#[derive(Debug, Default)]
pub struct Counted(AtomicUsize);

impl Counted {
    /// A waker, and the count of how often it was woken.
    #[must_use]
    pub fn waker() -> (Arc<Self>, Waker) {
        let counted = Arc::new(Self::default());
        let waker = Waker::from(Arc::clone(&counted));
        (counted, waker)
    }

    /// How often the waker was woken.
    #[must_use]
    pub fn woken(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Wake for Counted {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A future that did not answer when it was polled once.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StillWaiting;

impl StillWaiting {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "still_waiting"
    }
}

impl fmt::Display for StillWaiting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the future did not answer when it was polled once: it waits for something \
             that nothing in the test will wake",
        )
    }
}

/// The sentence, so that a test that unwraps the error shows it as it reads.
impl fmt::Debug for StillWaiting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for StillWaiting {}

#[cfg(test)]
mod tests {
    use std::future::{pending, ready};

    use super::*;

    #[test]
    fn a_future_that_answers_at_once_is_answered() {
        assert_eq!(answered(ready(7)), Ok(7));
        assert_eq!(answered(async { "made of fakes" }), Ok("made of fakes"));
        assert_eq!(poll_once(ready(7)), Poll::Ready(7));
    }

    #[test]
    fn a_counted_waker_says_how_often_it_was_woken() {
        let (counted, waker) = Counted::waker();
        assert_eq!(counted.woken(), 0);
        waker.wake_by_ref();
        assert_eq!(counted.woken(), 1);
        let mut waits = std::pin::pin!(a_turn());
        assert_eq!(poll_with(waits.as_mut(), &waker), Poll::Pending);
        assert_eq!(counted.woken(), 2, "who gives a turn asks for another");
        assert_eq!(poll_with(waits, &waker), Poll::Ready(()));
        assert_eq!(counted.woken(), 2, "and asks once");
        let rings = std::future::poll_fn(|context| {
            context.waker().wake_by_ref();
            Poll::Ready(7)
        });
        assert_eq!(poll_with(std::pin::pin!(rings), &waker), Poll::Ready(7));
        assert_eq!(
            counted.woken(),
            3,
            "the future was polled with the waker given"
        );
    }

    #[test]
    fn a_thread_that_is_woken_parks_no_longer() {
        let (tell, told) = std::sync::mpsc::channel();
        thread::scope(|scope| {
            let parked = scope.spawn(move || {
                thread::park_timeout(std::time::Duration::from_secs(20));
                tell.send(()).unwrap();
            });
            Waker::from(Arc::new(Unparks(parked.thread().clone()))).wake();
            let soon = std::time::Duration::from_secs(10);
            assert_eq!(told.recv_timeout(soon), Ok(()));
        });
    }

    #[test]
    fn a_future_woken_from_another_thread_is_waited_for() {
        let (tell, told) = std::sync::mpsc::channel::<Waker>();
        let mut asked = false;
        let woken = std::future::poll_fn(move |context| {
            if std::mem::replace(&mut asked, true) {
                return Poll::Ready(7);
            }
            tell.send(context.waker().clone()).unwrap();
            Poll::Pending
        });
        thread::scope(|scope| {
            scope.spawn(move || told.recv().unwrap().wake());
            assert_eq!(waited(woken), 7);
        });
        assert_eq!(waited(ready("at once")), "at once");
    }

    #[test]
    fn a_future_that_waits_is_said_to() {
        assert_eq!(poll_once(pending::<u8>()), Poll::Pending);
        assert_eq!(poll_once(a_turn()), Poll::Pending, "one poll, and no more");
        let waiting = answered(pending::<u8>()).unwrap_err();
        assert_eq!(waiting.kind(), "still_waiting");
        assert_eq!(
            waiting.to_string(),
            "the future did not answer when it was polled once: it waits for something \
             that nothing in the test will wake"
        );
        assert_eq!(format!("{waiting:?}"), waiting.to_string());
    }
}
