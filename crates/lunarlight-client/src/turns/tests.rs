use std::future::pending;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_testkit::{Counted, answered, poll_with};

use super::*;

/// Says that it was dropped, as a request that is given up is.
struct Told(Arc<AtomicBool>);

impl Drop for Told {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// A question nobody answers, and whether it was given up.
fn unanswered() -> (Arc<AtomicBool>, impl Future<Output = u8>) {
    let told = Arc::new(AtomicBool::new(false));
    let held = Told(Arc::clone(&told));
    (told, async move {
        let _held = held;
        pending().await
    })
}

#[test]
fn a_newer_question_gives_up_the_one_that_waits_and_wakes_it() {
    let newest = Newest::new();
    let (gone, question) = unanswered();
    let mut first = pin!(newest.ask(question));
    let (woken, waker) = Counted::waker();
    assert!(poll_with(first.as_mut(), &waker).is_pending());
    assert_eq!((woken.woken(), gone.load(Ordering::Relaxed)), (0, false));
    let second = newest.ask(async { 7 });
    assert_eq!(woken.woken(), 1);
    assert_eq!(poll_with(first.as_mut(), &waker), Poll::Ready(None));
    // Its request is given up though the future is still held.
    assert!(gone.load(Ordering::Relaxed));
    assert_eq!(answered(second).unwrap(), Some(7));
}

#[test]
fn an_answer_that_is_there_already_is_dropped_once_a_newer_question_is_asked() {
    let newest = Newest::new();
    let first = newest.ask(async { 1 });
    let second = newest.ask(async { 2 });
    let third = newest.ask(async { 3 });
    assert_eq!(answered(first).unwrap(), None);
    assert_eq!(answered(third).unwrap(), Some(3));
    assert_eq!(answered(second).unwrap(), None);
    let last = newest.ask(async { 4 });
    newest.forget();
    assert_eq!(answered(last).unwrap(), None);
    assert_eq!(answered(newest.ask(async { 5 })).unwrap(), Some(5));
}

#[test]
fn a_question_that_a_newer_one_is_asked_in_the_midst_of_is_not_answered() {
    let newest = Newest::new();
    let first = newest.ask(async {
        let second = newest.ask(async { 2 });
        drop(second);
        1
    });
    assert_eq!(answered(first).unwrap(), None);
    assert_eq!(format!("{newest:?}"), "Newest(Line { waiting: 0, .. })");
}

#[test]
fn a_page_that_is_left_gives_up_every_question_it_holds() {
    let page = Visit::new();
    let ((one, first), (other, second)) = (unanswered(), unanswered());
    let (mut first, mut second) = (pin!(page.hold(first)), pin!(page.hold(second)));
    let (woken, waker) = Counted::waker();
    assert!(poll_with(first.as_mut(), &waker).is_pending());
    assert!(poll_with(second.as_mut(), &waker).is_pending());
    drop(page);
    assert_eq!(woken.woken(), 2);
    assert_eq!(poll_with(first.as_mut(), &waker), Poll::Ready(None));
    assert_eq!(poll_with(second.as_mut(), &waker), Poll::Ready(None));
    assert!(one.load(Ordering::Relaxed) && other.load(Ordering::Relaxed));
}

#[test]
fn a_question_that_is_done_or_dropped_waits_for_nothing() {
    let page = Visit::new();
    let shown = |page: &Visit| format!("{page:?}");
    let mut done = pin!(page.hold(async { 7 }));
    let (_, waker) = Counted::waker();
    assert_eq!(format!("{done:?}"), "Until { open: true, .. }");
    assert_eq!(poll_with(done.as_mut(), &waker), Poll::Ready(Some(7)));
    assert_eq!(format!("{done:?}"), "Until { open: false, .. }");
    // One polled past its end answers nothing and does not panic.
    assert_eq!(poll_with(done.as_mut(), &waker), Poll::Ready(None));
    {
        let mut dropped = Box::pin(page.hold(pending::<u8>()));
        assert!(poll_with(dropped.as_mut(), &waker).is_pending());
        assert_eq!(shown(&page), "Visit(Line { waiting: 1, .. })");
    }
    assert_eq!(shown(&page), "Visit(Line { waiting: 0, .. })");
    assert_eq!(
        format!("{:?}", Newest::new()),
        "Newest(Line { waiting: 0, .. })"
    );
}

#[test]
fn a_turn_that_is_over_stays_over() {
    let line = Line::default();
    let turns = [line.turn(), line.turn(), line.turn()];
    assert_eq!(turns, [0, 1, 2]);
    line.end_before(2);
    line.end_before(1);
    let (_, waker) = Counted::waker();
    let over = turns.map(|turn| line.is_over(turn, &waker));
    assert_eq!(over, [true, true, false]);
}
