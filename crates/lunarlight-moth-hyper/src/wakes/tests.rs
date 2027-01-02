use std::io;
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::task::{Context, Poll};
use std::time::Duration;

use http::Request;
use lunarlight_moth::handover::HostBody;
use lunarlight_moth::{App, BodySource, Fired, Later, Leave, Refusal, Response, Taken, Unread};
use lunarlight_testkit::schedule::utc;
use lunarlight_testkit::{StoppedClock, StoppedTimer};

use super::*;
use crate::jobs::{Job, Kept, Trigger, Turn, gathered, run};
use crate::task::stopped;
use crate::testing::{redacted, said};
use crate::timer::TokioTimer;

/// `seconds` into 2026.
fn at(seconds: i64) -> Timestamp {
    let midnight: Timestamp = "2026-01-01T00:00:00Z".parse().unwrap();
    Timestamp::from_second(midnight.as_second().checked_add(seconds).unwrap()).unwrap()
}

/// The same, as an application writes an instant.
fn instant_at(seconds: i64) -> SystemTime {
    SystemTime::try_from(at(seconds)).unwrap()
}

/// How many seconds into 2026 `at` is.
fn seconds(at: Timestamp) -> i64 {
    at.as_second().checked_sub(self::at(0).as_second()).unwrap()
}

/// What a run answers, given its number, counted from 1, and the clock.
type Each = fn(usize, &StoppedClock) -> Result<Option<Wake>, io::Error>;

/// Wakes nothing.
const DONE: Each = |_, _| Ok(None);

/// The one job `merge` of an application, which stops the host after its run
/// numbered `last`, and the seconds into 2026 each run was at and was due at.
struct Merging {
    app: Arc<App<()>>,
    trigger: Trigger,
    wakes: Wakes,
    clock: StoppedClock,
    timer: StoppedTimer,
    runs: Arc<Mutex<Vec<(i64, i64)>>>,
    told: watch::Receiver<bool>,
}

impl Merging {
    /// The job, fired by `cron` as well, each run answering what `each` says.
    fn of(cron: &str, last: usize, each: Each) -> Self {
        let clock = StoppedClock::at(at(0));
        let runs = Arc::new(Mutex::new(Vec::new()));
        let (noted, seen) = (Arc::clone(&runs), clock.clone());
        let (stop, told) = watch::channel(false);
        let app = App::new(()).schedule("merge", utc(cron).unwrap(), move |_, fired: Fired| {
            // The list is let go of before the run, which may panic.
            let run = {
                let mut runs = noted.lock().unwrap();
                let due = Timestamp::try_from(fired.due()).unwrap();
                runs.push((seconds(seen.now()), seconds(due)));
                runs.len()
            };
            if run >= last {
                stop.send_replace(true);
            }
            let answered = each(run, &seen);
            async move { answered }
        });
        Self {
            app: Arc::new(app.unwrap()),
            trigger: Trigger::When(utc(cron).unwrap().into()),
            wakes: Wakes::of(std::iter::once("merge".to_owned()), &Arc::new(Alone)),
            timer: StoppedTimer::new(&clock),
            clock,
            runs,
            told,
        }
    }

    /// Wakes the job at each of `woken`, left now.
    async fn woken(&self, woken: &[i64]) {
        let (notes, kept) = redacted();
        for at in woken {
            let wake = Wake::at("merge", instant_at(*at));
            let now = crate::jobs::read(&self.clock);
            self.wakes.leave(&wake, now, &notes).await;
        }
        assert_eq!(said(&kept), Vec::<String>::new());
    }

    /// Runs the job until its last run, beside `meanwhile`, and answers what
    /// the host said.
    async fn run_beside(&self, meanwhile: impl Future<Output = ()>) -> Vec<String> {
        let job = Job {
            name: "merge",
            trigger: &self.trigger,
            turns: &Alone,
            wakes: &self.wakes,
        };
        let (notes, kept) = redacted();
        let stop = stopped(self.told.clone());
        let running = run(&self.app, job, &self.clock, &self.timer, stop, &notes);
        self.timer
            .run(async { tokio::join!(running, meanwhile) })
            .await;
        said(&kept)
    }

    /// The same, with nothing beside it.
    async fn run(&self) -> Vec<String> {
        self.run_beside(async {}).await
    }

    fn runs(&self) -> Vec<(i64, i64)> {
        self.runs.lock().unwrap().clone()
    }
}

/// An instant no test of these reaches.
const NEVER: &str = "@yearly";

