use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Wake, Waker};

use lunarlight_testkit::{Counted, poll_with};

use super::*;

/// A waker that asks for the lock as it is woken and again as it is
/// dropped, as an executor's may that runs a task, or drops one, where it
/// is woken. It counts how often it found the lock held.
struct Reenters {
    lock: Arc<Lock<u8>>,
    held: Arc<AtomicUsize>,
}

impl Reenters {
    fn ask(&self) {
        if self.lock.try_lock().is_none() {
            self.held.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl Wake for Reenters {
    fn wake(self: Arc<Self>) {
        self.ask();
    }
}

impl Drop for Reenters {
    fn drop(&mut self) {
        self.ask();
    }
}

#[test]
fn a_free_lock_is_taken_at_once_and_held_by_one() {
    let (counted, waker) = Counted::waker();
    let lock = Lock::new(1_u8);

    let mut wait = Box::pin(lock.lock());
    let Poll::Ready(mut held) = poll_with(wait.as_mut(), &waker) else {
        panic!("a free lock is taken at once");
    };
    *held.value() += 1;
    assert!(lock.try_lock().is_none(), "it is held");
    assert!(poll_with(Box::pin(lock.lock()).as_mut(), &waker).is_pending());

    drop(held);
    let Some(mut again) = lock.try_lock() else {
        panic!("it was let go of, and the wait behind it was dropped");
    };
    assert_eq!(*again.value(), 2);
    assert!(lock.try_lock().is_none(), "it is held again");
    drop(again);
    drop(wait);
    assert_eq!(counted.woken(), 0, "nobody was left to wake");
    assert_eq!(lock.into_inner(), 2);
}

#[test]
fn a_wait_asks_for_nothing_until_it_is_polled() {
    let lock = Lock::new(());
    let unpolled = lock.lock();
    let Some(held) = lock.try_lock() else {
        panic!("a wait that was never polled holds nothing");
    };
    drop(unpolled);
    assert!(lock.try_lock().is_none(), "dropping it gave nothing up");
    drop(held);
    assert!(lock.try_lock().is_some());
}

#[test]
fn waits_are_served_in_the_order_they_came_each_woken_alone() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let (fourth, fourth_waker) = Counted::waker();
    let woken = || (second.woken(), third.woken(), fourth.woken());
    let lock = Lock::new(());

    let first = lock.try_lock();
    assert!(first.is_some());
    let mut second_wait = Box::pin(lock.lock());
    let mut third_wait = Box::pin(lock.lock());
    let mut fourth_wait = Box::pin(lock.lock());
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    assert!(poll_with(fourth_wait.as_mut(), &fourth_waker).is_pending());
    assert_eq!(woken(), (0, 0, 0));

    drop(first);
    assert_eq!(woken(), (1, 0, 0), "the head of the line, and it alone");
    assert!(
        poll_with(fourth_wait.as_mut(), &fourth_waker).is_pending(),
        "the last does not go first for being polled first"
    );
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    let Poll::Ready(held) = poll_with(second_wait.as_mut(), &second_waker) else {
        panic!("the turn was left to the second");
    };
    assert_eq!(woken(), (1, 0, 0));

    drop(held);
    assert_eq!(woken(), (1, 1, 0));
    assert!(poll_with(fourth_wait.as_mut(), &fourth_waker).is_pending());
    let Poll::Ready(held) = poll_with(third_wait.as_mut(), &third_waker) else {
        panic!("the turn was left to the third");
    };

    drop(held);
    assert_eq!(woken(), (1, 1, 1));
    let Poll::Ready(held) = poll_with(fourth_wait.as_mut(), &fourth_waker) else {
        panic!("the turn was left to the fourth");
    };

    drop(held);
    assert_eq!(woken(), (1, 1, 1), "nobody waits any more");
    assert!(lock.try_lock().is_some(), "and the lock is free");
}

#[test]
fn a_turn_the_head_of_the_line_was_woken_for_is_not_free_to_a_newcomer() {
    let (waiting, waiting_waker) = Counted::waker();
    let (newcomer, newcomer_waker) = Counted::waker();
    let lock = Lock::new(());

    let first = lock.try_lock();
    assert!(first.is_some());
    let mut wait = Box::pin(lock.lock());
    assert!(poll_with(wait.as_mut(), &waiting_waker).is_pending());
    drop(first);
    assert_eq!(waiting.woken(), 1);

    assert!(lock.try_lock().is_none(), "the turn is the wait's by now");
    let mut late = Box::pin(lock.lock());
    assert!(poll_with(late.as_mut(), &newcomer_waker).is_pending());

    let Poll::Ready(held) = poll_with(wait.as_mut(), &waiting_waker) else {
        panic!("the turn was left to the wait");
    };
    assert_eq!(newcomer.woken(), 0);
    drop(held);
    assert_eq!(newcomer.woken(), 1);
    assert!(poll_with(late.as_mut(), &newcomer_waker).is_ready());
}

#[test]
fn a_wait_dropped_in_the_middle_of_the_line_gives_up_its_place() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let (fourth, fourth_waker) = Counted::waker();
    let woken = || (second.woken(), third.woken(), fourth.woken());
    let lock = Lock::new(());

    let first = lock.try_lock();
    assert!(first.is_some());
    let mut second_wait = Box::pin(lock.lock());
    let mut third_wait = Box::pin(lock.lock());
    let mut fourth_wait = Box::pin(lock.lock());
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    assert!(poll_with(fourth_wait.as_mut(), &fourth_waker).is_pending());

    drop(third_wait);
    assert_eq!(woken(), (0, 0, 0), "nobody's turn has come");
    assert!(lock.try_lock().is_none(), "the holder holds on");

    drop(first);
    assert_eq!(woken(), (1, 0, 0));
    let Poll::Ready(held) = poll_with(second_wait.as_mut(), &second_waker) else {
        panic!("the turn was left to the second");
    };
    drop(held);
    assert_eq!(woken(), (1, 0, 1), "past the wait that left");
    assert!(poll_with(fourth_wait.as_mut(), &fourth_waker).is_ready());
}

#[test]
fn a_wait_dropped_at_the_head_of_the_line_gives_up_its_place() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let lock = Lock::new(());

