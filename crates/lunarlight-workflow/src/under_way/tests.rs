//! A try polled by several: each is answered what it came to, whoever took it
//! there, and each is woken.

use std::sync::atomic::{AtomicU32, Ordering};

use lunarlight_testkit::answered;

use super::*;

/// How often a waker was woken.
#[derive(Default)]
struct Woken(AtomicU32);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl Woken {
    fn times(&self) -> u32 {
        self.0.load(Ordering::SeqCst)
    }
}

/// Work that is done once `gate` is opened, and the waker it was last polled
/// with.
#[derive(Clone, Default)]
struct Gate(Arc<Mutex<(bool, Option<Waker>)>>);

impl Gate {
    fn work(&self) -> Boxed<'static, Recorded> {
        let gate = Arc::clone(&self.0);
        Box::pin(poll_fn(move |context| {
            let mut gate = gate.lock().unwrap();
            if gate.0 {
                return Poll::Ready(Ok(b"done".to_vec()));
            }
            gate.1 = Some(context.waker().clone());
            Poll::Pending
        }))
    }

    /// Opens it, and wakes who waits.
    fn open(&self) {
        let waker = {
            let mut gate = self.0.lock().unwrap();
            gate.0 = true;
            gate.1.take().unwrap()
        };
        waker.wake();
    }
}

#[test]
fn whoever_polls_a_try_takes_it_further_and_each_is_woken_and_answered() {
    let (gate, under_way) = (Gate::default(), UnderWay::default());
    let begun = under_way.begin("charge", false, gate.work());
    let (one, two) = (Arc::new(Woken::default()), Arc::new(Woken::default()));
    let polled = |by: &Arc<Woken>| {
        let waker = Waker::from(Arc::clone(by));
        begun.poll(&Context::from_waker(&waker))
    };
    // One that polls twice is woken once.
    assert_eq!(polled(&one), Poll::Pending);
    assert_eq!(polled(&one), Poll::Pending);
    assert_eq!(polled(&two), Poll::Pending);
    gate.open();
    assert_eq!((one.times(), two.times()), (1, 1));
    // The one that finds it done wakes the other, which reads what it came to.
    let done = Poll::Ready(Ok(b"done".to_vec()));
    assert_eq!(polled(&two), done);
    assert_eq!(polled(&one), done);
}

#[test]
fn a_try_somebody_takes_further_at_the_moment_is_waited_for() {
    let under_way = UnderWay::default();
    let begun = under_way.begin("charge", false, Box::pin(async { Ok(Vec::new()) }));
    let held = begun.far.lock().unwrap();
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(Arc::clone(&woken));
    let context = Context::from_waker(&waker);
    assert_eq!(begun.poll(&context), Poll::Pending);
    drop(held);
    begun.waiting.wake_all();
    assert_eq!(woken.times(), 1);
    assert_eq!(begun.poll(&context), Poll::Ready(Ok(Vec::new())));
}

#[test]
fn a_body_is_still_a_turn_after_the_last_record_and_what_was_let_go_of_is_none() {
    let (gate, let_go) = (Gate::default(), Gate::default());
    let under_way = UnderWay::default();
    drop(under_way.begin("wrap", false, let_go.work()));
    let begun = under_way.begin("charge", false, gate.work());
    assert_eq!(under_way.records.lock().unwrap().len(), 1);
    let mut still = Box::pin(under_way.still());
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(Arc::clone(&woken));
    let mut context = Context::from_waker(&waker);
    assert!(still.as_mut().poll(&mut context).is_pending());
    assert_eq!(woken.times(), 0);
    gate.open();
    // The branch is given a turn, in which it begins the next.
    assert!(still.as_mut().poll(&mut context).is_pending());
    let next = Gate::default();
    let second = under_way.begin("ship", false, next.work());
    assert!(still.as_mut().poll(&mut context).is_pending());
    next.open();
    assert!(still.as_mut().poll(&mut context).is_pending());
    assert!(still.as_mut().poll(&mut context).is_ready());
    for one in [begun, second] {
        assert_eq!(answered(one.came()).unwrap(), Ok(b"done".to_vec()));
    }
}

