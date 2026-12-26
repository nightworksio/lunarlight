use lunarlight_testkit::Counted;

use super::*;

/// A line of `most` turns, all of them held, with a wait standing in it
/// for each of `wakers`, in their order: tickets 0, 1, 2 and so on.
fn line_of(most: usize, wakers: &[Waker]) -> Queue {
    let mut queue = Queue::new(most);
    for _ in 0..most {
        assert!(queue.take());
    }
    for (at, waker) in wakers.iter().enumerate() {
        let mut ticket = None;
        let (taken, after) = queue.ask(&mut ticket, waker);
        assert!(!taken);
        assert!(after.next.is_none() && after.spent.is_none());
        assert_eq!(ticket, u64::try_from(at).ok());
    }
    queue
}

/// The tickets of the waits standing in `queue`, from its head.
fn tickets(queue: &Queue) -> Vec<u64> {
    queue.waiting.iter().map(|waiter| waiter.ticket).collect()
}

#[test]
fn a_new_line_is_idle_and_holds_what_it_was_made_for() {
    let queue = Queue::new(3);
    assert!(queue.idle());
    assert_eq!((queue.most, queue.holders(), queue.waiting()), (3, 0, 0));
    assert_eq!(queue.drawn, 0);
    assert_eq!(Queue::single().most, 1);
}

#[test]
fn as_many_turns_are_taken_as_the_line_has() {
    let mut queue = Queue::new(2);
    assert!(queue.take());
    assert_eq!(queue.holders(), 1);
    assert!(!queue.idle(), "one holds a turn");
    assert!(queue.take());
    assert_eq!(queue.holders(), 2);
    assert!(!queue.take(), "no room is left");
    assert_eq!(queue.holders(), 2);

    let mut single = Queue::single();
    assert!(single.take());
    assert!(!single.take());
    assert_eq!(single.holders(), 1);
}

#[test]
fn a_wait_that_asks_where_there_is_room_holds_a_turn_and_no_ticket() {
    let (counted, waker) = Counted::waker();
    let mut queue = Queue::single();
    let mut ticket = None;
    let (taken, after) = queue.ask(&mut ticket, &waker);
    assert!(taken);
    assert!(after.next.is_none() && after.spent.is_none());
    assert_eq!(ticket, None);
    assert_eq!((queue.holders(), queue.waiting()), (1, 0));
    assert_eq!(counted.woken(), 0);
}

#[test]
fn waits_stand_in_line_in_the_order_they_ask() {
    let (_, waker) = Counted::waker();
    let queue = line_of(1, &[waker.clone(), waker.clone(), waker]);
    assert_eq!(tickets(&queue), [0, 1, 2]);
    assert_eq!(queue.drawn, 3);
    assert_eq!((queue.holders(), queue.waiting()), (1, 3));
    assert!(!queue.idle());
}

#[test]
fn a_ticket_wraps_rather_than_overflows() {
    let (_, waker) = Counted::waker();
    let mut queue = Queue::single();
    queue.drawn = u64::MAX;
    assert_eq!(queue.join(waker.clone()), u64::MAX);
    assert_eq!(queue.join(waker), 0);
    assert_eq!(tickets(&queue), [u64::MAX, 0]);
}

#[test]
fn a_turn_let_go_of_wakes_the_head_of_the_line_which_stays_in_it() {
    let (first, first_waker) = Counted::waker();
    let (second, second_waker) = Counted::waker();
    let mut queue = line_of(1, &[first_waker, second_waker]);

    let after = queue.pass();
    assert_eq!((queue.holders(), queue.waiting()), (0, 2));
    assert!(!queue.idle(), "two wait for the turn");
    assert!(after.spent.is_none());
    assert_eq!(first.woken(), 0, "the caller wakes it, the line does not");
    after.settle();
    assert_eq!((first.woken(), second.woken()), (1, 0));
}

#[test]
fn letting_go_where_nobody_waits_wakes_nobody_and_never_counts_below_none() {
    let mut queue = Queue::single();
    assert!(queue.take());
    let after = queue.pass();
    assert!(after.next.is_none() && after.spent.is_none());
    assert!(queue.idle());
    let _ = queue.pass();
    assert_eq!(queue.holders(), 0);
    assert!(queue.take());
}

