use std::io;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use jiff::Timestamp;
use lunarlight_moth::{Fired, Line};
use lunarlight_schedule::Interval;
use lunarlight_testkit::schedule::utc;
use lunarlight_testkit::{StoppedClock, StoppedTimer};
use tokio::sync::watch;

use super::*;
use crate::task::stopped;
use crate::testing::{redacted, said};

/// The schedule of `cron`, on the wall clock of UTC.
fn schedule(cron: &str) -> When {
    utc(cron).unwrap().into()
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// What each run of a job saw: the clock's instant as it ran, and the
/// instant it was due at.
type Runs = Arc<Mutex<Vec<(Timestamp, Timestamp)>>>;

/// The lines an application logged, each its level and its text.
type Lines = Arc<Mutex<Vec<String>>>;

/// An application with one job, `name` on `cron`.
struct Scheduled {
    app: Arc<App<()>>,
    when: When,
    runs: Runs,
    lines: Lines,
}

/// An application whose job `name` on `cron` notes each run on `clock`,
/// does what `each` says on its run of that number, counted from 1, and
/// asks the host to stop through `stop` after its run numbered `last`.
fn scheduled(
    name: &str,
    cron: &str,
    clock: &StoppedClock,
    stop: watch::Sender<bool>,
    last: usize,
    each: Each,
) -> Scheduled {
    fired_by(name, schedule(cron), clock, stop, last, each)
}

/// The same, whose job fires at each instant of `when`.
fn fired_by(
    name: &str,
    when: When,
    clock: &StoppedClock,
    stop: watch::Sender<bool>,
    last: usize,
    each: Each,
) -> Scheduled {
    let runs: Runs = Arc::new(Mutex::new(Vec::new()));
    let lines: Lines = Arc::new(Mutex::new(Vec::new()));
    let (noted, clock) = (Arc::clone(&runs), clock.clone());
    let logged = Arc::clone(&lines);
    let app = App::new(())
        .log(move |line: &Line| logged.lock().unwrap().push(line.to_string()))
        .schedule(name, when.clone(), move |_, fired: Fired| {
            // The list is let go of before the run, which may panic.
            let run = {
                let mut runs = noted.lock().unwrap();
                runs.push((clock.now(), Timestamp::try_from(fired.due()).unwrap()));
                runs.len()
            };
            if run >= last {
                stop.send_replace(true);
            }
            let answered = each(run, &clock);
            async move { answered }
        })
        .unwrap();
    Scheduled {
        app: Arc::new(app),
        when,
        runs,
        lines,
    }
}

impl Scheduled {
    /// Fires the job `name` on `clock` and `timer` until `stop`, in a
    /// process that runs each job itself.
    async fn run(
        &self,
        name: &str,
        clock: &StoppedClock,
        timer: &StoppedTimer,
        stop: impl Future<Output = ()>,
        notes: &Notes,
    ) {
        self.run_by(name, &Alone, clock, timer, stop, notes).await;
    }

    /// The same, where `turns` says whether this process runs it.
    async fn run_by(
        &self,
        name: &str,
        turns: &impl Turns,
        clock: &StoppedClock,
        timer: &StoppedTimer,
        stop: impl Future<Output = ()>,
        notes: &Notes,
    ) {
        let job = Job {
            name,
            when: &self.when,
            turns,
        };
        timer
            .run(run(&self.app, job, clock, timer, stop, notes))
            .await;
    }

    /// The instant each run was due at, which is the one it ran at.
    fn ran_at(&self) -> Vec<Timestamp> {
        let runs = self.runs.lock().unwrap();
        runs.iter()
            .map(|(now, due)| {
                assert_eq!(now, due, "a run is handed the instant it ran at");
                *due
            })
            .collect()
    }

    fn lines(&self) -> Vec<String> {
        self.lines.lock().unwrap().clone()
    }
}

/// What a run of a job does, given its number and the clock.
type Each = fn(usize, &StoppedClock) -> Result<(), io::Error>;

/// Does nothing on every run.
const DONE: Each = |_, _| Ok(());

#[tokio::test]
async fn a_job_runs_at_each_instant_its_schedule_fires_until_the_host_stops() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let job = scheduled("tick", "* * * * *", &clock, stop, 3, DONE);
    let (notes, kept) = redacted();
    job.run("tick", &clock, &timer, stopped(told), &notes).await;
    assert_eq!(
        job.ran_at(),
        [
            at("2026-01-01T00:01:00Z"),
            at("2026-01-01T00:02:00Z"),
            at("2026-01-01T00:03:00Z"),
        ]
    );
    let seconds = |s| Duration::from_secs(s);
    assert_eq!(timer.waits(), [seconds(30), seconds(60), seconds(60)]);
    // The application logs each run; the host has nothing to add.
    assert_eq!(job.lines(), ["info the job `tick` ran"; 3]);
    assert_eq!(said(&kept), Vec::<String>::new());
}

