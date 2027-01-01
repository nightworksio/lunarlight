use std::error::Error;
use std::sync::{Arc, Mutex};

use lunarlight_moth::{App, Fired};
use lunarlight_schedule::Schedule;
use lunarlight_testkit::answered;
use lunarlight_testkit::schedule::utc;

use super::*;

/// What the tests' jobs did: the name and the instant of each run.
type Ran = Mutex<Vec<(String, SystemTime)>>;

/// A job's error, which quotes what it connected to.
#[derive(Debug)]
struct Stuck;

impl fmt::Display for Stuck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("postgres://admin:hunter2@db refused")
    }
}

impl Error for Stuck {}

/// The instant `minutes` past 08:00 UTC on 15 January 2027, in JavaScript's
/// milliseconds.
fn at(minutes: u64) -> f64 {
    let seconds = minutes.saturating_mul(60).saturating_add(1_800_000_000);
    format!("{seconds}000").parse().unwrap()
}

/// The same instant, as the application is handed it.
fn instant_at(minutes: u64) -> SystemTime {
    let seconds = minutes.saturating_mul(60).saturating_add(1_800_000_000);
    SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(seconds))
        .unwrap()
}

/// `cron` on UTC's wall clock.
fn every(cron: &str) -> Schedule {
    utc(cron).unwrap()
}

async fn kept(ran: Arc<Ran>, fired: Fired) -> Result<(), Stuck> {
    ran.lock()
        .unwrap()
        .push((fired.name().to_owned(), fired.due()));
    Ok(())
}

async fn stuck(ran: Arc<Ran>, fired: Fired) -> Result<(), Stuck> {
    ran.lock()
        .unwrap()
        .push((fired.name().to_owned(), fired.due()));
    Err(Stuck)
}

/// An application of `sweep` every five minutes and `report` at ten past
/// eight each day; `report` fails where `failing` says so.
fn app(failing: bool) -> App<Ran> {
    let app = App::new(Ran::default())
        .schedule("sweep", every("*/5 * * * *"), kept)
        .unwrap();
    if failing {
        app.schedule("report", every("10 8 * * *"), stuck).unwrap()
    } else {
        app.schedule("report", every("10 8 * * *"), kept).unwrap()
    }
}

/// The trigger of every job that names no other.
const EACH: &str = "* * * * *";

/// What a firing of [`EACH`] for `milliseconds` runs, where no job names a
/// trigger.
async fn swept_by(app: &App<Ran>, milliseconds: f64, every: Duration) -> Result<usize, Unfired> {
    let firing = Firing {
        cron: EACH,
        milliseconds,
    };
    fire(app, firing, &Crons::default(), every, &mut Vec::new()).await
}

fn ran(app: &App<Ran>) -> Vec<(String, SystemTime)> {
    app.context().lock().unwrap().clone()
}

#[test]
fn an_interval_s_instants_are_each_one_firing_s() {
    let ninety = lunarlight_schedule::Interval::minutes(90).unwrap();
    let app = App::new(Ran::default())
        .schedule("sweep", ninety, kept)
        .unwrap();
    // 09:00 is one of its instants, and the firing after it runs nothing.
    for (minutes, count) in [(59, 0), (60, 1), (61, 0)] {
        assert_eq!(
            answered(swept_by(&app, at(minutes), MINUTE)).unwrap(),
            Ok(count)
        );
    }
    assert_eq!(ran(&app), [("sweep".to_owned(), instant_at(60))]);
}

#[test]
fn a_firing_runs_each_job_due_since_the_last_for_the_instant_it_was_due() {
    let app = app(false);
    assert_eq!(answered(swept_by(&app, at(5), MINUTE)).unwrap(), Ok(1));
    assert_eq!(answered(swept_by(&app, at(6), MINUTE)).unwrap(), Ok(0));
    assert_eq!(ran(&app), [("sweep".to_owned(), instant_at(5))]);
}

#[test]
fn a_trigger_that_fires_less_often_runs_what_fell_due_between_in_order_of_instant_then_job() {
    let app = app(false);
    assert_eq!(
        answered(swept_by(&app, at(15), Duration::from_mins(15))).unwrap(),
        Ok(4)
    );
    assert_eq!(
        ran(&app),
        [
            ("sweep".to_owned(), instant_at(5)),
            ("sweep".to_owned(), instant_at(10)),
            ("report".to_owned(), instant_at(10)),
            ("sweep".to_owned(), instant_at(15)),
        ]
    );
}

#[test]
fn a_job_that_fails_is_named_and_the_rest_still_run() {
    let app = app(true);
    let unfired = answered(swept_by(&app, at(10), Duration::from_mins(10))).unwrap();
    assert_eq!(unfired, Err(Unfired::Failed(vec!["report".to_owned()])));
    assert_eq!(ran(&app).len(), 3);
    let shown = Unfired::Failed(vec!["report".to_owned(), "sweep".to_owned()]).to_string();
    assert_eq!(shown, "the jobs `report`, `sweep` failed");
}

#[test]
fn a_firing_with_no_time_runs_no_job() {
    let app = app(false);
    let unfired = answered(swept_by(&app, f64::NAN, MINUTE)).unwrap();
    assert_eq!(unfired, Err(Unfired::Untimed));
    assert_eq!(
        Unfired::Untimed.to_string(),
        "the cron trigger fired with no time it was set for"
    );
    assert_eq!(ran(&app), Vec::<(String, std::time::SystemTime)>::new());
}

