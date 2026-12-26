use lunarlight_testkit::{Counted, poll_with};

use super::*;
use crate::limits::MOST_KEYS;

#[test]
fn a_key_is_held_by_one_and_two_keys_never_wait_for_each_other() {
    let (counted, waker) = Counted::waker();
    let locks = Keyed::new();

    let mut wait = Box::pin(locks.lock("a"));
    let Poll::Ready(Ok(held)) = poll_with(wait.as_mut(), &waker) else {
        panic!("a key nobody holds is taken at once");
    };
    assert!(matches!(locks.try_lock("a"), Ok(None)), "it is held");
    assert!(poll_with(Box::pin(locks.lock("a")).as_mut(), &waker).is_pending());

    let other = locks.try_lock("b");
    assert!(matches!(other, Ok(Some(_))), "another key is free");
    assert_eq!(locks.keys(), 2);

    drop(held);
    assert_eq!(locks.keys(), 1);
    assert!(matches!(locks.try_lock("a"), Ok(Some(_))));
    drop(other);
    assert_eq!(locks.keys(), 0);
    assert_eq!(counted.woken(), 0, "nobody was left to wake");
}

#[test]
fn a_wait_asks_for_nothing_until_it_is_polled() {
    let locks = Keyed::new();
    let unpolled = locks.lock(1_u8);
    assert_eq!(locks.keys(), 0);
    let held = locks.try_lock(1);
    assert!(matches!(held, Ok(Some(_))));
    drop(unpolled);
    assert!(
        matches!(locks.try_lock(1), Ok(None)),
        "nothing was given up"
    );
    assert_eq!(locks.keys(), 1);
}

#[test]
fn the_waits_for_a_key_are_served_in_the_order_they_came_each_woken_alone() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let (elsewhere, elsewhere_waker) = Counted::waker();
    let woken = || (second.woken(), third.woken(), elsewhere.woken());
    let locks = Keyed::new();

    let first = locks.try_lock("a");
    let apart = locks.try_lock("b");
    assert!(matches!((&first, &apart), (Ok(Some(_)), Ok(Some(_)))));
    let mut second_wait = Box::pin(locks.lock("a"));
    let mut third_wait = Box::pin(locks.lock("a"));
    let mut elsewhere_wait = Box::pin(locks.lock("b"));
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(elsewhere_wait.as_mut(), &elsewhere_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    assert_eq!(locks.keys(), 2, "a key is counted once, however many wait");

    drop(first);
    assert_eq!(woken(), (1, 0, 0), "the head of the key's line alone");
    assert!(
        matches!(locks.try_lock("a"), Ok(None)),
        "the turn is the wait's to take"
    );
    assert!(
        poll_with(third_wait.as_mut(), &third_waker).is_pending(),
        "the last does not go first for being polled first"
    );
    assert!(poll_with(elsewhere_wait.as_mut(), &elsewhere_waker).is_pending());
    let Poll::Ready(Ok(held)) = poll_with(second_wait.as_mut(), &second_waker) else {
        panic!("the turn was left to the second");
    };

    drop(held);
    assert_eq!(woken(), (1, 1, 0));
    let Poll::Ready(Ok(held)) = poll_with(third_wait.as_mut(), &third_waker) else {
        panic!("the turn was left to the third");
    };
    assert_eq!(locks.keys(), 2);

    drop(held);
    assert_eq!(locks.keys(), 1, "nobody holds the key or waits for it");
    drop(apart);
    assert_eq!(woken(), (1, 1, 1));
    assert_eq!(locks.keys(), 1, "the other key is its wait's by now");
    assert!(poll_with(elsewhere_wait.as_mut(), &elsewhere_waker).is_ready());
    assert_eq!(locks.keys(), 0);
}

