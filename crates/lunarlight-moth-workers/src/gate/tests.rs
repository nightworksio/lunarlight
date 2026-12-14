use std::cell::Cell;
use std::future::poll_fn;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Wake;

use super::*;

/// A waker that counts how often it was woken.
#[derive(Default)]
struct Counted(AtomicUsize);

impl Wake for Counted {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A start that ends with `answer` once `open` is set, and counts how
/// often it was made.
fn held<'a>(
    open: &'a Cell<bool>,
    made: &'a Cell<u32>,
    answer: Option<u32>,
) -> impl FnOnce() -> Pin<Box<dyn Future<Output = Option<u32>> + 'a>> + 'a {
    move || {
        made.set(made.get().saturating_add(1));
        Box::pin(poll_fn(move |_| {
            if open.get() {
                Poll::Ready(answer)
            } else {
                Poll::Pending
            }
        }))
    }
}

/// What `future` answers when it is polled once with `waker`.
fn once<F: Future>(future: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(waker))
}

#[test]
fn the_first_event_starts_it_and_the_next_finds_it_started() {
    let gate = Gate::new();
    let (open, made) = (Cell::new(true), Cell::new(0));
    let first = pin!(gate.started(held(&open, &made, Some(7))));
    assert_eq!(once(first, Waker::noop()), Poll::Ready(Some(7)));
    let again = pin!(gate.started(held(&open, &made, Some(8))));
    assert_eq!(once(again, Waker::noop()), Poll::Ready(Some(7)));
    assert_eq!(made.get(), 1);
}

#[test]
fn an_event_that_arrives_while_it_starts_waits_for_that_start() {
    let gate = Gate::new();
    let (open, made) = (Cell::new(false), Cell::new(0));
    let counted = Arc::new(Counted::default());
    let waker = Waker::from(Arc::clone(&counted));
    let mut first = pin!(gate.started(held(&open, &made, Some(7))));
    let mut second = pin!(gate.started(held(&open, &made, Some(8))));
    assert_eq!(once(first.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(once(second.as_mut(), &waker), Poll::Pending);
    // Polled again by the same task, it waits once.
    assert_eq!(once(second.as_mut(), &waker), Poll::Pending);
    open.set(true);
    assert_eq!(once(first, Waker::noop()), Poll::Ready(Some(7)));
    assert_eq!(counted.0.load(Ordering::SeqCst), 1);
    assert_eq!(once(second, &waker), Poll::Ready(Some(7)));
    assert_eq!(made.get(), 1);
}

#[test]
fn a_start_that_fails_leaves_it_unstarted_and_the_next_event_starts_it_again() {
    let gate = Gate::new();
    let (open, made) = (Cell::new(false), Cell::new(0));
    let mut first = pin!(gate.started(held(&open, &made, None)));
    let mut waiting = pin!(gate.started(held(&open, &made, Some(8))));
    assert_eq!(once(first.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(once(waiting.as_mut(), Waker::noop()), Poll::Pending);
    open.set(true);
    assert_eq!(once(first, Waker::noop()), Poll::Ready(None));
    assert_eq!(once(waiting, Waker::noop()), Poll::Ready(None));
    let next = pin!(gate.started(held(&open, &made, Some(9))));
    assert_eq!(once(next, Waker::noop()), Poll::Ready(Some(9)));
    assert_eq!(made.get(), 2);
}

#[test]
fn a_start_given_up_on_counts_as_failed_and_wakes_those_that_wait() {
    let gate = Gate::new();
    let (open, made) = (Cell::new(false), Cell::new(0));
    let counted = Arc::new(Counted::default());
    let waker = Waker::from(Arc::clone(&counted));
    let mut waiting = {
        let mut first = Box::pin(gate.started(held(&open, &made, Some(7))));
        assert_eq!(once(first.as_mut(), Waker::noop()), Poll::Pending);
        let mut later = Box::pin(gate.started(held(&open, &made, Some(8))));
        assert_eq!(once(later.as_mut(), &waker), Poll::Pending);
        // The first is dropped here, its start given up on.
        later
    };
    assert_eq!(counted.0.load(Ordering::SeqCst), 1);
    assert_eq!(once(waiting.as_mut(), &waker), Poll::Ready(None));
    open.set(true);
    let next = pin!(gate.started(held(&open, &made, Some(9))));
    assert_eq!(once(next, Waker::noop()), Poll::Ready(Some(9)));
    assert_eq!(made.get(), 2);
}
