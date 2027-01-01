use std::collections::VecDeque;
use std::future::{pending, poll_fn, ready};
use std::num::NonZeroUsize;
use std::pin::pin;

use lunarlight_testkit::{Counted, poll_with};

use super::*;

/// A flag that is set from outside, and the wait for it.
#[derive(Clone, Default)]
struct Flag(Rc<RefCell<(bool, Option<Waker>)>>);

impl Flag {
    fn set(&self) {
        let waker = {
            let mut flag = self.0.borrow_mut();
            flag.0 = true;
            flag.1.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn wait(&self) -> Local {
        let flag = self.clone();
        Box::pin(poll_fn(move |context| {
            let mut flag = flag.0.borrow_mut();
            if flag.0 {
                return Poll::Ready(());
            }
            flag.1 = Some(context.waker().clone());
            Poll::Pending
        }))
    }
}

/// By which of its crossings a request was asked to go on, each time in turn,
/// shared with the crossings it made.
type Crossed = Arc<Mutex<Vec<usize>>>;

/// A request whose beats and crossings end as the test says.
#[derive(Clone, Default)]
struct Given {
    beat: Rc<RefCell<Flag>>,
    crossings: Rc<RefCell<VecDeque<Flag>>>,
    /// How many crossings it made.
    made: Rc<Cell<usize>>,
    crossed: Crossed,
}

impl Given {
    /// Ends the beat it waits for.
    fn beats(&self) {
        let beat = self.beat.borrow().clone();
        beat.set();
    }

    /// Runs what a crossing that was called leads to, in this request's turn.
    fn crosses(&self) {
        let crossing = self.crossings.borrow_mut().pop_front();
        crossing.unwrap().set();
    }

    fn crossed(&self) -> usize {
        self.crossed.lock().unwrap().len()
    }
}

impl Turns for Given {
    fn beat(&self) -> Local {
        *self.beat.borrow_mut() = Flag::default();
        self.beat.borrow().wait()
    }

    fn crossing(&self) -> (Crosses, Local) {
        let flag = Flag::default();
        self.crossings.borrow_mut().push_back(flag.clone());
        let at = self.made.get();
        self.made.set(at.saturating_add(1));
        let crossed = Arc::clone(&self.crossed);
        let crosses = move || crossed.lock().unwrap().push(at);
        (Arc::new(crosses), flag.wait())
    }
}

/// `future` of a request of its own, `given`, among `live`.
fn of<T: 'static>(
    given: &Given,
    live: &Rc<Live>,
    misses: u64,
    future: impl Future<Output = T> + 'static,
) -> Apart<Given, T> {
    Apart::new(given.clone(), Rc::clone(live), Misses(misses), future)
}

/// One turn at `line`, which the work holds until `ends`, and then its name.
fn held(
    line: &Rc<lunarlight_lock::Line>,
    ends: &Flag,
    name: u32,
) -> impl Future<Output = u32> + use<> {
    let (line, ends) = (Rc::clone(line), ends.wait());
    async move {
        let _turn = line.enter().await;
        ends.await;
        name
    }
}

#[test]
fn work_that_waits_for_nothing_answers_at_its_first_poll() {
    let live = Rc::new(Live::new());
    let apart = pin!(of(&Given::default(), &live, 8, ready(7)));
    assert_eq!(poll_with(apart, Waker::noop()), Poll::Ready(7));
    assert_eq!(
        format!("{:?}", of(&Given::default(), &live, 8, ready(7))),
        "Apart { .. }"
    );
}

#[test]
fn what_another_request_wakes_is_polled_in_its_own_turn() {
    let live = Rc::new(Live::new());
    let (given, flag, polls) = (Given::default(), Flag::default(), Rc::new(Cell::new(0_u32)));
    let (mut waits, counts) = (flag.wait(), Rc::clone(&polls));
    let work = poll_fn(move |context| {
        counts.set(counts.get().saturating_add(1));
        waits.as_mut().poll(context)
    });
    let (counted, waker) = Counted::waker();
    let mut apart = pin!(of(&given, &live, 8, work));
    assert_eq!(poll_with(apart.as_mut(), &waker), Poll::Pending);
    // A poll that nothing woke the work for, as a beat's is, leaves it alone.
    assert_eq!(poll_with(apart.as_mut(), &waker), Poll::Pending);
    assert_eq!(polls.get(), 1);
    // Woken from elsewhere it is asked to cross, once, and the executor is not.
    flag.set();
    assert_eq!((given.crossed(), counted.woken(), polls.get()), (1, 0, 1));
    given.crosses();
    assert_eq!(counted.woken(), 1);
    assert_eq!(poll_with(apart, &waker), Poll::Ready(()));
    assert_eq!(polls.get(), 2);
}

#[test]
fn work_that_wakes_itself_as_it_is_polled_goes_on_by_the_next_crossing() {
    let live = Rc::new(Live::new());
    let (given, times) = (Given::default(), Cell::new(0_u32));
    let work = poll_fn(move |context| {
        times.set(times.get().saturating_add(1));
        // Woken twice it crosses once.
        context.waker().wake_by_ref();
        let owned = context.waker().clone();
        owned.wake();
        if times.get() == 3 {
            Poll::Ready(times.get())
        } else {
            Poll::Pending
        }
    });
    let mut apart = pin!(of(&given, &live, 8, work));
    assert_eq!(poll_with(apart.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(given.crossed(), 1);
    given.crosses();
    assert_eq!(poll_with(apart.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(given.crossed(), 2);
    // Each time by the crossing made last, as one that was called is over.
    assert_eq!(*given.crossed.lock().unwrap(), [0, 1]);
    given.crosses();
    assert_eq!(poll_with(apart, Waker::noop()), Poll::Ready(3));
}

#[test]
fn a_request_that_is_cut_gives_its_turn_back_to_the_next_in_line() {
    let live = Rc::new(Live::new());
    let queue = Rc::new(lunarlight_lock::Line::new(NonZeroUsize::MIN));
    let ends = [(); 3].map(|()| Flag::default());
    let given = [(); 3].map(|()| Given::default());
    let [first, second, third] = [0, 1, 2].map(|at: usize| {
        let name = u32::try_from(at).unwrap();
        of(&given[at], &live, 2, held(&queue, &ends[at], name))
    });
    let mut first = pin!(first);
    let mut second = pin!(second);
    let mut third = pin!(third);
    for apart in [first.as_mut(), second.as_mut(), third.as_mut()] {
        assert_eq!(poll_with(apart, Waker::noop()), Poll::Pending);
    }
    assert_eq!((queue.holders(), queue.waiting()), (1, 2));
    // The first is polled no more. The others beat, and it is let go of once it
    // missed more rounds than it may.
    for beat in 0..3 {
        assert_eq!(queue.waiting(), 2, "after {beat} beats");
        given[1].beats();
        given[2].beats();
        assert_eq!(poll_with(second.as_mut(), Waker::noop()), Poll::Pending);
        assert_eq!(poll_with(third.as_mut(), Waker::noop()), Poll::Pending);
    }
    assert_eq!((given[1].crossed(), given[2].crossed()), (1, 0));
    assert_eq!(live.under_way(), 2);
    given[1].crosses();
    ends[1].set();
    assert_eq!(poll_with(second, Waker::noop()), Poll::Ready(1));
    given[2].crosses();
    ends[2].set();
    assert_eq!(poll_with(third, Waker::noop()), Poll::Ready(2));
    assert_eq!((queue.holders(), queue.waiting()), (0, 0));
    // Were the first polled after all, it has nothing to go on with.
    assert_eq!(poll_with(first, Waker::noop()), Poll::Pending);
}

#[test]
fn a_lone_request_beats_for_itself_and_lets_go_of_one_that_is_gone() {
    let live = Rc::new(Live::new());
    let (gone, given) = (Given::default(), Given::default());
    let mut left = of(&gone, &live, 1, pending::<()>());
    let mut apart = pin!(of(&given, &live, 1, pending::<()>()));
    for under_way in [2, 2, 1, 1] {
        assert_eq!(live.under_way(), under_way);
        given.beats();
        assert_eq!(poll_with(apart.as_mut(), Waker::noop()), Poll::Pending);
    }
    assert_eq!(live.under_way(), 1);
    // Were it polled after all, for the first time, there is nothing to poll.
    assert_eq!(poll_with(Pin::new(&mut left), Waker::noop()), Poll::Pending);
    drop(left);
    assert_eq!(live.under_way(), 1);
}

#[test]
fn a_request_that_beats_with_the_others_is_let_go_of_by_none() {
    let live = Rc::new(Live::new());
    let given = [(); 2].map(|()| Given::default());
    let [one, other] = [0, 1].map(|at: usize| of(&given[at], &live, 1, pending::<()>()));
    let mut one = pin!(one);
    let mut other = pin!(other);
    for _ in 0..20 {
        for (given, apart) in given.iter().zip([one.as_mut(), other.as_mut()]) {
            given.beats();
            assert_eq!(poll_with(apart, Waker::noop()), Poll::Pending);
        }
    }
    assert_eq!(live.under_way(), 2);
}

#[test]
fn work_begun_by_other_work_may_miss_as_many_beats_as_that_may() {
    const { assert!(Misses::OBJECT.0 > Misses::EVENT.0) };
    let live = Rc::new(Live::new());
    assert_eq!(live.misses(), Misses::EVENT);
    let (within, seen) = (Rc::clone(&live), Rc::new(Cell::new(Misses::EVENT)));
    let told = Rc::clone(&seen);
    let work = async move { told.set(within.misses()) };
    let apart = Apart::new(Given::default(), Rc::clone(&live), Misses::OBJECT, work);
    assert_eq!(poll_with(pin!(apart), Waker::noop()), Poll::Ready(()));
    assert_eq!(seen.get(), Misses::OBJECT);
    assert_eq!(live.misses(), Misses::EVENT);
}

#[test]
fn work_that_is_dropped_is_not_under_way() {
    let live = Rc::new(Live::new());
    let apart = of(&Given::default(), &live, 8, pending::<()>());
    assert_eq!(live.under_way(), 1);
    drop(apart);
    assert_eq!(live.under_way(), 0);
}