#[tokio::test]
async fn a_wait_is_cut_into_minutes_and_the_clock_read_after_each() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let job = scheduled("daily", "@daily", &clock, stop, 1, DONE);
    let (notes, _) = redacted();
    job.run("daily", &clock, &timer, stopped(told), &notes)
        .await;
    assert_eq!(job.ran_at(), [at("2026-01-02T00:00:00Z")]);
    let waits = timer.waits();
    assert_eq!(waits.len(), 1440);
    assert!(waits.iter().all(|wait| *wait <= LONGEST_WAIT));
    assert_eq!(waits.last(), Some(&Duration::from_secs(30)));
    assert_eq!(waits.iter().sum::<Duration>(), Duration::from_secs(86_370));
}

#[tokio::test]
async fn an_instant_the_clock_has_passed_is_waited_for_no_more() {
    // A clock that leaps, as one does where the machine slept, can pass an
    // instant between two readings.
    let clock = StoppedClock::at(at("2026-01-01T00:01:00Z"));
    let timer = StoppedTimer::new(&clock);
    let due = at("2026-01-01T00:00:59Z").as_millisecond();
    until(due, &clock, &timer).await;
    assert_eq!(timer.waits(), Vec::<Duration>::new());
}

/// Sets the clock back ten seconds on the first run.
const SET_BACK: Each = |run, clock| {
    if run == 1 {
        clock.set(at("2026-01-01T00:00:50Z"));
    }
    Ok(())
};

#[tokio::test]
async fn a_clock_set_back_while_a_job_ran_does_not_run_it_twice_for_one_instant() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let job = scheduled("tick", "* * * * *", &clock, stop, 2, SET_BACK);
    let (notes, _) = redacted();
    job.run("tick", &clock, &timer, stopped(told), &notes).await;
    assert_eq!(
        job.ran_at(),
        [at("2026-01-01T00:01:00Z"), at("2026-01-01T00:02:00Z")]
    );
    let seconds = |s| Duration::from_secs(s);
    assert_eq!(timer.waits(), [seconds(30), seconds(60), seconds(10)]);
}

/// Every seven minutes.
fn seven() -> When {
    Interval::minutes(7).unwrap().into()
}

/// Lasts eight minutes on the first run.
const LONG: Each = |run, clock| {
    if run == 1 {
        clock.advance(Duration::from_secs(480));
    }
    Ok(())
};

#[tokio::test]
async fn a_run_longer_than_its_interval_passes_over_what_it_missed() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:00Z"));
    let first = seven().next_after(clock.now()).unwrap();
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let job = fired_by("sweep", seven(), &clock, stop, 2, LONG);
    let (notes, _) = redacted();
    job.run("sweep", &clock, &timer, stopped(told), &notes)
        .await;
    let twice = first.checked_add(Duration::from_mins(14)).unwrap();
    assert_eq!(job.ran_at(), [first, twice]);
}