    let first = lock.try_lock();
    assert!(first.is_some());
    let mut second_wait = Box::pin(lock.lock());
    let mut third_wait = Box::pin(lock.lock());
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());

    drop(second_wait);
    assert_eq!((second.woken(), third.woken()), (0, 0));
    assert!(lock.try_lock().is_none(), "the holder holds on");

    drop(first);
    assert_eq!((second.woken(), third.woken()), (0, 1));
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_ready());
}

#[test]
fn a_wait_dropped_after_it_was_woken_and_before_it_ran_wakes_the_next_in_its_place() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let lock = Lock::new(());

    let first = lock.try_lock();
    assert!(first.is_some());
    let mut second_wait = Box::pin(lock.lock());
    let mut third_wait = Box::pin(lock.lock());
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    drop(first);
    assert_eq!((second.woken(), third.woken()), (1, 0));

    drop(second_wait);
    assert_eq!((second.woken(), third.woken()), (1, 1));
    assert!(lock.try_lock().is_none(), "the turn is the third's by now");
    let Poll::Ready(held) = poll_with(third_wait.as_mut(), &third_waker) else {
        panic!("the third was woken in its place");
    };
    drop(held);
    assert!(lock.try_lock().is_some());
}

#[test]
fn the_last_wait_dropped_after_it_was_woken_leaves_the_lock_free() {
    let (counted, waker) = Counted::waker();
    let lock = Lock::new(());

    let first = lock.try_lock();
    assert!(first.is_some());
    let mut wait = Box::pin(lock.lock());
    assert!(poll_with(wait.as_mut(), &waker).is_pending());
    drop(first);
    assert_eq!(counted.woken(), 1);
    assert!(lock.try_lock().is_none(), "the turn is the wait's");

    drop(wait);
    assert!(lock.try_lock().is_some(), "held by nobody, so free");
    assert_eq!(counted.woken(), 1);
}

#[test]
fn a_wait_that_was_granted_the_turn_gives_nothing_up_when_it_is_dropped() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let lock = Lock::new(());

    let first = lock.try_lock();
    assert!(first.is_some());
    let mut second_wait = Box::pin(lock.lock());
    let mut third_wait = Box::pin(lock.lock());
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    drop(first);
    let Poll::Ready(held) = poll_with(second_wait.as_mut(), &second_waker) else {
        panic!("the turn was left to the second");
    };

    drop(second_wait);
    assert_eq!(third.woken(), 0, "the guard holds the turn, not the wait");
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    assert!(lock.try_lock().is_none());

    drop(held);
    assert_eq!((second.woken(), third.woken()), (1, 1));
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_ready());
}

