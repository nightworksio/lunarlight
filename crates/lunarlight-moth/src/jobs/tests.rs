use std::sync::Mutex;
use std::task::Poll;
use std::time::{Duration, UNIX_EPOCH};

use lunarlight_port::poll_once;
use lunarlight_testkit::schedule::utc;
use lunarlight_trace::Value;

use super::*;
use crate::app::App;
use crate::log::{Level, Line, Logs, kept};

/// A job's error, which quotes what it connected to.
#[derive(Debug)]
struct Stuck(&'static str);

impl fmt::Display for Stuck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for Stuck {}

/// What the tests' jobs did: the name and the instant of each run.
type Ran = Mutex<Vec<(String, SystemTime)>>;

/// The instant `minutes` past 08:00 UTC on 15 January 2027.
fn at(minutes: u64) -> SystemTime {
    let seconds = minutes.saturating_mul(60).saturating_add(1_800_000_000);
    UNIX_EPOCH
        .checked_add(Duration::from_secs(seconds))
        .unwrap()
}

/// `cron` on UTC's wall clock.
fn every(cron: &str) -> When {
    utc(cron).unwrap().into()
}

/// A job that writes down that it ran, and logs a line of its own.
async fn sweep(ran: Arc<Ran>, fired: Fired) -> Result<(), Stuck> {
    fired.logger().info("swept");
    ran.lock()
        .unwrap()
        .push((fired.name().to_owned(), fired.due()));
    Ok(())
}

/// A job that fails, quoting what it connected to.
async fn stuck(_: Arc<Ran>, _: Fired) -> Result<(), Stuck> {
    Err(Stuck("postgres://admin:hunter2@db refused"))
}

/// An application of two jobs: `sweep` every five minutes, and `report`
/// at ten past eight each day.
fn app() -> App<Ran> {
    App::new(Ran::default())
        .schedule("sweep", every("*/5 * * * *"), sweep)
        .unwrap()
        .schedule("report", every("10 8 * * *"), sweep)
        .unwrap()
}

/// What `app` answers as it fires `name` at `due`, which it answers at once.
fn fired(app: &App<Ran>, name: &str, due: SystemTime) -> Result<(), JobError> {
    let Poll::Ready(answer) = poll_once(app.fire(name, due)) else {
        panic!("a job that answers at once is run when it is first polled");
    };
    answer
}

#[test]
fn an_application_lists_its_jobs_for_its_host_in_the_order_they_were_added() {
    let app = app();
    let jobs: Vec<(&str, &When)> = app.jobs().collect();
    assert_eq!(
        jobs,
        [
            ("sweep", &every("*/5 * * * *")),
            ("report", &every("10 8 * * *"))
        ]
    );
    let Err(repeated) = app.schedule("sweep", every("0 * * * *"), sweep) else {
        panic!("a second job of a name is not added");
    };
    assert_eq!(repeated.kind(), "repeated");
    assert_eq!(repeated.name(), "sweep");
    assert_eq!(
        repeated.to_string(),
        "the application has a job `sweep` already"
    );
}

#[test]
fn the_jobs_due_in_a_stretch_are_in_the_order_of_their_instants_and_of_the_jobs() {
    let app = app();
    assert_eq!(
        app.due(at(0), at(15)),
        [
            ("sweep", at(5)),
            ("sweep", at(10)),
            ("report", at(10)),
            ("sweep", at(15))
        ]
    );
    assert_eq!(
        app.due(at(0), at(4)),
        Vec::<(&str, std::time::SystemTime)>::new()
    );
    assert_eq!(app.next_due(at(0)), Some(("sweep", at(5))));
    assert_eq!(app.next_due(at(5)), Some(("sweep", at(10))));
    assert_eq!(App::new(()).next_due(at(0)), None);
}

#[test]
fn a_job_of_an_interval_is_due_at_each_of_its_instants() {
    let ninety = lunarlight_schedule::Interval::minutes(90).unwrap();
    let app = App::new(Ran::default())
        .schedule("sweep", ninety, sweep)
        .unwrap();
    // 08:00 is no whole number of ninety minutes past midnight; 09:00 is.
    assert_eq!(
        app.due(at(0), at(150)),
        [("sweep", at(60)), ("sweep", at(150))]
    );
    assert_eq!(app.next_due(at(60)), Some(("sweep", at(150))));
}

#[test]
fn an_instant_past_what_a_schedule_reads_has_nothing_due() {
    let schedule = every("*/5 * * * *");
    let far = UNIX_EPOCH
        .checked_add(Duration::from_secs(400_000_000_000))
        .unwrap();
    assert_eq!(next(&schedule, far), None);
    assert_eq!(fires(&schedule, far, far).count(), 0);
}

#[test]
fn a_job_fired_is_handed_its_instant_and_its_run_is_logged() {
    let (lines, sink) = kept();
    let app = app().log(move |line: &Line| sink.write(line));
    fired(&app, "report", at(10)).unwrap();
    assert_eq!(
        *app.context().lock().unwrap(),
        [("report".to_owned(), at(10))]
    );
    let lines = lines.lock().unwrap();
    let written: Vec<(Level, &str)> = lines
        .iter()
        .map(|line| (line.level(), line.text()))
        .collect();
    assert_eq!(
        written,
        [
            (Level::Info, "swept"),
            (Level::Info, "the job `report` ran")
        ]
    );
    assert!(lines.iter().all(|line| line.id().is_none()));
    let ran = lines.get(1).unwrap();
    assert_eq!(ran.attributes(), [("moth.job.name", Value::from("report"))]);
    assert_eq!(ran.to_string(), "info the job `report` ran");
}

#[test]
fn a_job_that_fails_keeps_its_fault_out_of_its_line_and_its_words() {
    let (lines, sink) = kept();
    let app = App::new(Ran::default())
        .log(move |line: &Line| sink.write(line))
        .schedule("stuck", every("* * * * *"), stuck)
        .unwrap();
    let Err(failed) = fired(&app, "stuck", at(1)) else {
        panic!("a job whose work fails fails");
    };
    assert_eq!(failed.kind(), "failed");
    assert_eq!(failed.to_string(), "the job `stuck` failed");
    assert_eq!(
        format!("{failed:?}"),
        r#"JobError { kind: "failed", name: "stuck", .. }"#
    );
    let fault = failed.source().unwrap().downcast_ref::<Stuck>().unwrap();
    assert_eq!(fault.0, "postgres://admin:hunter2@db refused");
    let lines = lines.lock().unwrap();
    let line = lines.first().unwrap();
    assert_eq!(
        (line.level(), line.text()),
        (Level::Error, "the job `stuck` failed")
    );
    assert_eq!(
        line.attributes(),
        [
            ("moth.job.name", Value::from("stuck")),
            ("exception.message", Value::from("the job `stuck` failed")),
        ]
    );
    assert_eq!(line.to_string(), "error the job `stuck` failed");
}

#[test]
fn a_job_the_application_does_not_have_is_not_run() {
    let app = app();
    let Err(unknown) = fired(&app, "backup", at(0)) else {
        panic!("a job the application does not have is not run");
    };
    assert_eq!(unknown.kind(), "unknown");
    assert_eq!(unknown.to_string(), "the application has no job `backup`");
    assert!(unknown.source().is_none());
    assert!(app.context().lock().unwrap().is_empty());
}

#[test]
fn what_fired_a_job_shows_its_name_its_instant_and_its_logger() {
    let fired = Fired::new(
        "sweep",
        at(0),
        Logger::new(Arc::new(Logs::new()), None, None),
    );
    let shown = format!("{fired:?}");
    assert!(
        shown.starts_with(r#"Fired { name: "sweep", due: "#),
        "{shown}"
    );
    assert!(
        shown.ends_with("logger: Logger { id: None, .. } }"),
        "{shown}"
    );
}