#[tokio::test]
async fn a_machine_that_slept_runs_once_for_the_instant_it_waited_for() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:00Z"));
    let first = seven().next_after(clock.now()).unwrap();
    let (stop, told) = watch::channel(false);
    let job = fired_by("sweep", seven(), &clock, stop, 2, DONE);
    let (notes, _) = redacted();
    // The first wait ends an hour late, as one does that the machine slept
    // through.
    let timer = Slept::new(&clock);
    let sweep = Job {
        name: "sweep",
        when: &job.when,
        turns: &Alone,
    };
    run(&job.app, sweep, &clock, &timer, stopped(told), &notes).await;
    let runs = job.runs.lock().unwrap().clone();
    let [(woke, due), (now, next)] = runs.as_slice() else {
        panic!("it ran twice: {runs:?}");
    };
    assert!(*woke > first && *due == first, "{woke} {due}");
    // The next is the first after it woke, and none of those between.
    assert_eq!((Some(*next), now), (seven().next_after(*woke), next));
}

/// A timer whose first wait lasts an hour more than it was asked to.
struct Slept(StoppedClock, AtomicBool);

impl Slept {
    fn new(clock: &StoppedClock) -> Self {
        Self(clock.clone(), AtomicBool::new(false))
    }
}

impl Timer for Slept {
    async fn sleep(&self, duration: Duration) {
        let slept = !self.1.swap(true, Ordering::Relaxed);
        let more = Duration::from_secs(if slept { 3_600 } else { 0 });
        self.0.advance(duration.saturating_add(more));
        std::future::ready(()).await;
    }
}

#[tokio::test]
async fn two_processes_each_run_a_job_and_hand_it_the_same_instants() {
    let run = async |started: &str| {
        let clock = StoppedClock::at(at(started));
        let timer = StoppedTimer::new(&clock);
        let (stop, told) = watch::channel(false);
        let job = fired_by("sweep", seven(), &clock, stop, 3, DONE);
        let (notes, _) = redacted();
        job.run("sweep", &clock, &timer, stopped(told), &notes)
            .await;
        job.ran_at()
    };
    // Neither names its instants from when it started.
    let first = seven().next_after(at("2026-01-01T00:00:00Z")).unwrap();
    let before = first.checked_sub(Duration::from_secs(1)).unwrap();
    assert_eq!(
        run("2026-01-01T00:00:00Z").await,
        run(&before.to_string()).await
    );
}

/// Fails on the first run, saying a password, panics on the second, and
/// is done on the third.
fn failing(run: usize, _: &StoppedClock) -> Result<(), io::Error> {
    match run {
        1 => Err(io::Error::other("the export refused password=hunter2")),
        2 => panic!("the export panicked"),
        _ => Ok(()),
    }
}

#[tokio::test]
async fn a_run_that_fails_or_panics_is_said_and_the_next_runs_at_its_instant() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let job = scheduled("export", "* * * * *", &clock, stop, 3, failing);
    let (notes, kept) = redacted();
    job.run("export", &clock, &timer, stopped(told), &notes)
        .await;
    assert_eq!(
        job.ran_at(),
        [
            at("2026-01-01T00:01:00Z"),
            at("2026-01-01T00:02:00Z"),
            at("2026-01-01T00:03:00Z"),
        ]
    );
    assert_eq!(
        job.lines(),
        ["error the job `export` failed", "info the job `export` ran"]
    );
    assert_eq!(said(&kept), ["error the job `export` stopped with a panic"]);
}

