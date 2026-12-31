use std::future::pending;
use std::sync::Mutex;
use std::task::Poll;

use http::Request;
use lunarlight_clock::Timer;
use lunarlight_port::poll_once;
use lunarlight_testkit::{Counted, answered, poll_with};

use super::*;
use crate::{App, StartError, TestHost, Then};

/// A timer no wait of which ends.
struct Never;

impl Timer for Never {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        pending()
    }
}

/// A timer each wait of which is over at once.
struct Over;

impl Timer for Over {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }
}

/// What each piece's undone call was told, by the piece's name.
type Told = Arc<Mutex<Vec<(&'static str, Undone)>>>;

/// Where work is left, as `later` bounds it, cut by `timer`.
fn leave(later: Later, timer: impl Timer + Send + 'static) -> (Arc<Leftovers>, Leave) {
    let left = Arc::new(Leftovers::new(later));
    (Arc::clone(&left), Leave::new(left, Arc::new(timer)))
}

/// A bound of `places`.
fn places(places: usize) -> Later {
    Later::new(NonZeroUsize::new(places).unwrap())
}

/// `work`, left in a place of `leave` as `name`, its undone call writing
/// into `told`.
fn left(
    leave: &Leave,
    name: &'static str,
    work: impl Future<Output = ()> + Send + 'static,
    told: &Told,
) {
    let told = Arc::clone(told);
    leave
        .place()
        .unwrap()
        .leave(name, work, move |undone| async move {
            told.lock().unwrap().push((name, undone));
        });
}

#[test]
fn a_place_is_held_until_it_is_filled_and_its_work_done_or_it_is_dropped() {
    let (store, leave) = leave(places(2), Never);
    let told = Told::default();
    let first = leave.place().unwrap();
    left(&leave, "announce", async {}, &told);
    let busy = leave.place().unwrap_err();
    assert_eq!(busy.wait(), Later::RETRY_AFTER);
    drop(first);
    let again = leave.place().unwrap();
    drop(again);
    answered(store.started().unwrap()).unwrap();
    assert!(store.started().is_none(), "nothing is started twice");
    assert!(told.lock().unwrap().is_empty(), "work done is not undone");
    drop((leave.place().unwrap(), leave.place().unwrap()));
}

#[test]
fn a_request_that_finds_no_place_is_answered_503_with_the_wait() {
    let busy = Busy {
        wait: Duration::from_millis(1_500),
    };
    assert_eq!(busy.retry_after(), 2);
    let none = Busy {
        wait: Duration::ZERO,
    };
    assert_eq!(none.retry_after(), 1);
    let refusal = Refusal::from(Busy {
        wait: Later::RETRY_AFTER,
    });
    assert_eq!(refusal.kind(), "busy");
    assert_eq!(refusal.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refusal.headers().unwrap()[RETRY_AFTER], "30");
    assert_eq!(
        refusal.to_string(),
        "no place is left for the work the request would leave"
    );
}

#[test]
fn a_request_that_finds_no_place_says_its_kind() {
    assert_eq!(
        Busy {
            wait: Duration::ZERO
        }
        .kind(),
        "busy"
    );
}

#[cfg(feature = "problem")]
#[test]
fn no_place_left_is_explained_as_its_refusal_is() {
    use lunarlight_problem::Explain as _;
    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        BUSY = "ACME-1" { status: 503, title: "Busy", docs: "Wait." }
    }
    let busy = Busy {
        wait: Duration::from_secs(3),
    };
    let problem = busy.explain(BUSY);
    assert_eq!(
        problem.what(),
        "The application has as much work waiting as it takes."
    );
    assert_eq!(problem.means(), "Nothing the request asks for was done.");
    assert!(problem.todo().starts_with("Send it again once the wait"));
    assert_eq!(problem.detail(), Some(busy.to_string().as_str()));
}

#[test]
fn work_that_runs_for_its_deadline_is_cut_and_told_so() {
    let (store, leave) = leave(places(1).deadline(Duration::from_secs(1)), Over);
    let told = Told::default();
    left(&leave, "announce", pending(), &told);
    answered(store.started().unwrap()).unwrap();
    assert_eq!(*told.lock().unwrap(), [("announce", Undone::Late)]);
    drop(leave.place().expect("its place is let go of"));
}

#[test]
fn a_stop_names_the_work_that_waited_and_that_ran_and_tells_each() {
    let (store, leave) = leave(places(3), Never);
    let told = Told::default();
    left(&leave, "running", pending(), &told);
    let mut running = store.started().unwrap();
    assert!(poll_once(running.as_mut()).is_pending());
    left(&leave, "waiting", async {}, &told);
    let unfinished = store.undone();
    assert_eq!(unfinished.names(), ["running", "waiting"]);
    assert!(
        told.lock().unwrap().is_empty(),
        "nothing is told before it runs"
    );
    answered(unfinished.telling().unwrap()).unwrap();
    assert_eq!(
        *told.lock().unwrap(),
        [("running", Undone::Stopped), ("waiting", Undone::Stopped)]
    );
    assert!(store.started().is_none(), "what waited is not started");
    let again = store.undone();
    assert!(again.names().is_empty(), "each is named once");
    assert!(again.telling().is_none(), "and told once");
    drop(running);
    // The one that waited let its place go; the one that ran holds its own.
    let kept = (leave.place().unwrap(), leave.place().unwrap());
    assert!(leave.place().is_err());
    drop(kept);
}