#[test]
fn a_firing_near_the_epoch_reads_from_the_epoch() {
    let app = App::new(Ran::default())
        .schedule("sweep", every("* * * * *"), kept)
        .unwrap();
    assert_eq!(
        answered(swept_by(&app, 60_000.0, Duration::from_hours(1))).unwrap(),
        Ok(1)
    );
}

#[test]
fn a_time_is_a_whole_number_of_milliseconds_from_the_epoch() {
    let epoch = SystemTime::UNIX_EPOCH;
    assert_eq!(instant(0.0), Some(epoch));
    assert_eq!(instant(1.0), epoch.checked_add(Duration::from_millis(1)));
    let late = 18_014_398_509_481_984.0;
    assert_eq!(
        instant(late),
        epoch.checked_add(Duration::from_millis(18_014_398_509_481_984))
    );
    for none in [
        -1.0,
        -0.0,
        0.5,
        1e300,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert_eq!(instant(none), None, "{none}");
    }
}

/// `report` fired by a trigger of its own at three each night, and `sweep` by
/// the trigger of every minute.
fn nightly(app: &App<Ran>) -> Crons {
    let jobs = app.jobs().map(|(name, _)| name);
    let crons = Crons::default().firing("0 3 * * *".to_owned(), "report", jobs);
    crons.unwrap()
}

#[test]
fn a_trigger_of_a_job_s_own_fires_it_alone_and_for_its_own_instant() {
    let app = app(false);
    let crons = nightly(&app);
    // `sweep` is due at five past, and is not this trigger's to run.
    let own = Firing {
        cron: "0 3 * * *",
        milliseconds: at(5),
    };
    assert_eq!(
        answered(fire(&app, own, &crons, MINUTE, &mut Vec::new())).unwrap(),
        Ok(1)
    );
    assert_eq!(ran(&app), [("report".to_owned(), instant_at(5))]);
}

#[test]
fn a_job_with_a_trigger_of_its_own_is_left_alone_by_the_trigger_of_the_rest() {
    let app = app(false);
    let crons = nightly(&app);
    // Both are due at ten past by the schedules the application gave them.
    let each = Firing {
        cron: EACH,
        milliseconds: at(10),
    };
    assert_eq!(
        answered(fire(&app, each, &crons, MINUTE, &mut Vec::new())).unwrap(),
        Ok(1)
    );
    assert_eq!(ran(&app), [("sweep".to_owned(), instant_at(10))]);
}

#[test]
fn two_jobs_of_one_trigger_run_in_the_order_they_were_named_though_one_fails() {
    let app = app(true);
    let jobs = || app.jobs().map(|(name, _)| name);
    let crons = Crons::default().firing(EACH.to_owned(), "report", jobs());
    let crons = crons.unwrap().firing(EACH.to_owned(), "sweep", jobs());
    let each = Firing {
        cron: EACH,
        milliseconds: at(1),
    };
    let unfired = answered(fire(&app, each, &crons.unwrap(), MINUTE, &mut Vec::new())).unwrap();
    assert_eq!(unfired, Err(Unfired::Failed(vec!["report".to_owned()])));
    let names: Vec<String> = ran(&app).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["report", "sweep"]);
}

#[test]
fn a_trigger_is_named_for_a_job_there_is_and_for_each_once() {
    let app = app(false);
    let jobs = || app.jobs().map(|(name, _)| name);
    let unknown = Crons::default().firing(EACH.to_owned(), "tidy", jobs());
    let unknown = unknown.unwrap_err();
    assert_eq!((unknown.kind(), unknown.name()), ("unknown", "tidy"));
    let again = nightly(&app).firing("0 4 * * *".to_owned(), "report", jobs());
    let again = again.unwrap_err();
    assert_eq!((again.kind(), again.name()), ("repeated", "report"));
}

#[test]
fn the_trigger_of_every_job_runs_a_job_of_a_moment_whose_moment_came() {
    let moment = instant_at(7);
    let app = app(false)
        .schedule_at(
            "post",
            move |_| async move { Ok::<_, Stuck>(Some(moment)) },
            kept,
        )
        .unwrap();
    assert_eq!(answered(swept_by(&app, at(6), MINUTE)).unwrap(), Ok(0));
    assert_eq!(answered(swept_by(&app, at(8), MINUTE)).unwrap(), Ok(1));
    assert_eq!(ran(&app), [("post".to_owned(), moment)]);
    // A trigger of a job's own runs that job alone, and looks at no moment.
    let crons = nightly(&app);
    let firing = Firing {
        cron: "0 3 * * *",
        milliseconds: at(9),
    };
    assert_eq!(
        answered(fire(&app, firing, &crons, MINUTE, &mut Vec::new())).unwrap(),
        Ok(1)
    );
    assert_eq!(ran(&app).len(), 2);
}

#[test]
fn the_jobs_a_firing_s_jobs_wake_are_added_whether_another_fails() {
    let soon = Wake::at("tidy", instant_at(7));
    let waking = soon.clone();
    let app = app(true)
        .schedule("merge", every("10 8 * * *"), move |_, _| {
            let wake = waking.clone();
            async move { Ok::<_, Stuck>(wake) }
        })
        .unwrap();
    let firing = Firing {
        cron: EACH,
        milliseconds: at(10),
    };
    let mut wakes = Vec::new();
    let crons = Crons::default();
    let fired = fire(&app, firing, &crons, MINUTE, &mut wakes);
    let unfired = answered(fired).unwrap();
    assert_eq!(unfired, Err(Unfired::Failed(vec!["report".to_owned()])));
    assert_eq!(wakes, [soon]);
}