#[tokio::test]
async fn a_stop_cuts_a_wait_and_no_run_begins_after_it() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (never, _) = watch::channel(false);
    let job = scheduled("tick", "* * * * *", &clock, never, usize::MAX, DONE);
    let (notes, kept) = redacted();
    // A stop told in ten seconds, before the first instant, thirty seconds
    // off: the wait for it is cut, and the job never runs.
    let stop = timer.sleep(Duration::from_secs(10));
    job.run("tick", &clock, &timer, stop, &notes).await;
    assert_eq!(job.ran_at(), Vec::<Timestamp>::new());
    assert_eq!(clock.now(), at("2026-01-01T00:00:40Z"));
    assert_eq!(
        timer.waits(),
        [Duration::from_secs(10), Duration::from_secs(30)]
    );
    assert_eq!(said(&kept), Vec::<String>::new());

    let (stop, told) = watch::channel(true);
    let job = scheduled("tick", "* * * * *", &clock, stop, usize::MAX, DONE);
    let (notes, kept) = redacted();
    let waits = timer.waits().len();
    job.run("tick", &clock, &timer, stopped(told), &notes).await;
    assert_eq!(job.ran_at(), Vec::<Timestamp>::new());
    assert_eq!(
        timer.waits().len(),
        waits,
        "a host that stopped waits for nothing"
    );
    assert_eq!(said(&kept), Vec::<String>::new());
}

#[tokio::test]
async fn a_schedule_that_fires_no_more_ends_its_job_with_a_warning() {
    // Past the last minute an instant can be: the next is past the end of time.
    let clock = StoppedClock::at(at("9999-12-30T22:00:00.5Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let job = scheduled("last", "* * * * *", &clock, stop, usize::MAX, DONE);
    let (notes, kept) = redacted();
    job.run("last", &clock, &timer, stopped(told), &notes).await;
    assert_eq!(job.ran_at(), Vec::<Timestamp>::new());
    assert_eq!(
        said(&kept),
        ["warning the job `last` has no instant left to run at"]
    );
}

#[tokio::test]
async fn each_job_is_a_task_that_ends_as_the_process_stops() {
    let mut app = App::new(());
    for name in ["one", "other"] {
        let daily = schedule("@daily");
        app = app
            .schedule(name, daily, |_, _| async { Ok::<(), io::Error>(()) })
            .unwrap();
    }
    let (notes, kept) = redacted();
    let (stop, told) = watch::channel(false);
    let mut tasks = spawned(&Arc::new(app), &told, &notes);
    assert_eq!(tasks.len(), 2);
    stop.send_replace(true);
    while let Some(ended) = tasks.join_next().await {
        ended.unwrap();
    }
    assert_eq!(said(&kept), Vec::<String>::new());
}

#[tokio::test]
async fn a_job_of_a_moment_runs_at_it_and_again_a_minute_later_where_a_run_left_it() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let runs: Runs = Arc::new(Mutex::new(Vec::new()));
    let (noted, seen) = (Arc::clone(&runs), clock.clone());
    let moment = SystemTime::try_from(at("2026-01-01T00:00:40Z")).unwrap();
    let app = App::new(()).schedule_at(
        "post",
        move |_| async move { Ok::<_, io::Error>(Some(moment)) },
        move |_, fired: Fired| {
            let run = {
                let mut runs = noted.lock().unwrap();
                runs.push((seen.now(), Timestamp::try_from(fired.due()).unwrap()));
                runs.len()
            };
            if run >= 2 {
                stop.send_replace(true);
            }
            async { Ok::<(), io::Error>(()) }
        },
    );
    let app = Arc::new(app.unwrap());
    let (written, _) = redacted();
    let looking = looked(
        &app,
        "post",
        &Alone,
        &clock,
        &timer,
        stopped(told),
        &written,
    );
    timer.run(looking).await;
    let due = at("2026-01-01T00:00:40Z");
    assert_eq!(
        *runs.lock().unwrap(),
        [(due, due), (at("2026-01-01T00:01:40Z"), due)]
    );
}

#[tokio::test]
async fn a_job_of_a_moment_that_names_none_is_looked_at_once_a_minute() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:00Z"));
    let timer = StoppedTimer::new(&clock);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (noted, seen) = (Arc::clone(&asked), clock.clone());
    let app = App::new(()).schedule_at(
        "post",
        move |_| {
            noted.lock().unwrap().push(seen.now());
            async { Ok::<Option<SystemTime>, io::Error>(None) }
        },
        |_, _| async { Ok::<(), io::Error>(()) },
    );
    let app = Arc::new(app.unwrap());
    let (written, kept) = redacted();
    // Stopped two minutes and a half in.
    let stop = timer.sleep(Duration::from_secs(150));
    timer
        .run(looked(&app, "post", &Alone, &clock, &timer, stop, &written))
        .await;
    let asked = asked.lock().unwrap();
    assert!(asked.contains(&at("2026-01-01T00:01:00Z")), "{asked:?}");
    assert!(asked.contains(&at("2026-01-01T00:02:00Z")), "{asked:?}");
    assert_eq!(said(&kept), Vec::<String>::new());
}