#[test]
fn a_wait_polled_with_another_waker_is_woken_by_the_last() {
    let (old, old_waker) = Counted::waker();
    let (new, new_waker) = Counted::waker();
    let lock = Lock::new(());

    let first = lock.try_lock();
    assert!(first.is_some());
    let mut wait = Box::pin(lock.lock());
    assert!(poll_with(wait.as_mut(), &old_waker).is_pending());
    assert!(poll_with(wait.as_mut(), &new_waker).is_pending());
    drop(first);
    assert_eq!((old.woken(), new.woken()), (0, 1));
    assert!(poll_with(wait.as_mut(), &new_waker).is_ready());
}

#[test]
fn a_waker_that_asks_for_the_lock_as_it_is_woken_or_dropped_finds_it_unlocked() {
    let lock = Arc::new(Lock::new(0_u8));
    let counter = Arc::new(AtomicUsize::new(0));
    // The line keeps the only clone of each, so it is dropped wherever
    // the line lets go of it.
    let reentering = || {
        Waker::from(Arc::new(Reenters {
            lock: Arc::clone(&lock),
            held: Arc::clone(&counter),
        }))
    };
    let found_held = || counter.load(Ordering::SeqCst);
    let (_, plain) = Counted::waker();

    // Woken as the holder lets go, when the turn is the wait's to take,
    // and dropped as the wait takes it and leaves the line.
    let first = lock.try_lock();
    assert!(first.is_some());
    let mut wait = Box::pin(lock.lock());
    assert!(poll_with(wait.as_mut(), &reentering()).is_pending());
    assert_eq!(found_held(), 0);
    drop(first);
    assert_eq!(found_held(), 1);
    assert!(poll_with(wait.as_mut(), &plain).is_ready());
    assert_eq!(found_held(), 2);
    drop(wait);

    // Dropped as the wait is polled with another waker.
    let first = lock.try_lock();
    assert!(first.is_some());
    let mut wait = Box::pin(lock.lock());
    assert!(poll_with(wait.as_mut(), &reentering()).is_pending());
    assert!(poll_with(wait.as_mut(), &plain).is_pending());
    assert_eq!(found_held(), 3);

    // Dropped with the wait that leaves the line.
    assert!(poll_with(wait.as_mut(), &reentering()).is_pending());
    assert_eq!(found_held(), 3);
    drop(wait);
    assert_eq!(found_held(), 4);

    drop(first);
    assert!(lock.try_lock().is_some());
}

#[test]
fn a_holder_that_panics_lets_go_and_poisons_nothing() {
    let (counted, waker) = Counted::waker();
    let lock = Lock::new(1_u8);
    let mut wait = Box::pin(lock.lock());

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        let Some(mut held) = lock.try_lock() else {
            return;
        };
        assert!(poll_with(wait.as_mut(), &waker).is_pending());
        let mut value = held.value();
        *value = 2;
        panic!("the holder fails with the value lent to it");
    }));
    assert!(panicked.is_err());

    assert_eq!(counted.woken(), 1, "the guard let go as the panic unwound");
    let Poll::Ready(mut held) = poll_with(wait.as_mut(), &waker) else {
        panic!("the turn was left to the wait");
    };
    assert_eq!(*held.value(), 2, "the value is as the holder left it");
    *held.value() = 3;
    drop(held);
    drop(wait);
    assert_eq!(lock.into_inner(), 3);
}

#[test]
fn a_lock_and_its_guard_print_their_names_and_never_the_value() {
    let lock = Lock::new("hunter2");
    assert_eq!(format!("{lock:?}"), "Lock { .. }");
    let held = lock.try_lock();
    assert_eq!(format!("{held:?}"), "Some(Guard { .. })");
    assert_eq!(format!("{lock:?}"), "Lock { .. }");
}

#[test]
fn a_lock_its_guard_and_its_wait_cross_threads_where_the_value_does() {
    fn crosses<T: Send + Sync>(_: &T) {}
    fn sent<T: Send>(_: &T) {}

    let lock = Lock::new(vec![1_u8]);
    crosses(&lock);
    sent(&lock.lock());
    let held = lock.try_lock();
    sent(&held);
}