#[test]
fn only_the_head_of_the_line_takes_a_turn_and_only_where_there_is_room() {
    let (_, waker) = Counted::waker();
    let mut queue = line_of(1, &[waker.clone(), waker.clone()]);

    let mut head = Some(0);
    let (taken, after) = queue.ask(&mut head, &waker);
    assert!(!taken, "the turn is still held");
    assert!(after.next.is_none() && after.spent.is_some());
    assert_eq!(head, Some(0));

    queue.pass().settle();
    let mut behind = Some(1);
    let (taken, after) = queue.ask(&mut behind, &waker);
    assert!(!taken, "it is not the head of the line");
    assert!(after.next.is_none() && after.spent.is_some());
    assert_eq!(behind, Some(1), "it keeps its place");
    assert_eq!(tickets(&queue), [0, 1]);

    let (taken, after) = queue.ask(&mut head, &waker);
    assert!(taken);
    assert_eq!(head, None, "a holder stands in no line");
    assert!(after.spent.is_some(), "the waker it stood in line with");
    assert!(after.next.is_none(), "no room is left for the one behind");
    assert_eq!((queue.holders(), tickets(&queue)), (1, vec![1]));
}

#[test]
fn a_head_that_takes_a_turn_and_leaves_room_wakes_the_one_behind_it() {
    let (first, first_waker) = Counted::waker();
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let woken = || (first.woken(), second.woken(), third.woken());
    let mut queue = line_of(2, &[first_waker.clone(), second_waker.clone(), third_waker]);

    queue.pass().settle();
    queue.pass().settle();
    assert_eq!(woken(), (2, 0, 0), "each turn let go of wakes the head");

    let mut head = Some(0);
    let (taken, after) = queue.ask(&mut head, &first_waker);
    assert!(taken);
    after.settle();
    assert_eq!(woken(), (2, 1, 0), "room is left for one more");

    let mut next = Some(1);
    let (taken, after) = queue.ask(&mut next, &second_waker);
    assert!(taken);
    after.settle();
    assert_eq!(woken(), (2, 1, 0), "no room is left for the third");
    assert_eq!((queue.holders(), queue.waiting()), (2, 1));
}

#[test]
fn a_newcomer_goes_ahead_of_nobody() {
    let (_, waker) = Counted::waker();
    let mut queue = line_of(1, std::slice::from_ref(&waker));
    queue.pass().settle();
    assert_eq!((queue.holders(), queue.waiting()), (0, 1));
    assert!(!queue.take(), "there is room, and one waits for it");
    let mut newcomer = None;
    let (taken, _) = queue.ask(&mut newcomer, &waker);
    assert!(!taken);
    assert_eq!(newcomer, Some(1));
    assert_eq!(queue.holders(), 0);
}

#[test]
fn a_wait_asked_again_is_woken_by_the_waker_it_was_last_polled_with() {
    let (old, old_waker) = Counted::waker();
    let (new, new_waker) = Counted::waker();
    let (other, other_waker) = Counted::waker();
    let mut queue = line_of(1, &[old_waker, other_waker]);

    let mut ticket = Some(0);
    let (taken, after) = queue.ask(&mut ticket, &new_waker);
    assert!(!taken);
    let Some(replaced) = after.spent else {
        panic!("it stood in line with a waker before");
    };
    replaced.wake();
    assert_eq!((old.woken(), new.woken(), other.woken()), (1, 0, 0));
    assert_eq!(tickets(&queue), [0, 1], "nobody moved");

    queue.pass().settle();
    assert_eq!((old.woken(), new.woken(), other.woken()), (1, 1, 0));
}