#[tokio::test]
async fn a_job_is_run_at_each_instant_it_is_woken_for_the_soonest_first() {
    let merging = Merging::of(NEVER, 2, DONE);
    merging.woken(&[40, 20, 40]).await;
    assert_eq!(merging.run().await, Vec::<String>::new());
    assert_eq!(merging.runs(), [(20, 20), (40, 40)]);
}

#[tokio::test]
async fn wakes_that_came_while_a_run_lasted_are_one_run_for_the_last() {
    // The first run lasts a minute.
    let merging = Merging::of(NEVER, 3, |run, clock| {
        if run == 1 {
            clock.advance(Duration::from_secs(60));
        }
        Ok(None)
    });
    merging.woken(&[10, 20, 30, 90]).await;
    merging.run().await;
    assert_eq!(merging.runs(), [(10, 10), (70, 30), (90, 90)]);
}

#[tokio::test]
async fn a_wake_whose_instant_has_passed_runs_its_job_at_once() {
    let merging = Merging::of(NEVER, 1, DONE);
    merging.woken(&[-3_600]).await;
    merging.run().await;
    assert_eq!(merging.runs(), [(0, 0)], "for the instant it is left at");
    assert_eq!(merging.timer.waits(), Vec::<Duration>::new());
}

#[tokio::test]
async fn a_wake_far_ahead_is_waited_for_a_minute_at_a_time() {
    let merging = Merging::of(NEVER, 1, DONE);
    let days = 3 * 24 * 3_600;
    merging.woken(&[days]).await;
    merging.run().await;
    assert_eq!(merging.runs(), [(days, days)]);
    let waits = merging.timer.waits();
    assert!(waits.iter().all(|wait| *wait <= Duration::from_secs(60)));
}

#[tokio::test]
async fn a_wake_left_while_the_job_waits_is_run_before_what_it_waited_for() {
    let merging = Merging::of(NEVER, 2, DONE);
    merging.woken(&[50]).await;
    let meanwhile = async {
        merging.timer.sleep(Duration::from_secs(10)).await;
        merging.woken(&[15, 70]).await;
    };
    merging.run_beside(meanwhile).await;
    assert_eq!(merging.runs(), [(15, 15), (50, 50)]);
}

#[tokio::test]
async fn a_job_with_no_instant_of_its_own_waits_for_a_wake() {
    let mut merging = Merging::of(NEVER, 1, DONE);
    merging.trigger = Trigger::Platform;
    let meanwhile = async {
        merging.timer.sleep(Duration::from_secs(10)).await;
        merging.woken(&[15]).await;
    };
    merging.run_beside(meanwhile).await;
    assert_eq!(merging.runs(), [(15, 15)]);
}

#[tokio::test]
async fn a_job_woken_as_its_schedule_is_due_runs_once_for_its_schedule() {
    let merging = Merging::of("* * * * *", 2, |run, clock| {
        // The clock passes a wake, and then the schedule's next instant.
        if run == 1 {
            clock.advance(Duration::from_secs(70));
        }
        Ok(None)
    });
    merging.woken(&[30, 60, 65]).await;
    merging.run().await;
    // The run of the first wake lasted past the minute, which runs then, and
    // does what the two wakes that came ask for.
    assert_eq!(merging.runs(), [(30, 30), (100, 60)]);
    assert_eq!(merging.wakes.taken("merge", at(3_600)), None);
}

#[tokio::test]
async fn a_job_woken_as_its_moment_comes_runs_once_for_its_moment() {
    let runs = Arc::new(Mutex::new(Vec::new()));
    let clock = StoppedClock::at(at(0));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let (noted, seen) = (Arc::clone(&runs), clock.clone());
    // The earliest post held back: one at 20, and the next at 50.
    let held = Arc::new(Mutex::new(vec![instant_at(50), instant_at(20)]));
    let posts = Arc::clone(&held);
    let app = App::new(()).schedule_at(
        "post",
        move |_| {
            let earliest = held.lock().unwrap().last().copied();
            async move { Ok::<_, io::Error>(earliest) }
        },
        move |_, fired: Fired| {
            let due = Timestamp::try_from(fired.due()).unwrap();
            noted
                .lock()
                .unwrap()
                .push((seconds(seen.now()), seconds(due)));
            let mut posts = posts.lock().unwrap();
            posts.pop();
            if posts.is_empty() {
                stop.send_replace(true);
            }
            // Woken for the next, as the moment it names is as well.
            let next = posts.last().map(|at| Wake::at("post", *at));
            async move { Ok::<_, io::Error>(next) }
        },
    );
    let wakes = Wakes::of(std::iter::once("post".to_owned()), &Arc::new(Alone));
    wakes.add([("post".to_owned(), at(20))]);
    let job = Job {
        name: "post",
        trigger: &Trigger::Moment,
        turns: &Alone,
        wakes: &wakes,
    };
    let (lines, _) = redacted();
    let app = Arc::new(app.unwrap());
    timer
        .run(run(&app, job, &clock, &timer, stopped(told), &lines))
        .await;
    assert_eq!(*runs.lock().unwrap(), [(20, 20), (50, 50)]);
}

