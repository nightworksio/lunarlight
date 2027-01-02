use std::future::{pending, poll_fn};
use std::sync::Mutex;
use std::task::Poll;

use http::Request;
use lunarlight_clock::Timer;
use lunarlight_log::Line;
use lunarlight_port::poll_once;
use lunarlight_testkit::{Counted, answered, poll_with};

use super::*;
use crate::log::{self, Logs};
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
    (Arc::clone(&left), Leave::within(left, Arc::new(timer)))
}

/// A logger of lines written nowhere.
fn silent() -> Logger {
    Logger::new(Arc::new(Logs::new()), None, None)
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
    work: impl Future<Output = impl Done> + Send + 'static,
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
    answered(store.started(&silent()).unwrap()).unwrap();
    assert!(
        store.started(&silent()).is_none(),
        "nothing is started twice"
    );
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
    left(&leave, "announce", pending::<()>(), &told);
    answered(store.started(&silent()).unwrap()).unwrap();
    assert_eq!(*told.lock().unwrap(), [("announce", Undone::Late)]);
    drop(leave.place().expect("its place is let go of"));
}

#[test]
fn a_stop_names_the_work_that_waited_and_that_ran_and_tells_each() {
    let (store, leave) = leave(places(3), Never);
    let told = Told::default();
    left(&leave, "running", pending::<()>(), &told);
    let mut running = store.started(&silent()).unwrap();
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
    assert!(
        store.started(&silent()).is_none(),
        "what waited is not started"
    );
    let again = store.undone();
    assert!(again.names().is_empty(), "each is named once");
    assert!(again.telling().is_none(), "and told once");
    drop(running);
    // Its host stopped, so no more work is taken, though no place is held.
    assert_eq!(leave.place().unwrap_err().kind(), "busy");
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
    assert_eq!(Undone::Panicked.kind(), "panicked");
    assert_eq!(Undone::Panicked.to_string(), "it panicked");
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
    assert_eq!(later.most_running().get(), 4, "as many as there are places");
    assert_eq!(later.at_once(NonZeroUsize::MIN).most_running().get(), 1);
    assert_eq!(later.within(), Duration::from_secs(3));
    assert_eq!(later.wait(), Duration::from_secs(9));
    assert_eq!(Later::new(NonZeroUsize::MIN).within(), Later::DEADLINE);
}

/// What the work the application's handler left wrote as it was done.
type Wrote = Arc<Mutex<Vec<&'static str>>>;

/// Leaves one piece of work, which writes `done`, or is refused for want of
/// a place.
async fn deliveries(leave: Leave, done: Arc<Wrote>) -> Result<&'static str, Refusal> {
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
    let done = Wrote::default();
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
struct Noted(Wrote);

impl crate::After for Noted {
    fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
        let done = Arc::clone(&self.0);
        Some(Box::pin(async move { done.lock().unwrap().push("after") }))
    }
}