#[test]
fn a_body_is_given_the_turn_a_step_asks_for_at_once_and_no_other() {
    let under_way = UnderWay::default();
    let stopping = Box::pin(under_way.still());
    assert_eq!(answered(under_way.driven(stopping)), Ok(()));
    let waiting = Box::pin(std::future::pending::<()>());
    assert!(answered(under_way.driven(waiting)).is_err());
}

#[test]
fn a_failure_waits_for_the_work_beside_it_and_no_sleep_and_holds_all_else_back() {
    let (work, sleep) = (Gate::default(), Gate::default());
    let under_way = UnderWay::default();
    let charge = under_way.begin("charge", false, work.work());
    let nap = under_way.begin("nap", true, sleep.work());
    let mut context = Context::from_waker(Waker::noop());
    let mut failing = Box::pin(under_way.worked());
    assert!(failing.as_mut().poll(&mut context).is_pending());
    // Nothing is begun before the failure is handed on, and then it is woken.
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(Arc::clone(&woken));
    let mut held = Context::from_waker(&waker);
    let mut beginning = Box::pin(under_way.settled());
    assert!(beginning.as_mut().poll(&mut held).is_pending());
    work.open();
    assert_eq!((woken.times(), under_way.turn()), (0, false));
    assert!(failing.as_mut().poll(&mut context).is_ready());
    assert_eq!((woken.times(), under_way.turn()), (1, true));
    assert!(beginning.as_mut().poll(&mut held).is_ready());
    // The sleep is as it was: polled by nobody.
    let polled = nap.poll(&context);
    assert_eq!(polled, Poll::Pending);
    sleep.open();
    for one in [charge, nap] {
        assert_eq!(answered(one.came()).unwrap(), Ok(b"done".to_vec()));
    }
}

#[test]
fn a_stop_is_handed_on_after_every_failure() {
    let work = Gate::default();
    let under_way = UnderWay::default();
    let _charge = under_way.begin("charge", false, work.work());
    let mut context = Context::from_waker(Waker::noop());
    let mut failing = Box::pin(under_way.worked());
    let mut still = Box::pin(under_way.still());
    assert!(failing.as_mut().poll(&mut context).is_pending());
    work.open();
    for _ in 0..3 {
        assert!(still.as_mut().poll(&mut context).is_pending());
    }
    drop(failing);
    assert!(still.as_mut().poll(&mut context).is_pending());
    assert!(still.as_mut().poll(&mut context).is_ready());
}

#[test]
fn a_step_is_named_to_what_its_own_work_asks_and_to_nothing_else() {
    let under_way = Arc::new(UnderWay::default());
    let (asking, seen) = (Arc::clone(&under_way), Arc::new(Mutex::new(None)));
    let kept = Arc::clone(&seen);
    let work = async move {
        *kept.lock().unwrap() = asking.asking();
        Ok(Vec::new())
    };
    let begun = under_way.begin("charge", false, Box::pin(work));
    assert_eq!(under_way.asking(), None);
    assert_eq!(answered(begun.came()).unwrap(), Ok(Vec::new()));
    assert_eq!(seen.lock().unwrap().as_deref(), Some("charge"));
    assert_eq!(under_way.asking(), None);
}

#[test]
fn a_try_whose_work_panicked_is_no_deadlock() {
    let begun = UnderWay::default().begin("charge", false, Box::pin(async { Ok(Vec::new()) }));
    let poisoning = Arc::clone(&begun);
    let panicked = std::thread::scope(|scope| {
        let held = move || {
            let _held = poisoning.far.lock().unwrap();
            panic!("the work panicked");
        };
        scope.spawn(held).join().is_err()
    });
    assert!(panicked);
    assert_eq!(answered(begun.came()).unwrap(), Ok(Vec::new()));
}