/// The body of a request, there whole.
struct Sent(Vec<u8>);

impl HostBody for Sent {
    type Pieces = Nothing;

    fn whole(self, taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        taken.of_whole(&self.0)
    }

    fn pieces(self) -> Nothing {
        Nothing
    }
}

/// A body read piece by piece, which no route of these tests does.
struct Nothing;

impl BodySource for Nothing {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        Poll::Ready(None)
    }
}

/// The clock of a test whose runtime lets time pass only where every task of it
/// waits, those a run is made in among them.
#[derive(Clone, Copy)]
struct Paused(tokio::time::Instant);

impl Clock for Paused {
    fn now(&self) -> Timestamp {
        at(0).checked_add(self.0.elapsed()).unwrap()
    }
}

/// An application whose job `post` runs at the earliest post it holds, a part of
/// a millisecond past a second. A request of `/hold` and a run of `import` each
/// hold one back at 25, and wake `post` for it. What each run of `post` was at
/// and due at is written down, and the post it was due for let go of.
struct Posting {
    app: Arc<App<()>>,
    wakes: Wakes,
    clock: Paused,
    runs: Arc<Mutex<Vec<(SystemTime, SystemTime)>>>,
}

/// An application whose handler leaves work that holds the post back, and
/// wakes `post` for it.
fn later(leave: &Leave, holds: Arc<Mutex<Option<SystemTime>>>) -> Result<&'static str, Refusal> {
    let work = async move {
        *holds.lock().unwrap() = Some(held_back());
        Wake::at("post", held_back())
    };
    leave.place()?.leave("hold", work, |_| async {});
    Ok("taken")
}

/// The post the tests hold back.
fn held_back() -> SystemTime {
    instant_at(25)
        .checked_add(Duration::from_micros(300))
        .unwrap()
}

impl Posting {
    fn new() -> Self {
        let clock = Paused(tokio::time::Instant::now());
        let runs = Arc::new(Mutex::new(Vec::new()));
        let held = Arc::new(Mutex::new(None));
        let (asked, posted) = (Arc::clone(&held), Arc::clone(&held));
        let (holds, leaves, imports) = (Arc::clone(&held), Arc::clone(&held), held);
        let (noted, seen) = (Arc::clone(&runs), clock);
        let app = App::new(())
            .post("/hold", move || {
                *holds.lock().unwrap() = Some(held_back());
                async {
                    let mut answer = Response::new(b"held".to_vec());
                    Wake::at("post", held_back()).on(&mut answer);
                    answer
                }
            })
            .unwrap()
            .later(Later::new(NonZeroUsize::MIN))
            .post("/later", move |leave: Leave| {
                std::future::ready(later(&leave, Arc::clone(&leaves)))
            })
            .unwrap()
            .schedule("import", utc(NEVER).unwrap(), move |_, _| {
                *imports.lock().unwrap() = Some(held_back());
                async { Ok::<_, io::Error>(Wake::at("post", held_back())) }
            })
            .unwrap()
            .schedule_at(
                "post",
                move |_| {
                    let earliest = *asked.lock().unwrap();
                    async move { Ok::<_, io::Error>(earliest) }
                },
                move |_, fired: Fired| {
                    let now = crate::jobs::read(&seen);
                    noted.lock().unwrap().push((now, fired.due()));
                    *posted.lock().unwrap() = None;
                    async { Ok::<(), io::Error>(()) }
                },
            )
            .unwrap();
        let names = ["import", "post"].map(str::to_owned).into_iter();
        Self {
            app: Arc::new(app),
            wakes: Wakes::of(names, &Arc::new(Alone)),
            clock,
            runs,
        }
    }