#[test]
fn a_wait_dropped_in_line_gives_up_its_place_and_the_key_is_kept_for_the_rest() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let (fourth, fourth_waker) = Counted::waker();
    let woken = || (second.woken(), third.woken(), fourth.woken());
    let locks = Keyed::new();

    let first = locks.try_lock("a");
    assert!(matches!(first, Ok(Some(_))));
    let mut second_wait = Box::pin(locks.lock("a"));
    let mut third_wait = Box::pin(locks.lock("a"));
    let mut fourth_wait = Box::pin(locks.lock("a"));
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    assert!(poll_with(fourth_wait.as_mut(), &fourth_waker).is_pending());

    drop(third_wait);
    drop(second_wait);
    assert_eq!(woken(), (0, 0, 0), "nobody's turn has come");
    assert_eq!(locks.keys(), 1);
    assert!(
        matches!(locks.try_lock("a"), Ok(None)),
        "the holder holds on"
    );

    drop(first);
    assert_eq!(woken(), (0, 0, 1), "past the waits that left");
    assert!(poll_with(fourth_wait.as_mut(), &fourth_waker).is_ready());
    assert_eq!(locks.keys(), 0);
}

#[test]
fn a_wait_dropped_after_it_was_woken_and_before_it_ran_wakes_the_next_in_its_place() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let locks = Keyed::new();

    let first = locks.try_lock("a");
    assert!(matches!(first, Ok(Some(_))));
    let mut second_wait = Box::pin(locks.lock("a"));
    let mut third_wait = Box::pin(locks.lock("a"));
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    drop(first);
    assert_eq!((second.woken(), third.woken()), (1, 0));

    drop(second_wait);
    assert_eq!((second.woken(), third.woken()), (1, 1));
    assert_eq!(locks.keys(), 1, "the key is the third's by now");
    assert!(matches!(locks.try_lock("a"), Ok(None)));

    drop(third_wait);
    assert_eq!(locks.keys(), 0, "held by nobody, so forgotten");
    assert!(matches!(locks.try_lock("a"), Ok(Some(_))));
}

#[test]
fn a_wait_that_was_granted_the_turn_gives_nothing_up_when_it_is_dropped() {
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let locks = Keyed::new();

    let first = locks.try_lock("a");
    assert!(matches!(first, Ok(Some(_))));
    let mut second_wait = Box::pin(locks.lock("a"));
    let mut third_wait = Box::pin(locks.lock("a"));
    assert!(poll_with(second_wait.as_mut(), &second_waker).is_pending());
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_pending());
    drop(first);
    let Poll::Ready(Ok(held)) = poll_with(second_wait.as_mut(), &second_waker) else {
        panic!("the turn was left to the second");
    };

    drop(second_wait);
    assert_eq!(third.woken(), 0, "the guard holds the turn, not the wait");
    assert!(matches!(locks.try_lock("a"), Ok(None)));

    drop(held);
    assert_eq!((second.woken(), third.woken()), (1, 1));
    assert!(poll_with(third_wait.as_mut(), &third_waker).is_ready());
}

#[test]
fn a_wait_polled_with_another_waker_is_woken_by_the_last() {
    let (old, old_waker) = Counted::waker();
    let (new, new_waker) = Counted::waker();
    let locks = Keyed::new();

    let first = locks.try_lock("a");
    assert!(matches!(first, Ok(Some(_))));
    let mut wait = Box::pin(locks.lock("a"));
    assert!(poll_with(wait.as_mut(), &old_waker).is_pending());
    assert!(poll_with(wait.as_mut(), &new_waker).is_pending());
    drop(first);
    assert_eq!((old.woken(), new.woken()), (0, 1));
}

#[test]
fn a_key_past_the_bound_is_refused_and_nothing_is_kept_of_it() {
    let (_, waker) = Counted::waker();
    let locks = Keyed::within(Limits::new().keys(2));
    assert_eq!(locks.limits().most_keys(), 2);

    let first = locks.try_lock("a");
    assert!(matches!(first, Ok(Some(_))), "one under the bound");
    let second = locks.try_lock("b");
    assert!(matches!(second, Ok(Some(_))), "at the bound");
    assert_eq!(locks.keys(), 2);

    let Err(refused) = locks.try_lock("c") else {
        panic!("a third key is one over the bound");
    };
    assert_eq!(refused.kind(), "too_many_keys");
    assert_eq!(refused.most(), 2);
    assert_eq!(
        refused.to_string(),
        "no more keys are held or waited for at once than 2"
    );
    let mut wait = Box::pin(locks.lock("c"));
    let Poll::Ready(Err(waited)) = poll_with(wait.as_mut(), &waker) else {
        panic!("a wait for a third key is refused as it is polled");
    };
    assert_eq!(waited, refused);
    drop(wait);
    assert_eq!(locks.keys(), 2, "a refused key is not kept");

    drop(first);
    assert!(matches!(locks.try_lock("c"), Ok(Some(_))), "room again");
    assert_eq!(locks.keys(), 1);
}

