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
            answered(fire(&app, at(minutes), MINUTE)).unwrap(),
            Ok(count)
        );
    }
    assert_eq!(ran(&app), [("sweep".to_owned(), instant_at(60))]);
}

#[test]
fn a_firing_runs_each_job_due_since_the_last_for_the_instant_it_was_due() {
    let app = app(false);
    assert_eq!(answered(fire(&app, at(5), MINUTE)).unwrap(), Ok(1));
    assert_eq!(answered(fire(&app, at(6), MINUTE)).unwrap(), Ok(0));
    assert_eq!(ran(&app), [("sweep".to_owned(), instant_at(5))]);
}

#[test]
fn a_trigger_that_fires_less_often_runs_what_fell_due_between_in_order_of_instant_then_job() {
    let app = app(false);
    assert_eq!(
        answered(fire(&app, at(15), Duration::from_mins(15))).unwrap(),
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
    let unfired = answered(fire(&app, at(10), Duration::from_mins(10))).unwrap();
    assert_eq!(unfired, Err(Unfired::Failed(vec!["report".to_owned()])));
    assert_eq!(ran(&app).len(), 3);
    let shown = Unfired::Failed(vec!["report".to_owned(), "sweep".to_owned()]).to_string();
    assert_eq!(shown, "the jobs `report`, `sweep` failed");
}

#[test]
fn a_firing_with_no_time_runs_no_job() {
    let app = app(false);
    let unfired = answered(fire(&app, f64::NAN, MINUTE)).unwrap();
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
        answered(fire(&app, 60_000.0, Duration::from_hours(1))).unwrap(),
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
