use lunarlight_testkit::{Counted, poll_with};

use super::*;

fn line(most: usize) -> Line {
    Line::new(NonZeroUsize::new(most).unwrap())
}

#[test]
fn as_many_hold_a_turn_as_the_line_has_and_the_rest_wait() {
    let line = line(2);
    let (counted, waker) = Counted::waker();
    let first = line.try_enter();
    assert!(first.is_some());
    assert_eq!((line.holders(), line.waiting()), (1, 0));
    let mut second_wait = Box::pin(line.enter());
    let Poll::Ready(second) = poll_with(second_wait.as_mut(), &waker) else {
        panic!("there is room for a second");
    };
    assert_eq!((line.holders(), line.waiting()), (2, 0));
    assert!(line.try_enter().is_none(), "no room is left");
    let mut third_wait = Box::pin(line.enter());
    assert!(poll_with(third_wait.as_mut(), &waker).is_pending());
    assert_eq!((line.holders(), line.waiting()), (2, 1));

    drop(first);
    assert_eq!((line.holders(), line.waiting()), (1, 1));
    assert_eq!(counted.woken(), 1);
    assert!(line.try_enter().is_none(), "the room is the wait's");
    let Poll::Ready(third) = poll_with(third_wait.as_mut(), &waker) else {
        panic!("the first made room");
    };
    assert_eq!((line.holders(), line.waiting()), (2, 0));
    drop((second, third));
    assert_eq!((line.holders(), line.waiting()), (0, 0));
    assert_eq!(counted.woken(), 1, "nobody was left to wake");
}

#[test]
fn a_wait_asks_for_nothing_until_it_is_polled() {
    let line = line(1);
    let unpolled = line.enter();
    assert_eq!((line.holders(), line.waiting()), (0, 0));
    let held = line.try_enter();
    assert!(held.is_some());
    drop(unpolled);
    assert_eq!((line.holders(), line.waiting()), (1, 0));
}

#[test]
fn a_wait_given_up_on_leaves_the_line_and_wakes_the_next_where_there_is_room() {
    let line = line(1);
    let (head, head_waker) = Counted::waker();
    let (next, next_waker) = Counted::waker();
    let first = line.try_enter();
    assert!(first.is_some());
    let mut given_up = Box::pin(line.enter());
    let mut later = Box::pin(line.enter());
    assert!(poll_with(given_up.as_mut(), &head_waker).is_pending());
    assert!(poll_with(later.as_mut(), &next_waker).is_pending());

    drop(first);
    assert_eq!((head.woken(), next.woken()), (1, 0));
    drop(given_up);
    assert_eq!((head.woken(), next.woken()), (1, 1));
    assert_eq!((line.holders(), line.waiting()), (0, 1));
    assert!(poll_with(later.as_mut(), &next_waker).is_ready());
    assert_eq!((line.holders(), line.waiting()), (0, 0));
}

#[test]
fn a_wait_that_took_its_turn_gives_nothing_up_when_it_is_dropped() {
    let line = line(1);
    let (_, waker) = Counted::waker();
    let (behind, behind_waker) = Counted::waker();
    let held = line.try_enter();
    assert!(held.is_some());
    let mut wait = Box::pin(line.enter());
    let mut later = Box::pin(line.enter());
    assert!(poll_with(wait.as_mut(), &waker).is_pending());
    assert!(poll_with(later.as_mut(), &behind_waker).is_pending());
    drop(held);
    let Poll::Ready(turn) = poll_with(wait.as_mut(), &waker) else {
        panic!("its turn came");
    };

    drop(turn);
    assert_eq!(behind.woken(), 1);
    // There is room and the one behind was woken for it: a wait that is
    // done with is no wait that left the line, and wakes nobody again.
    drop(wait);
    assert_eq!(behind.woken(), 1);
    assert_eq!((line.holders(), line.waiting()), (0, 1));
}

#[test]
fn a_line_that_was_locked_by_a_thread_that_panicked_is_still_read() {
    let line = line(1);
    let held = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let _state = line.state();
                panic!("while it holds the line locked");
            })
            .join()
    });
    assert!(held.is_err());
    assert!(line.try_enter().is_some());
    assert_eq!((line.holders(), line.waiting()), (0, 0));
}

#[test]
fn a_line_its_wait_and_its_turn_say_what_they_are() {
    let line = line(1);
    let shown = format!("{line:?}");
    assert!(shown.starts_with("Line { queue: Mutex {"), "{shown}");
    assert!(shown.contains("most: 1, holders: 0"), "{shown}");
    let wait = line.enter();
    assert!(format!("{wait:?}").starts_with("Entering { line: Line {"));
    let turn = line.try_enter();
    assert!(format!("{turn:?}").starts_with("Some(Turn { line: Line {"));
}

#[test]
fn a_line_its_wait_and_its_turn_cross_threads() {
    fn crosses<T: Send + Sync>(_: &T) {}

    let line = line(1);
    crosses(&line);
    crosses(&line.enter());
    crosses(&line.try_enter());
}