#[test]
fn a_key_that_is_kept_is_waited_for_at_the_bound() {
    let (counted, waker) = Counted::waker();
    let locks = Keyed::within(Limits::new().keys(1));

    let first = locks.try_lock("a");
    assert!(matches!(first, Ok(Some(_))));
    assert!(matches!(locks.try_lock("a"), Ok(None)), "held, not refused");
    let mut wait = Box::pin(locks.lock("a"));
    assert!(poll_with(wait.as_mut(), &waker).is_pending());
    assert!(
        poll_with(wait.as_mut(), &waker).is_pending(),
        "a wait in line is not refused when it is polled again"
    );
    assert!(locks.try_lock("b").is_err(), "another key is one too many");

    drop(first);
    assert_eq!(counted.woken(), 1);
    assert!(locks.try_lock("b").is_err(), "the key is its wait's");
    assert!(matches!(
        poll_with(wait.as_mut(), &waker),
        Poll::Ready(Ok(_))
    ));
    assert_eq!(locks.keys(), 0);
    assert!(matches!(locks.try_lock("b"), Ok(Some(_))));
}

#[test]
fn a_bound_of_no_keys_refuses_every_key() {
    let (_, waker) = Counted::waker();
    let locks = Keyed::within(Limits::new().keys(0));
    let Err(refused) = locks.try_lock(7_u8) else {
        panic!("no key fits a bound of none");
    };
    assert_eq!(refused.most(), 0);
    assert!(matches!(
        poll_with(Box::pin(locks.lock(7)).as_mut(), &waker),
        Poll::Ready(Err(_))
    ));
    assert_eq!(locks.keys(), 0);
}

#[test]
fn its_own_bound_is_the_constant() {
    let locks = Keyed::<usize>::default();
    assert_eq!(locks.limits(), Limits::new());
    assert_eq!(Keyed::<usize>::new().limits().most_keys(), MOST_KEYS);

    let held: Vec<_> = (0..MOST_KEYS).map(|key| locks.try_lock(key)).collect();
    assert!(held.iter().all(|turn| matches!(turn, Ok(Some(_)))));
    assert_eq!(locks.keys(), MOST_KEYS);
    let Err(refused) = locks.try_lock(MOST_KEYS) else {
        panic!("one key more than the bound");
    };
    assert_eq!(refused.most(), MOST_KEYS);
    drop(held);
    assert_eq!(locks.keys(), 0);
}

#[test]
fn a_lock_its_guard_and_its_refusal_print_no_key() {
    let locks = Keyed::within(Limits::new().keys(1));
    assert_eq!(format!("{locks:?}"), "Keyed { keys: 0, .. }");
    let held = locks.try_lock("hunter2");
    assert_eq!(format!("{held:?}"), "Ok(Some(KeyGuard { .. }))");
    assert_eq!(format!("{locks:?}"), "Keyed { keys: 1, .. }");
    let refused = locks.try_lock("swordfish");
    assert_eq!(format!("{refused:?}"), "Err(TooManyKeys { most: 1 })");
}

#[test]
fn a_lock_its_guard_and_its_wait_cross_threads_where_the_key_does() {
    fn crosses<T: Send + Sync>(_: &T) {}
    fn sent<T: Send>(_: &T) {}

    let locks = Keyed::new();
    crosses(&locks);
    sent(&locks.lock(String::from("a")));
    let held = locks.try_lock(String::from("a"));
    sent(&held);
}