#[tokio::test]
async fn each_job_of_a_moment_is_a_task_that_ends_as_the_process_stops() {
    let app = App::new(()).schedule_at(
        "post",
        |_| async { Ok::<Option<SystemTime>, io::Error>(None) },
        |_, _| async { Ok::<(), io::Error>(()) },
    );
    let (notes, kept) = redacted();
    let (stop, told) = watch::channel(false);
    let mut tasks = spawned(&Arc::new(app.unwrap()), &told, &notes);
    assert_eq!(tasks.len(), 1);
    stop.send_replace(true);
    while let Some(ended) = tasks.join_next().await {
        ended.unwrap();
    }
    assert_eq!(said(&kept), Vec::<String>::new());
}

#[tokio::test]
async fn a_run_of_a_moment_that_panics_is_said_and_the_job_is_looked_at_again() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let runs = Arc::new(Mutex::new(0_usize));
    let counted = Arc::clone(&runs);
    let moment = SystemTime::try_from(at("2026-01-01T00:00:40Z")).unwrap();
    let app = App::new(()).schedule_at(
        "post",
        move |_| async move { Ok::<_, io::Error>(Some(moment)) },
        move |_, _| {
            let run = {
                let mut runs = counted.lock().unwrap();
                *runs = runs.saturating_add(1);
                *runs
            };
            if run >= 2 {
                stop.send_replace(true);
            }
            assert!(run > 1, "the post panicked");
            async { Ok::<(), io::Error>(()) }
        },
    );
    let app = Arc::new(app.unwrap());
    let (written, kept) = redacted();
    timer
        .run(looked(
            &app,
            "post",
            &Alone,
            &clock,
            &timer,
            stopped(told),
            &written,
        ))
        .await;
    assert_eq!(*runs.lock().unwrap(), 2);
    assert_eq!(said(&kept), ["error the job `post` stopped with a panic"]);
}

/// Whether a process runs a job, as a test scripted, one answer for each
/// instant in turn, and each instant it was asked about with the clock's
/// reading.
struct Scripted(Mutex<Vec<Turn>>, Mutex<Vec<(Timestamp, Timestamp)>>);

impl Scripted {
    fn new(turns: Vec<Turn>) -> Self {
        Self(Mutex::new(turns), Mutex::new(Vec::new()))
    }

    fn asked(&self, at: Timestamp, now: Timestamp) -> Turn {
        self.1.lock().unwrap().push((at, now));
        self.0.lock().unwrap().remove(0)
    }
}

impl Turns for Scripted {
    fn turn(
        &self,
        _: &str,
        _: &When,
        at: Timestamp,
        now: Timestamp,
    ) -> impl Future<Output = Turn> + Send {
        std::future::ready(self.asked(at, now))
    }

    fn moment(
        &self,
        _: &str,
        moment: Timestamp,
        now: Timestamp,
    ) -> impl Future<Output = Turn> + Send {
        std::future::ready(self.asked(moment, now))
    }
}

