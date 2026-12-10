use std::sync::Mutex;

use super::*;
use crate::conformance::together;
use crate::testing::{a_turn, finished};

const SECOND: Duration = Duration::from_secs(1);

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

/// Polls `future` once, with a waker that notes `name` where it is woken.
fn polled<F: Future<Output = ()>>(
    future: Pin<&mut F>,
    name: u8,
    woken: &Arc<Mutex<Vec<u8>>>,
) -> bool {
    struct Notes(u8, Arc<Mutex<Vec<u8>>>);
    impl Wake for Notes {
        fn wake(self: Arc<Self>) {
            self.1.lock().unwrap().push(self.0);
        }
    }
    let waker = Waker::from(Arc::new(Notes(name, Arc::clone(woken))));
    future.poll(&mut Context::from_waker(&waker)).is_ready()
}

#[test]
fn the_clock_moves_when_it_is_told_to_and_its_clones_with_it() {
    let clock = FakeClock::at(at(1_000));
    let clone = clock.clone();
    assert_eq!((clock.now(), clock.now()), (at(1_000), at(1_000)));
    clock.advance(5 * SECOND);
    assert_eq!(clone.now(), at(1_005));
    clock.set(at(10));
    assert_eq!(clone.now(), at(10));
    clock.advance(Duration::MAX);
    assert_eq!(clone.now(), Timestamp::MAX);
}

#[test]
fn a_wait_is_over_when_as_much_time_has_passed() {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    let woken = Arc::default();
    let mut wait = pin!(timer.sleep(2 * SECOND));
    assert!(!polled(wait.as_mut(), 1, &woken));
    clock.set(at(1_000));
    assert!(!polled(wait.as_mut(), 1, &woken), "only the clock was set");
    clock.advance(SECOND);
    assert!(!polled(wait.as_mut(), 1, &woken));
    assert!(woken.lock().unwrap().is_empty());
    clock.advance(SECOND);
    assert_eq!(*woken.lock().unwrap(), [1]);
    assert!(polled(wait, 1, &woken));
    finished(timer.sleep(Duration::ZERO));
    assert_eq!(timer.waits(), [2 * SECOND, Duration::ZERO]);
}

#[test]
fn who_waits_is_woken_in_order_and_who_gave_up_is_not() {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    let woken = Arc::default();
    let waits = [(1, 3), (2, 1), (3, 2), (4, 1), (5, 9)];
    let mut waits: Vec<_> = waits
        .into_iter()
        .map(|(name, seconds)| (name, Box::pin(timer.sleep(seconds * SECOND))))
        .collect();
    // Asked in one order and polled in another: the first is what counts.
    for (name, wait) in waits.iter_mut().rev() {
        assert!(!polled(wait.as_mut(), *name, &woken));
    }
    drop(waits.remove(2));
    clock.advance(5 * SECOND);
    assert_eq!(*woken.lock().unwrap(), [2, 4, 1]);
}

#[test]
fn work_that_waits_is_run_in_the_time_its_waits_need() {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    let (clock, timer) = (&clock, &timer);
    let noted = Mutex::new(Vec::new());
    let work = [(1, 2), (2, 3), (3, 0)].map(|(name, seconds)| {
        let noted = &noted;
        async move {
            for _ in 0..2 {
                timer.sleep(seconds * SECOND).await;
                noted.lock().unwrap().push((name, clock.now()));
            }
        }
    });
    finished(timer.run(together(work)));
    assert_eq!(
        noted.into_inner().unwrap(),
        [
            (3, at(0)),
            (3, at(0)),
            (1, at(2)),
            (2, at(3)),
            (1, at(4)),
            (2, at(6))
        ]
    );
}

#[test]
fn no_time_passes_while_some_of_the_work_goes_on() {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    let noted = Mutex::new(Vec::new());
    let goes_on = async {
        for _ in 0..3 {
            poll_fn({
                let mut had = false;
                move |context| {
                    if std::mem::replace(&mut had, true) {
                        return Poll::Ready(());
                    }
                    context.waker().wake_by_ref();
                    Poll::Pending
                }
            })
            .await;
        }
        noted.lock().unwrap().push(clock.now());
    };
    let waits = async {
        timer.sleep(SECOND).await;
        noted.lock().unwrap().push(clock.now());
    };
    let work: [Pin<Box<dyn Future<Output = ()>>>; 2] = [Box::pin(waits), Box::pin(goes_on)];
    finished(timer.run(together(work)));
    assert_eq!(noted.into_inner().unwrap(), [at(0), at(1)]);
}

/// Nothing is there to let pass, and it is not the timer that is waited for.
#[test]
fn work_that_waits_for_something_else_is_left_to_it() {
    let timer = FakeTimer::default();
    finished(timer.run(a_turn()));
    assert_eq!(timer.waits(), []);
    assert_eq!(timer.0.now(), at(0));
}

/// A runtime asks again when it is woken and not before.
#[test]
fn work_is_gone_on_with_when_another_s_wait_is_over() {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    let woken = Arc::default();
    let mut another = pin!(timer.sleep(SECOND));
    assert!(!polled(another.as_mut(), 2, &woken));
    let mut work = pin!(timer.run(async {
        timer.sleep(2 * SECOND).await;
        timer.sleep(SECOND).await;
    }));
    let mut turns = 0;
    while !polled(work.as_mut(), 1, &woken) {
        turns += 1;
        let mut woken = woken.lock().unwrap();
        assert!(woken.contains(&1), "nobody will ask again");
        assert_eq!(
            woken.contains(&2),
            turns == 1,
            "the other waits for a second"
        );
        woken.clear();
    }
    assert_eq!(clock.now(), at(3));
}

#[test]
fn work_is_run_here_with_its_waits_let_pass_and_what_waits_for_nothing_is_said_to() {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    let mut yielded = false;
    // A turn given to others, as a runtime's `yield_now` gives one.
    let turn = std::future::poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    });
    let work = async {
        turn.await;
        timer.sleep(SECOND).await;
        timer.sleep(SECOND * 2).await;
        7
    };
    assert_eq!(timer.ran(work), Ok(7));
    assert_eq!(clock.now(), at(3));
    assert_eq!(timer.waits(), [SECOND, SECOND * 2]);
    assert_eq!(timer.ran(std::future::ready(1)), Ok(1));
    assert_eq!(
        timer.ran(std::future::pending::<()>()),
        Err(crate::StillWaiting)
    );
    assert_eq!(clock.now(), at(3));
}