    /// Runs both jobs for five minutes beside `meanwhile`, and answers each run
    /// of `post`.
    async fn run_beside(
        &self,
        meanwhile: impl Future<Output = ()>,
    ) -> Vec<(SystemTime, SystemTime)> {
        let (notes, kept) = redacted();
        let (moment, platform) = (Trigger::Moment, Trigger::Platform);
        let running = |name, trigger| {
            let job = Job {
                name,
                trigger,
                turns: &Alone,
                wakes: &self.wakes,
            };
            let stop = tokio::time::sleep(Duration::from_secs(300));
            run(&self.app, job, &self.clock, &TokioTimer, stop, &notes)
        };
        let (post, import) = (running("post", &moment), running("import", &platform));
        tokio::join!(post, import, meanwhile);
        assert_eq!(said(&kept), Vec::<String>::new());
        self.runs.lock().unwrap().clone()
    }
}

/// That `runs` is the one run of the post held back, in the millisecond it is due
/// in, though the host looked at no moment and was to look again at a minute.
fn is_once_and_in_time(runs: &[(SystemTime, SystemTime)]) {
    let [(now, due)] = runs else {
        panic!("it runs once: {runs:?}");
    };
    assert_eq!(*due, held_back());
    let late = now.duration_since(held_back()).unwrap();
    assert!(late < Duration::from_millis(10), "{late:?}");
}

#[tokio::test(start_paused = true)]
async fn a_moment_named_sooner_runs_at_it_and_once_where_an_answer_wakes_its_job() {
    let posting = Posting::new();
    let holding = async {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let request = Request::post("/hold").header("host", "notes.example");
        let request = request.body(Vec::new()).unwrap();
        let mut answer = posting.app.answer(request).await;
        let wake = Wake::taken(&mut answer).unwrap();
        let (notes, _) = redacted();
        let now = crate::jobs::read(&posting.clock);
        posting.wakes.leave(&wake, now, &notes).await;
    };
    is_once_and_in_time(&Box::pin(posting.run_beside(holding)).await);
}

#[tokio::test(start_paused = true)]
async fn a_moment_named_sooner_runs_at_it_and_once_where_left_work_wakes_its_job() {
    let posting = Posting::new();
    let (notes, _) = redacted();
    posting
        .wakes
        .of_left_work(&posting.app, posting.clock, &notes);
    let holding = async {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let request = Request::post("/later").header("host", "notes.example");
        let (head, body) = request.body(Vec::new()).unwrap().into_parts();
        let answered = posting.app.answer_from(head, Sent(body), TokioTimer, None);
        assert_eq!(answered.await.response.status(), 200);
        posting.app.leftover().unwrap().await;
    };
    is_once_and_in_time(&Box::pin(posting.run_beside(holding)).await);
}

#[tokio::test(start_paused = true)]
async fn a_moment_named_sooner_runs_at_it_and_once_where_another_job_wakes_its_job() {
    let posting = Posting::new();
    posting.wakes.add([("import".to_owned(), at(10))]);
    is_once_and_in_time(&posting.run_beside(async {}).await);
}

#[tokio::test]
async fn a_job_that_leaves_a_wake_runs_again_then_and_one_that_fails_leaves_none() {
    let merging = Merging::of(NEVER, 4, |run, _| match run {
        1 => Ok(Some(Wake::at("merge", instant_at(25)))),
        // Its instant has passed, so the next run is at once.
        2 => Ok(Some(Wake::at("merge", instant_at(0)))),
        3 => Err(io::Error::other("the merge was refused")),
        _ => Ok(None),
    });
    merging.woken(&[10, 40]).await;
    assert_eq!(merging.run().await, Vec::<String>::new());
    // The failed run is not run again, and the next wake is.
    assert_eq!(merging.runs(), [(10, 10), (25, 25), (25, 25), (40, 40)]);
}

#[tokio::test]
async fn a_woken_run_that_panics_is_said_and_the_next_wake_runs() {
    let merging = Merging::of(NEVER, 2, |run, _| {
        assert!(run > 1, "the merge panicked");
        Ok(None)
    });
    merging.woken(&[10, 20]).await;
    assert_eq!(
        merging.run().await,
        ["error the job `merge` stopped with a panic"]
    );
    assert_eq!(merging.runs(), [(10, 10), (20, 20)]);
}