#[tokio::test]
async fn a_run_another_process_takes_or_none_can_be_told_of_is_not_run_here() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let job = scheduled("tick", "* * * * *", &clock, stop, 1, DONE);
    let (notes, kept) = redacted();
    // The third instant is run for the instant the ledger hands it.
    let handed = at("2026-01-01T00:02:00Z");
    let turns = Scripted::new(vec![
        Turn::Pass,
        Turn::Broke("the job `tick` did not run: the disk is full".to_owned()),
        Turn::Run(handed),
    ]);
    job.run_by("tick", &turns, &clock, &timer, stopped(told), &notes)
        .await;
    let runs = job.runs.lock().unwrap().clone();
    assert_eq!(runs, [(at("2026-01-01T00:03:00Z"), handed)]);
    assert_eq!(
        said(&kept),
        ["error the job `tick` did not run: the disk is full"]
    );
    // Each instant is asked about as it comes, by the clock's reading.
    let minute = |m: &str| at(&format!("2026-01-01T00:0{m}:00Z"));
    assert_eq!(
        *turns.1.lock().unwrap(),
        [
            (minute("1"), minute("1")),
            (minute("2"), minute("2")),
            (minute("3"), minute("3")),
        ]
    );
}

#[tokio::test]
async fn a_process_that_slept_asks_whether_it_runs_by_the_clock_it_woke_to() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let (stop, told) = watch::channel(false);
    let job = scheduled("tick", "* * * * *", &clock, stop, 1, DONE);
    let (notes, _) = redacted();
    let woke = at("2026-01-01T01:01:00Z");
    let turns = Scripted::new(vec![Turn::Run(woke)]);
    let tick = Job {
        name: "tick",
        when: &job.when,
        turns: &turns,
    };
    run(
        &job.app,
        tick,
        &clock,
        &Slept::new(&clock),
        stopped(told),
        &notes,
    )
    .await;
    let asked = turns.1.lock().unwrap().clone();
    assert_eq!(asked, [(at("2026-01-01T00:01:00Z"), woke)]);
    assert_eq!(job.ran_at(), [woke]);
}

#[tokio::test]
async fn a_moment_another_process_runs_is_looked_at_again_a_minute_later() {
    let clock = StoppedClock::at(at("2026-01-01T00:00:30Z"));
    let timer = StoppedTimer::new(&clock);
    let (stop, told) = watch::channel(false);
    let runs: Runs = Arc::new(Mutex::new(Vec::new()));
    let (fired_at, seen) = (Arc::clone(&runs), clock.clone());
    let moment = at("2026-01-01T00:00:40Z");
    let named = SystemTime::try_from(moment).unwrap();
    let app = App::new(()).schedule_at(
        "post",
        move |_| async move { Ok::<_, io::Error>(Some(named)) },
        move |_, fired: Fired| {
            let due = Timestamp::try_from(fired.due()).unwrap();
            fired_at.lock().unwrap().push((seen.now(), due));
            stop.send_replace(true);
            async { Ok::<(), io::Error>(()) }
        },
    );
    let app = Arc::new(app.unwrap());
    let (notes, kept) = redacted();
    let turns = Scripted::new(vec![
        Turn::Pass,
        Turn::Broke("the job `post` did not run: the disk is full".to_owned()),
        Turn::Run(moment),
    ]);
    timer
        .run(looked(
            &app,
            "post",
            &turns,
            &clock,
            &timer,
            stopped(told),
            &notes,
        ))
        .await;
    let (second, third) = (at("2026-01-01T00:01:40Z"), at("2026-01-01T00:02:40Z"));
    assert_eq!(*runs.lock().unwrap(), [(third, moment)]);
    assert_eq!(
        *turns.1.lock().unwrap(),
        [(moment, moment), (moment, second), (moment, third)]
    );
    assert_eq!(
        said(&kept),
        ["error the job `post` did not run: the disk is full"]
    );
}
