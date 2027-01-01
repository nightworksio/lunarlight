use std::future::poll_fn;
use std::pin::pin;

use lunarlight_testkit::{Counted, poll_with};

use super::*;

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

#[test]
fn the_first_event_starts_it_and_the_next_finds_it_started() {
    let gate = Gate::new();
    let (open, made) = (Cell::new(true), Cell::new(0));
    let first = pin!(gate.started(held(&open, &made, Some(7))));
    assert_eq!(poll_with(first, Waker::noop()), Poll::Ready(Some(7)));
    let again = pin!(gate.started(held(&open, &made, Some(8))));
    assert_eq!(poll_with(again, Waker::noop()), Poll::Ready(Some(7)));
    assert_eq!(made.get(), 1);
}

#[test]
fn an_event_that_arrives_while_it_starts_waits_for_that_start() {
    let gate = Gate::new();
    let (open, made) = (Cell::new(false), Cell::new(0));
    let (counted, waker) = Counted::waker();
    let mut first = pin!(gate.started(held(&open, &made, Some(7))));
    let mut second = pin!(gate.started(held(&open, &made, Some(8))));
    assert_eq!(poll_with(first.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(poll_with(second.as_mut(), &waker), Poll::Pending);
    // Polled again by the same task, it waits once.
    assert_eq!(poll_with(second.as_mut(), &waker), Poll::Pending);
    open.set(true);
    assert_eq!(poll_with(first, Waker::noop()), Poll::Ready(Some(7)));
    assert_eq!(counted.woken(), 1);
    assert_eq!(poll_with(second, &waker), Poll::Ready(Some(7)));
    assert_eq!(made.get(), 1);
}

#[test]
fn a_start_that_fails_leaves_it_unstarted_and_the_next_event_starts_it_again() {
    let gate = Gate::new();
    let (open, made) = (Cell::new(false), Cell::new(0));
    let mut first = pin!(gate.started(held(&open, &made, None)));
    let mut waiting = pin!(gate.started(held(&open, &made, Some(8))));
    assert_eq!(poll_with(first.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(poll_with(waiting.as_mut(), Waker::noop()), Poll::Pending);
    open.set(true);
    assert_eq!(poll_with(first, Waker::noop()), Poll::Ready(None));
    assert_eq!(poll_with(waiting, Waker::noop()), Poll::Ready(None));
    let next = pin!(gate.started(held(&open, &made, Some(9))));
    assert_eq!(poll_with(next, Waker::noop()), Poll::Ready(Some(9)));
    assert_eq!(made.get(), 2);
}

#[test]
fn a_start_given_up_on_is_made_again_by_the_first_that_waited_and_by_no_other() {
    let gate = Gate::new();
    let (open, made) = (Cell::new(false), Cell::new(0));
    let (counted, waker) = Counted::waker();
    let mut first = Box::pin(gate.started(held(&open, &made, Some(7))));
    assert_eq!(poll_with(first.as_mut(), Waker::noop()), Poll::Pending);
    let mut second = Box::pin(gate.started(held(&open, &made, Some(8))));
    let mut third = Box::pin(gate.started(held(&open, &made, Some(9))));
    assert_eq!(poll_with(second.as_mut(), &waker), Poll::Pending);
    assert_eq!(poll_with(third.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!((made.get(), counted.woken()), (1, 0));
    drop(first);
    assert_eq!(counted.woken(), 1);
    assert_eq!(poll_with(second.as_mut(), &waker), Poll::Pending);
    assert_eq!(poll_with(third.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(made.get(), 2);
    open.set(true);
    assert_eq!(poll_with(second.as_mut(), &waker), Poll::Ready(Some(8)));
    assert_eq!(
        poll_with(third.as_mut(), Waker::noop()),
        Poll::Ready(Some(8))
    );
    assert_eq!(made.get(), 2);
}

#[test]
fn a_gate_made_by_default_has_nothing_started() {
    let gate = Gate::default();
    let (open, made) = (Cell::new(true), Cell::new(0));
    let first = pin!(gate.started(held(&open, &made, Some(7))));
    assert_eq!(poll_with(first, Waker::noop()), Poll::Ready(Some(7)));
    assert_eq!(made.get(), 1);
}