#[tokio::test]
async fn a_wake_left_as_the_process_stops_is_not_run_and_is_named() {
    // The one run there is stops the host, and wakes the job again.
    let merging = Merging::of(NEVER, 1, |_, _| Ok(Some(Wake::at("merge", instant_at(0)))));
    merging.woken(&[10, 90]).await;
    merging.run().await;
    assert_eq!(merging.runs(), [(10, 10)]);
    let (notes, kept) = redacted();
    merging.wakes.lost(&notes);
    assert_eq!(
        said(&kept),
        [
            "warning the job `merge` was to be woken at 2026-01-01T00:00:10Z, and is not: the process ends, and its wakes with it"
        ]
    );
}

#[tokio::test]
async fn a_wake_of_no_job_or_of_no_instant_is_said_and_not_kept() {
    let merging = Merging::of(NEVER, 1, DONE);
    let (notes, kept) = redacted();
    // Past the last instant there is, and a part of its last millisecond.
    let ends = [
        SystemTime::UNIX_EPOCH + Duration::from_secs(400_000_000_000),
        SystemTime::try_from(Timestamp::MAX).unwrap(),
    ];
    let wakes = ends.map(|end| Wake::at("merge", end));
    for wake in [Wake::at("tidy", instant_at(10))].iter().chain(&wakes) {
        merging.wakes.leave(wake, instant_at(0), &notes).await;
    }
    let past = "warning the job `merge` was to be woken at an instant past the last there is";
    assert_eq!(
        said(&kept),
        [
            "warning the job `tidy` was to be woken, and the application has none",
            past,
            past
        ]
    );
    assert_eq!(merging.wakes.taken("merge", Timestamp::MAX), None);
    assert_eq!(merging.wakes.taken("tidy", Timestamp::MAX), None);
}

#[test]
fn an_instant_is_a_whole_millisecond_rounded_up_and_none_before_the_epoch() {
    let part = instant_at(10) + Duration::from_nanos(1);
    let next = at(10).checked_add(Duration::from_millis(1)).unwrap();
    assert_eq!(instant(part), Some(next));
    assert_eq!(instant(instant_at(10)), Some(at(10)));
    let before = UNIX_EPOCH - Duration::from_secs(1);
    assert_eq!(instant(before), Some(Timestamp::UNIX_EPOCH));
}

/// Wakes kept where other processes find them: what each keep is refused with,
/// and each reading there is, in turn.
#[derive(Default)]
struct Shared {
    refuses: bool,
    readings: Mutex<Vec<Result<Kept, String>>>,
    asked: Mutex<Vec<Timestamp>>,
    /// What each letting go comes to, the last first, and then none.
    gone: Mutex<Vec<Result<u64, String>>>,
}

impl Turns for Shared {
    fn turn(
        &self,
        _: &str,
        _: &lunarlight_schedule::When,
        _: Timestamp,
        _: Timestamp,
    ) -> impl Future<Output = Turn> + Send {
        std::future::ready(Turn::Pass)
    }

    fn moment(&self, _: &str, _: Timestamp, _: Timestamp) -> impl Future<Output = Turn> + Send {
        std::future::ready(Turn::Pass)
    }

    fn woken(&self, _: &str, _: Timestamp, _: Timestamp) -> impl Future<Output = Turn> + Send {
        std::future::ready(Turn::Pass)
    }

    fn keep(&self, _: &str, _: Timestamp) -> impl Future<Output = Result<(), String>> + Send {
        let refused = Err("the disk is full".to_owned());
        std::future::ready(if self.refuses { refused } else { Ok(()) })
    }

    fn kept(&self, by: Timestamp) -> impl Future<Output = Result<Kept, String>> + Send {
        self.asked.lock().unwrap().push(by);
        std::future::ready(self.readings.lock().unwrap().remove(0))
    }

    fn forget(
        &self,
        jobs: &[String],
        _: Timestamp,
    ) -> impl Future<Output = Result<u64, String>> + Send {
        assert_eq!(jobs, ["merge"]);
        let mut gone = self.gone.lock().unwrap();
        std::future::ready(gone.pop().unwrap_or(Ok(0)))
    }

    fn lasts(&self) -> bool {
        true
    }
}

/// Where the wakes of the job `merge` are left, as `shared` keeps them.
fn merges(shared: &Arc<Shared>) -> Wakes {
    Wakes::of(std::iter::once("merge".to_owned()), shared)
}

#[tokio::test]
async fn a_wake_that_cannot_be_kept_is_said_and_not_run() {
    let refusing = Shared {
        refuses: true,
        ..Shared::default()
    };
    let wake = Wake::at("merge", instant_at(10));
    let (notes, kept) = redacted();
    let wakes = merges(&Arc::new(refusing));
    wakes.leave(&wake, instant_at(0), &notes).await;
    assert_eq!(said(&kept), ["error the disk is full"]);
    assert_eq!(wakes.taken("merge", at(10)), None);
}