#[test]
fn what_waits_for_work_is_woken_once_work_is_left() {
    let (store, leave) = leave(places(1), Never);
    let mut waiting = store.left();
    assert!(poll_once(waiting.as_mut()).is_pending());
    left(&leave, "announce", async {}, &Told::default());
    assert_eq!(poll_once(waiting.as_mut()), Poll::Ready(()));
    assert_eq!(poll_once(store.left()), Poll::Ready(()));
}

#[test]
fn what_waits_for_work_is_woken_once_however_often_it_was_polled() {
    let (store, leave) = leave(places(1), Never);
    let (count, waker) = Counted::waker();
    let mut waiting = store.left();
    assert!(poll_with(waiting.as_mut(), &waker).is_pending());
    assert!(poll_with(waiting.as_mut(), &waker).is_pending());
    left(&leave, "announce", async {}, &Told::default());
    assert_eq!(count.woken(), 1);
}

#[test]
fn a_store_a_place_and_what_is_unfinished_say_what_they_hold() {
    let (store, leave) = leave(places(1), Never);
    assert_eq!(
        format!("{leave:?}"),
        format!("Leave {{ later: {:?}, .. }}", places(1))
    );
    let place = leave.place().unwrap();
    assert_eq!(format!("{place:?}"), "Place { filled: false, .. }");
    place.leave("announce", async {}, |_| async {});
    assert_eq!(
        format!("{:?}", store.undone()),
        r#"Unfinished { names: ["announce"], .. }"#
    );
}

#[test]
fn each_undone_names_itself() {
    assert_eq!(Undone::Late.kind(), "late");
    assert_eq!(Undone::Stopped.kind(), "stopped");
    assert_eq!(
        Undone::Late.to_string(),
        "it ran for its deadline and was cut"
    );
    assert_eq!(
        Undone::Stopped.to_string(),
        "its host stopped before it was done"
    );
    let later = places(4)
        .deadline(Duration::from_secs(3))
        .retry_after(Duration::from_secs(9));
    assert_eq!(later.places().get(), 4);
    assert_eq!(later.within(), Duration::from_secs(3));
    assert_eq!(later.wait(), Duration::from_secs(9));
    assert_eq!(Later::new(NonZeroUsize::MIN).within(), Later::DEADLINE);
}

/// What the work the application's handler left wrote as it was done.
type Done = Arc<Mutex<Vec<&'static str>>>;

/// Leaves one piece of work, which writes `done`, or is refused for want of
/// a place.
async fn deliveries(leave: Leave, done: Arc<Done>) -> Result<&'static str, Refusal> {
    let place = leave.place()?;
    let done = Arc::clone(&done);
    place.leave(
        "announce",
        async move { done.lock().unwrap().push("done") },
        |_| async {},
    );
    Ok("taken")
}

/// Holds a place and lets it go.
async fn taken(leave: Leave) -> Result<&'static str, Refusal> {
    drop(leave.place()?);
    Ok("taken")
}

#[test]
fn an_application_does_the_work_its_handler_left_once_it_has_answered() {
    let done = Done::default();
    let app = App::new(Arc::clone(&done)).later(places(1));
    let app = app.post("/deliveries", deliveries).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let request = Request::post("/deliveries")
        .header("host", "localhost")
        .body(Vec::new())
        .unwrap();
    let answer = answered(host.answer(request)).unwrap();
    assert_eq!(answer.status(), 200);
    assert_eq!(*done.lock().unwrap(), ["done"]);
    assert!(host.app().afterwards(Then::Runs).is_none());
    assert_eq!(host.app().undone().names(), [] as [String; 0]);
    assert!(App::new(()).undone().telling().is_none());
}

/// An after that writes `after` into what the work left wrote.
struct Noted(Done);

impl crate::After for Noted {
    fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
        let done = Arc::clone(&self.0);
        Some(Box::pin(async move { done.lock().unwrap().push("after") }))
    }
}

#[test]
fn the_work_a_handler_left_is_done_beside_each_after_s() {
    let done = Done::default();
    let app = App::new(Arc::clone(&done))
        .later(places(1))
        .after(Noted(Arc::clone(&done)));
    let app = app.post("/deliveries", deliveries).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let request = Request::post("/deliveries")
        .header("host", "localhost")
        .body(Vec::new())
        .unwrap();
    assert_eq!(answered(host.answer(request)).unwrap().status(), 200);
    assert_eq!(*done.lock().unwrap(), ["done", "after"]);
}

#[test]
fn a_request_handed_over_without_a_timer_is_refused_as_unwired() {
    let app = App::new(()).later(places(1)).post("/", taken).unwrap();
    let app = answered(app.start(crate::Runs::everything()))
        .unwrap()
        .unwrap();
    let request = Request::post("/")
        .header("host", "localhost")
        .body(Vec::new())
        .unwrap();
    let answer = answered(app.answer(request)).unwrap();
    assert_eq!(answer.status(), 500);
}

#[test]
fn an_application_that_leaves_work_and_was_handed_no_later_does_not_start() {
    let app = App::new(()).post("/", taken).unwrap();
    let refused = answered(app.start(crate::Runs::everything()))
        .unwrap()
        .unwrap_err();
    assert!(matches!(refused, StartError::Unwired { .. }), "{refused}");
}