#[test]
fn a_wait_behind_the_head_keeps_its_own_waker_when_the_head_is_asked_again() {
    let (head, head_waker) = Counted::waker();
    let (behind, behind_waker) = Counted::waker();
    let (new, new_waker) = Counted::waker();
    let mut queue = line_of(1, &[head_waker, behind_waker]);

    let mut ticket = Some(1);
    let (_, after) = queue.ask(&mut ticket, &new_waker);
    let Some(replaced) = after.spent else {
        panic!("it stood in line with a waker before");
    };
    replaced.wake();
    assert_eq!((head.woken(), behind.woken(), new.woken()), (0, 1, 0));
    queue.pass().settle();
    assert_eq!((head.woken(), behind.woken(), new.woken()), (1, 1, 0));
}

#[test]
fn a_wait_nobody_knows_has_no_waker_to_replace_and_takes_no_turn() {
    let (counted, waker) = Counted::waker();
    let mut queue = line_of(1, std::slice::from_ref(&waker));
    assert!(queue.rewake(7, waker.clone()).is_none());
    queue.pass().settle();
    let mut stranger = Some(7);
    let (taken, after) = queue.ask(&mut stranger, &waker);
    assert!(!taken, "there is room, and it is the head's");
    assert!(after.next.is_none() && after.spent.is_none());
    assert_eq!(stranger, Some(7));
    assert_eq!(tickets(&queue), [0]);
    assert_eq!(
        counted.woken(),
        1,
        "the head was woken as the turn was let go of"
    );
}

#[test]
fn a_wait_that_leaves_a_line_with_no_room_takes_its_waker_and_wakes_nobody() {
    let (first, first_waker) = Counted::waker();
    let (second, second_waker) = Counted::waker();
    let (third, third_waker) = Counted::waker();
    let woken = || (first.woken(), second.woken(), third.woken());
    let mut queue = line_of(1, &[first_waker, second_waker, third_waker]);

    let after = queue.leave(1);
    assert_eq!(tickets(&queue), [0, 2]);
    assert!(after.next.is_none(), "nobody is woken for nothing");
    let Some(own) = after.spent else {
        panic!("it stood in the middle of the line");
    };
    own.wake();
    assert_eq!(woken(), (0, 1, 0));

    let after = queue.leave(0);
    assert_eq!(tickets(&queue), [2]);
    assert!(after.next.is_none());
    let Some(own) = after.spent else {
        panic!("it stood at the head of the line");
    };
    own.wake();
    assert_eq!(woken(), (1, 1, 0));
    assert_eq!(queue.holders(), 1);
}

#[test]
fn a_head_that_leaves_where_there_is_room_wakes_the_next_in_its_place() {
    let (first, first_waker) = Counted::waker();
    let (second, second_waker) = Counted::waker();
    let mut queue = line_of(1, &[first_waker, second_waker]);
    queue.pass().settle();
    assert_eq!((first.woken(), second.woken()), (1, 0));

    let after = queue.leave(0);
    assert!(after.spent.is_some());
    after.settle();
    assert_eq!((first.woken(), second.woken()), (1, 1));
    assert_eq!((queue.holders(), tickets(&queue)), (0, vec![1]));
    assert!(!queue.idle(), "one still waits");

    queue.leave(1).settle();
    assert_eq!((first.woken(), second.woken()), (1, 1));
    assert!(queue.idle());
}

#[test]
fn a_wait_nobody_knows_leaves_nothing_behind() {
    let (counted, waker) = Counted::waker();
    let mut queue = line_of(1, std::slice::from_ref(&waker));
    let after = queue.leave(7);
    assert!(after.next.is_none() && after.spent.is_none());
    assert_eq!(tickets(&queue), [0]);
    assert_eq!(queue.holders(), 1);
    assert_eq!(counted.woken(), 0);
}

#[test]
fn settling_wakes_the_head_and_no_waker_that_left() {
    let (next, next_waker) = Counted::waker();
    let (spent, spent_waker) = Counted::waker();
    After::default().settle();
    After {
        next: None,
        spent: Some(spent_waker.clone()),
    }
    .settle();
    assert_eq!((next.woken(), spent.woken()), (0, 0));
    After {
        next: Some(next_waker),
        spent: Some(spent_waker),
    }
    .settle();
    assert_eq!((next.woken(), spent.woken()), (1, 0));
}