#[test]
fn the_work_a_handler_left_is_done_beside_each_after_s() {
    let done = Wrote::default();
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

/// Work that panics, saying a password.
fn broken(fails: bool) -> impl Future<Output = ()> + Send {
    poll_fn(move |_| {
        assert!(!fails, "the mail broke, password=hunter2");
        Poll::Ready(())
    })
}

#[test]
fn work_that_panics_ends_alone_lets_go_of_its_place_and_is_told_so() {
    let (store, leave) = leave(places(3), Never);
    let told = Told::default();
    let done = Wrote::default();
    left(&leave, "mail", broken(true), &told);
    let after = Arc::clone(&done);
    left(
        &leave,
        "announce",
        async move { after.lock().unwrap().push("announced") },
        &told,
    );
    let (lines, sink) = log::kept();
    let logger = Logger::new(Arc::new(Logs::new().to(sink)), None, None);
    answered(store.started(&logger).unwrap()).unwrap();
    assert_eq!(*told.lock().unwrap(), [("mail", Undone::Panicked)]);
    assert_eq!(*done.lock().unwrap(), ["announced"], "the next one runs");
    let free = [(); 3].map(|()| leave.place().unwrap());
    drop(free);
    assert!(store.undone().names().is_empty(), "it is not named again");
    let lines = lines.lock().unwrap();
    let said: Vec<&str> = lines.iter().map(Line::text).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    let begins = "the work `mail` a handler left: the application panicked: the mail broke";
    assert!(said[0].starts_with(begins), "{said:?}");
    assert!(!said[0].contains("hunter2"), "{said:?}");
}

#[test]
fn what_work_is_told_that_panics_ends_alone_and_is_logged() {
    let (store, leave) = leave(places(1), Over);
    let place = leave.place().unwrap();
    place.leave("mail", pending::<()>(), |_| broken(true));
    let (lines, sink) = log::kept();
    let logger = Logger::new(Arc::new(Logs::new().to(sink)), None, None);
    answered(store.started(&logger).unwrap()).unwrap();
    drop(leave.place().expect("its place is let go of"));
    let lines = lines.lock().unwrap();
    let begins = "what the work `mail` a handler left does where it is not done: ";
    assert!(lines[0].text().starts_with(begins), "{lines:?}");
}

/// Panics as it is dropped, unless it is dropped by a panic.
struct Brittle;

impl Drop for Brittle {
    fn drop(&mut self) {
        assert!(std::thread::panicking(), "it broke as it was let go of");
    }
}

#[test]
fn work_cut_that_panics_as_it_is_dropped_ends_alone() {
    let (store, leave) = leave(places(1), Over);
    let told = Told::default();
    let held = Brittle;
    let work = async move {
        let _held = held;
        pending::<()>().await;
    };
    left(&leave, "mail", work, &told);
    answered(store.started(&silent()).unwrap()).unwrap();
    assert_eq!(*told.lock().unwrap(), [("mail", Undone::Panicked)]);
    drop(leave.place().expect("its place is let go of"));
}

#[test]
fn work_dropped_as_it_runs_lets_go_of_its_place_and_is_named_by_the_stop() {
    let (store, leave) = leave(places(1), Never);
    let told = Told::default();
    left(&leave, "mail", pending::<()>(), &told);
    let mut running = store.started(&silent()).unwrap();
    assert!(poll_once(running.as_mut()).is_pending());
    drop(running);
    drop(leave.place().expect("its place is let go of"));
    let unfinished = store.undone();
    assert_eq!(unfinished.names(), ["mail"]);
    answered(unfinished.telling().unwrap()).unwrap();
    assert_eq!(*told.lock().unwrap(), [("mail", Undone::Stopped)]);
}

/// What ends a piece of work once the test lets it.
#[derive(Clone, Default)]
struct Gate(Arc<Mutex<bool>>);

impl Gate {
    /// Done once it is open. It is polled by hand, so it wakes nothing.
    async fn passed(self) {
        poll_fn(|_| {
            if *self.0.lock().unwrap() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }

    fn open(&self) {
        *self.0.lock().unwrap() = true;
    }
}

/// A timer that counts the waits asked of it, none of which ends.
#[derive(Clone, Default)]
struct Asked(Arc<Mutex<u32>>);

impl Timer for Asked {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        let mut waits = self.0.lock().unwrap();
        *waits = waits.saturating_add(1);
        pending()
    }
}

#[test]
fn as_many_pieces_run_at_once_as_later_says_and_a_deadline_is_counted_from_a_turn() {
    let timer = Asked::default();
    let later = places(3).at_once(NonZeroUsize::MIN);
    let (store, leave) = leave(later, timer.clone());
    let (told, done) = (Told::default(), Wrote::default());
    let gates = [Gate::default(), Gate::default()];
    // The second goes on waiting once it has its turn, as its deadline is
    // asked of the timer only where the work does not end at once.
    let ends = [Gate::default(), Gate::default()];
    ends[0].open();
    for ((gate, end), name) in gates.iter().zip(&ends).zip(["first", "second"]) {
        let (gate, end, done) = (gate.clone(), end.clone(), Arc::clone(&done));
        let work = async move {
            gate.passed().await;
            end.passed().await;
            done.lock().unwrap().push(name);
        };
        left(&leave, name, work, &told);
    }
    let mut running = store.started(&silent()).unwrap();
    assert!(poll_once(running.as_mut()).is_pending());
    assert_eq!(
        *timer.0.lock().unwrap(),
        1,
        "the one that waits has no deadline"
    );
    gates[1].open();
    assert!(poll_once(running.as_mut()).is_pending());
    assert!(done.lock().unwrap().is_empty(), "it waits for its turn");
    let third = leave.place().unwrap();
    assert!(leave.place().is_err(), "one that waits holds its place");
    drop(third);
    gates[0].open();
    assert!(poll_once(running.as_mut()).is_pending());
    assert_eq!(*done.lock().unwrap(), ["first"]);
    assert_eq!(*timer.0.lock().unwrap(), 2);
    ends[1].open();
    assert!(poll_once(running.as_mut()).is_ready());
    assert_eq!(*done.lock().unwrap(), ["first", "second"]);
    assert_eq!(*timer.0.lock().unwrap(), 2);
    assert!(told.lock().unwrap().is_empty());
}

#[test]
fn a_piece_that_waits_for_its_turn_at_the_stop_is_told_and_never_runs() {
    let (store, leave) = leave(places(2).at_once(NonZeroUsize::MIN), Never);
    let (told, done) = (Told::default(), Wrote::default());
    let gate = Gate::default();
    left(&leave, "first", gate.clone().passed(), &told);
    let ran = Arc::clone(&done);
    let work = async move { ran.lock().unwrap().push("second") };
    left(&leave, "second", work, &told);
    let mut running = store.started(&silent()).unwrap();
    assert!(poll_once(running.as_mut()).is_pending());
    let unfinished = store.undone();
    assert_eq!(unfinished.names(), ["first", "second"]);
    gate.open();
    assert!(poll_once(running.as_mut()).is_ready());
    assert!(done.lock().unwrap().is_empty());
    answered(unfinished.telling().unwrap()).unwrap();
    assert_eq!(
        *told.lock().unwrap(),
        [("first", Undone::Stopped), ("second", Undone::Stopped)]
    );
}

#[test]
fn work_left_outside_a_request_is_the_application_s_and_held_to_the_same_places() {
    let done = Wrote::default();
    let leave = Leave::new(places(1), Never);
    let app = App::new(Arc::clone(&done)).leaving(&leave);
    let app = app.post("/deliveries", deliveries).unwrap();
    let told = Told::default();
    let session = Arc::clone(&done);
    let work = async move { session.lock().unwrap().push("session") };
    left(&leave, "command", work, &told);
    assert!(leave.place().is_err());
    answered(app.leftover().unwrap()).unwrap();
    assert_eq!(*done.lock().unwrap(), ["session"]);
    // A handler leaves its work in the same places.
    let held = leave.place().unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let request = || {
        let request = Request::post("/deliveries").header("host", "localhost");
        request.body(Vec::new()).unwrap()
    };
    assert_eq!(answered(host.answer(request())).unwrap().status(), 503);
    drop(held);
    assert_eq!(answered(host.answer(request())).unwrap().status(), 200);
    assert_eq!(*done.lock().unwrap(), ["session", "done"]);
}

/// The instant the tests' work wakes its job for.
fn woken() -> Wake {
    Wake::at("post", std::time::SystemTime::UNIX_EPOCH)
}

/// A host that keeps each wake it is handed once `gate` is open, in `kept`.
fn keeping(store: &Leftovers, gate: &Gate) -> Arc<Mutex<Vec<Wake>>> {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let (keeps, gate) = (Arc::clone(&kept), gate.clone());
    store.waking(Arc::new(move |wake| {
        let (keeps, gate) = (Arc::clone(&keeps), gate.clone());
        Box::pin(async move {
            gate.passed().await;
            keeps.lock().unwrap().push(wake);
        })
    }));
    kept
}

#[test]
fn the_job_left_work_wakes_is_kept_before_the_piece_counts_as_done() {
    let (store, leave) = leave(places(1), Never);
    let gate = Gate::default();
    let kept = keeping(&store, &gate);
    let told = Told::default();
    left(&leave, "read", async { Some(woken()) }, &told);
    let mut running = store.started(&silent()).unwrap();
    assert!(poll_once(running.as_mut()).is_pending());
    assert!(leave.place().is_err(), "it holds its place until then");
    gate.open();
    assert!(poll_once(running.as_mut()).is_ready());
    assert_eq!(*kept.lock().unwrap(), [woken()]);
    left(&leave, "read", async { None::<Wake> }, &told);
    answered(store.started(&silent()).unwrap()).unwrap();
    assert_eq!(kept.lock().unwrap().len(), 1);
    assert!(told.lock().unwrap().is_empty());
}

#[test]
fn left_work_that_is_late_panics_or_is_stopped_wakes_nothing() {
    let open = Gate::default();
    open.open();
    let told = Told::default();
    let (late, leave_late) = leave(places(1), Over);
    let kept = keeping(&late, &open);
    let never = async {
        pending::<()>().await;
        woken()
    };
    left(&leave_late, "late", never, &told);
    answered(late.started(&silent()).unwrap()).unwrap();
    assert!(kept.lock().unwrap().is_empty());
    let (broke, leave_broke) = leave(places(1), Never);
    let kept = keeping(&broke, &open);
    let breaks = async {
        broken(true).await;
        woken()
    };
    left(&leave_broke, "broke", breaks, &told);
    answered(broke.started(&silent()).unwrap()).unwrap();
    assert!(kept.lock().unwrap().is_empty());
    // It is told that it is not done, and then ends after all.
    let (stopped, leave_stopped) = leave(places(1), Never);
    let kept = keeping(&stopped, &open);
    let gate = Gate::default();
    let passing = gate.clone();
    let work = async move {
        passing.passed().await;
        woken()
    };
    left(&leave_stopped, "stopped", work, &told);
    let mut running = stopped.started(&silent()).unwrap();
    assert!(poll_once(running.as_mut()).is_pending());
    answered(stopped.undone().telling().unwrap()).unwrap();
    gate.open();
    assert!(poll_once(running.as_mut()).is_ready());
    assert!(kept.lock().unwrap().is_empty());
    // So does one that breaks after it was told, which it is told once.
    let (breaking, leave_breaking) = leave(places(1), Never);
    let gate = Gate::default();
    let passing = gate.clone();
    let work = async move {
        passing.passed().await;
        broken(true).await;
    };
    left(&leave_breaking, "breaking", work, &told);
    let mut running = breaking.started(&silent()).unwrap();
    assert!(poll_once(running.as_mut()).is_pending());
    answered(breaking.undone().telling().unwrap()).unwrap();
    gate.open();
    assert!(poll_once(running.as_mut()).is_ready());
    let whys = [
        ("late", Undone::Late),
        ("broke", Undone::Panicked),
        ("stopped", Undone::Stopped),
        ("breaking", Undone::Stopped),
    ];
    assert_eq!(*told.lock().unwrap(), whys);
}

#[test]
fn a_host_that_runs_no_woken_job_has_the_application_say_so_of_left_work() {
    let leave = Leave::new(places(1), Never);
    let lines = Arc::new(Mutex::new(Vec::new()));
    let written = Arc::clone(&lines);
    let app = App::new(()).leaving(&leave).log(move |line: &Line| {
        written.lock().unwrap().push(line.text().to_owned());
    });
    left(&leave, "read", async { woken() }, &Told::default());
    answered(app.leftover().unwrap()).unwrap();
    let said = "the job `post` was to be woken, and is not: its host waits for no instant";
    assert_eq!(*lines.lock().unwrap(), [said]);
    // One with no work to leave has nothing to take.
    App::new(()).waking_left(|_| Box::pin(async {}));
}

#[test]
fn work_left_outside_a_request_is_told_by_a_stop_and_no_more_is_taken() {
    let leave = Leave::new(places(3), Never);
    let app = App::new(()).leaving(&leave);
    let told = Told::default();
    left(&leave, "command", async {}, &told);
    // A place taken before the stop, which a session fills as it is told.
    let taken = leave.place().unwrap();
    let unfinished = app.undone();
    assert_eq!(unfinished.names(), ["command"]);
    assert!(
        leave.place().is_err(),
        "no work is taken that will not be done"
    );
    let late = Arc::clone(&told);
    taken.leave("late", async {}, move |why| async move {
        late.lock().unwrap().push(("late", why));
    });
    answered(unfinished.telling().unwrap()).unwrap();
    let whys = [("command", Undone::Stopped), ("late", Undone::Stopped)];
    assert_eq!(*told.lock().unwrap(), whys);
    assert!(app.leftover().is_none());
}

#[test]
fn a_place_held_and_not_filled_as_the_host_stops_has_nothing_to_be_told() {
    let (store, leave) = leave(places(1), Never);
    let held = leave.place().unwrap();
    let unfinished = store.undone();
    assert_eq!(unfinished.names().len(), 0);
    answered(unfinished.telling().unwrap()).unwrap();
    drop(held);
    assert!(store.undone().telling().is_none());
}
