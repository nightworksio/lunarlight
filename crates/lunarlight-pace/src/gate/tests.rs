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

impl Counted {
    fn waker() -> (Arc<Self>, Waker) {
        let counted = Arc::new(Self::default());
        let waker = Waker::from(Arc::clone(&counted));
        (counted, waker)
    }

    fn woken(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

fn gate(most: usize) -> Gate {
    Gate::new(NonZeroUsize::new(most).unwrap())
}

/// What one poll of `entering` answers, woken by `waker`.
fn poll<'g>(entering: Pin<&mut Entering<'g>>, waker: &Waker) -> Poll<Inside<'g>> {
    entering.poll(&mut Context::from_waker(waker))
}

#[test]
fn as_many_go_in_as_there_is_room_for_and_the_rest_wait() {
    let gate = gate(2);
    let (_, waker) = Counted::waker();
    let first = pin!(gate.enter());
    let second = pin!(gate.enter());
    let mut third = pin!(gate.enter());
    let Poll::Ready(first) = poll(first, &waker) else {
        panic!("there is room for the first");
    };
    let Poll::Ready(second) = poll(second, &waker) else {
        panic!("there is room for the second");
    };
    assert!(poll(third.as_mut(), &waker).is_pending());
    assert_eq!((gate.inside(), gate.waiting()), (2, 1));
    drop(first);
    assert_eq!((gate.inside(), gate.waiting()), (1, 1));
    let Poll::Ready(third) = poll(third, &waker) else {
        panic!("the first made room");
    };
    assert_eq!((gate.inside(), gate.waiting()), (2, 0));
    drop((second, third));
    assert_eq!((gate.inside(), gate.waiting()), (0, 0));
}

#[test]
fn those_that_wait_go_in_in_the_order_they_came_and_a_newcomer_goes_ahead_of_none() {
    let gate = gate(1);
    let (_, waker) = Counted::waker();
    let (early, early_waker) = Counted::waker();
    let (late, late_waker) = Counted::waker();
    let Poll::Ready(inside) = poll(pin!(gate.enter()), &waker) else {
        panic!("there is room");
    };
    let mut early_entering = pin!(gate.enter());
    let mut late_entering = pin!(gate.enter());
    assert!(poll(early_entering.as_mut(), &early_waker).is_pending());
    assert!(poll(late_entering.as_mut(), &late_waker).is_pending());
    drop(inside);
    // The first that waits is woken, and only it.
    assert_eq!((early.woken(), late.woken()), (1, 0));
    // Asked first, the later one still waits, and so does a newcomer.
    assert!(poll(late_entering.as_mut(), &late_waker).is_pending());
    let mut newcomer = pin!(gate.enter());
    assert!(poll(newcomer.as_mut(), &waker).is_pending());
    assert_eq!((gate.inside(), gate.waiting()), (0, 3));
    let Poll::Ready(early_inside) = poll(early_entering, &early_waker) else {
        panic!("its turn came first");
    };
    // No room was left over, so nobody else was woken.
    assert_eq!(late.woken(), 0);
    drop(early_inside);
    assert_eq!(late.woken(), 1);
    assert!(poll(late_entering, &late_waker).is_ready());
}

#[test]
fn room_left_over_is_handed_on_to_the_next_that_waits() {
    let gate = gate(2);
    let (_, waker) = Counted::waker();
    let (_, first_waker) = Counted::waker();
    let (second, second_waker) = Counted::waker();
    let Poll::Ready(one) = poll(pin!(gate.enter()), &waker) else {
        panic!("there is room");
    };
    let Poll::Ready(two) = poll(pin!(gate.enter()), &waker) else {
        panic!("there is room");
    };
    let mut first = pin!(gate.enter());
    let mut later = pin!(gate.enter());
    assert!(poll(first.as_mut(), &first_waker).is_pending());
    assert!(poll(later.as_mut(), &second_waker).is_pending());
    drop((one, two));
    assert_eq!(second.woken(), 0);
    let Poll::Ready(_first) = poll(first, &first_waker) else {
        panic!("there is room");
    };
    assert_eq!(second.woken(), 1);
    assert!(poll(later, &second_waker).is_ready());
}

#[test]
fn one_given_up_while_it_waits_gives_its_place_to_the_next() {
    let gate = gate(1);
    let (_, waker) = Counted::waker();
    let (next, next_waker) = Counted::waker();
    let Poll::Ready(inside) = poll(pin!(gate.enter()), &waker) else {
        panic!("there is room");
    };
    let mut given_up = Box::pin(gate.enter());
    let mut later = pin!(gate.enter());
    assert!(poll(given_up.as_mut(), &waker).is_pending());
    assert!(poll(later.as_mut(), &next_waker).is_pending());
    // Given up while there is no room: the next is not woken for nothing.
    drop(given_up);
    assert_eq!((gate.waiting(), next.woken()), (1, 0));
    drop(inside);
    assert_eq!(next.woken(), 1);
    let mut woken_and_given_up = Box::pin(gate.enter());
    let (behind, behind_waker) = Counted::waker();
    assert!(poll(woken_and_given_up.as_mut(), &behind_waker).is_pending());
    // Woken for the room, it is given up before it takes it, and the one
    // behind it is woken in its place.
    let Poll::Ready(later_inside) = poll(later, &next_waker) else {
        panic!("its turn came");
    };
    let mut last = pin!(gate.enter());
    let (last_woken, last_waker) = Counted::waker();
    assert!(poll(last.as_mut(), &last_waker).is_pending());
    drop(later_inside);
    assert_eq!((behind.woken(), last_woken.woken()), (1, 0));
    drop(woken_and_given_up);
    assert_eq!(last_woken.woken(), 1);
    assert!(poll(last, &last_waker).is_ready());
}

#[test]
fn the_waker_of_the_latest_poll_is_the_one_woken() {
    let gate = gate(1);
    let (_, waker) = Counted::waker();
    let (stale, stale_waker) = Counted::waker();
    let (fresh, fresh_waker) = Counted::waker();
    let Poll::Ready(inside) = poll(pin!(gate.enter()), &waker) else {
        panic!("there is room");
    };
    let mut entering = pin!(gate.enter());
    assert!(poll(entering.as_mut(), &stale_waker).is_pending());
    assert!(poll(entering.as_mut(), &fresh_waker).is_pending());
    drop(inside);
    assert_eq!((stale.woken(), fresh.woken()), (0, 1));
    assert!(poll(entering, &fresh_waker).is_ready());
}

#[test]
fn a_finished_entry_gives_nothing_up_when_it_is_dropped() {
    let gate = gate(1);
    let (_, waker) = Counted::waker();
    let mut entering = Box::pin(gate.enter());
    let Poll::Ready(inside) = poll(entering.as_mut(), &waker) else {
        panic!("there is room");
    };
    drop(entering);
    assert_eq!((gate.inside(), gate.waiting()), (1, 0));
    drop(inside);
    assert_eq!(gate.inside(), 0);
}

#[test]
fn a_gate_s_state_held_by_a_thread_that_panicked_is_still_read() {
    let gate = gate(1);
    let held = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let _state = gate.state();
                panic!("while it holds the state");
            })
            .join()
    });
    assert!(held.is_err());
    let (_, waker) = Counted::waker();
    assert!(poll(pin!(gate.enter()), &waker).is_ready());
    assert_eq!(gate.inside(), 0);
}