#[tokio::test]
async fn a_process_keeps_so_many_wakes_of_a_job_and_says_what_it_does_not() {
    let wakes = Wakes::of(
        ["merge", "tidy"].map(str::to_owned).into_iter(),
        &Arc::new(Alone),
    );
    let (notes, kept) = redacted();
    let last = i64::try_from(MOST_WAKES).unwrap();
    for seconds in 1..=last {
        let wake = Wake::at("merge", instant_at(seconds));
        wakes.leave(&wake, instant_at(0), &notes).await;
    }
    // One it has is kept, and so is one of another job.
    for (job, seconds) in [("merge", 1), ("tidy", 5_000), ("merge", 5_000)] {
        let wake = Wake::at(job, instant_at(seconds));
        wakes.leave(&wake, instant_at(0), &notes).await;
    }
    let full =
        "error the job `merge` is not woken at 2026-01-01T01:23:20Z: it has 1024 wakes already";
    assert_eq!(said(&kept), [full]);
    assert_eq!(wakes.taken("merge", at(9_000)), Some(at(last)));
    assert_eq!(wakes.taken("tidy", at(9_000)), Some(at(5_000)));
}

#[tokio::test]
async fn the_wakes_of_no_job_of_the_application_are_let_go_of_and_counted() {
    let shared = Arc::new(Shared {
        readings: Mutex::new((0..3).map(|_| Ok(Kept::default())).collect()),
        gone: Mutex::new(vec![Err("the disk is full".to_owned()), Ok(2)]),
        ..Shared::default()
    });
    let clock = StoppedClock::at(at(0));
    let timer = StoppedTimer::new(&clock);
    let (notes, kept) = redacted();
    let stop = timer.sleep(Duration::from_secs(130));
    let wakes = merges(&shared);
    let gathering = gathered(&*shared, &wakes, &clock, &timer, stop, &notes);
    timer.run(gathering).await;
    assert_eq!(
        said(&kept),
        [
            "warning wakes let go of, as the application has no such job: 2",
            "error the disk is full"
        ]
    );
}

#[tokio::test]
async fn wakes_that_outlast_the_process_are_not_lost_with_it() {
    let (notes, kept) = redacted();
    let wakes = merges(&Arc::default());
    let wake = Wake::at("merge", instant_at(10));
    wakes.leave(&wake, instant_at(0), &notes).await;
    wakes.lost(&notes);
    assert_eq!(said(&kept), Vec::<String>::new());
    assert_eq!(wakes.taken("merge", at(10)), Some(at(10)));
    assert_eq!(format!("{wakes:?}"), "Wakes { jobs: 1, lasts: true, .. }");
    let none = Wakes::none();
    assert_eq!(format!("{none:?}"), "Wakes { jobs: 0, lasts: false, .. }");
}

#[tokio::test]
async fn the_wakes_another_process_left_are_found_within_a_minute() {
    let found = |at_, unreadable| {
        let wakes = vec![("merge".to_owned(), at(at_)), ("tidy".to_owned(), at(at_))];
        Ok(Kept { wakes, unreadable })
    };
    let shared = Arc::new(Shared {
        readings: Mutex::new(vec![
            found(10, 2),
            Err("the disk is full".to_owned()),
            found(130, 2),
            found(190, 0),
            found(190, 1),
        ]),
        ..Shared::default()
    });
    let clock = StoppedClock::at(at(0));
    let timer = StoppedTimer::new(&clock);
    let wakes = merges(&shared);
    let (notes, kept) = redacted();
    // Stopped within the fifth minute.
    let stop = timer.sleep(Duration::from_secs(250));
    timer
        .run(gathered(&*shared, &wakes, &clock, &timer, stop, &notes))
        .await;
    let asked: Vec<i64> = shared
        .asked
        .lock()
        .unwrap()
        .iter()
        .map(|by| seconds(*by))
        .collect();
    assert_eq!(
        asked,
        [60, 120, 180, 240, 300],
        "those of the minute to come"
    );
    assert_eq!(wakes.taken("merge", at(10)), Some(at(10)));
    assert_eq!(wakes.taken("merge", at(600)), Some(at(190)));
    assert_eq!(
        said(&kept),
        [
            "warning wakes passed over, as they could not be read: 2",
            "error the disk is full",
            "warning wakes passed over, as they could not be read: 1"
        ]
    );
}
