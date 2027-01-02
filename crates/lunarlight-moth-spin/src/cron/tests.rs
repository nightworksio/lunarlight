//! A tick over SQLite in memory: what the statements say is what a real
//! database keeps.

use std::error::Error;
use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use lunarlight_moth::Fired;
use lunarlight_queue::{Consumer, MessageId, Received, WorkError};
use lunarlight_rand::Undrawn;
use lunarlight_schedule::Schedule;
use lunarlight_store::{Answer, Dialect, FailedKind, Statement, Value};
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::schedule::utc;
use lunarlight_testkit::{FakeBacklog, ScriptedSql, StoppedClock};

use super::*;
use crate::testing::{Nudge, nudges};

/// A tick of an application that was handed no queue.
async fn tick<S, C, X>(sql: &S, clock: &C, app: &App<X>, polling: Polling) -> Ticked
where
    S: Sql,
    C: Clock,
    X: Send + Sync + 'static,
{
    super::tick(sql, clock, app, polling, &Handed::default()).await
}

/// Each run of a job: its name and the instant it was due at.
#[derive(Debug, Default)]
struct Ran(Mutex<Vec<(String, SystemTime)>>);

impl Ran {
    fn runs(&self) -> Vec<(String, SystemTime)> {
        self.0.lock().unwrap().clone()
    }
}

/// A job's own fault, which may quote what it connects to.
#[derive(Debug)]
struct Stuck;

impl fmt::Display for Stuck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the mail server at mail://u:hunter2@mail.example did not answer")
    }
}

impl Error for Stuck {}

async fn mark(ran: Arc<Ran>, fired: Fired) -> Result<(), Stuck> {
    ran.0
        .lock()
        .unwrap()
        .push((fired.name().to_owned(), fired.due()));
    Ok(())
}

async fn stuck(_: Arc<Ran>, _: Fired) -> Result<(), Stuck> {
    Err(Stuck)
}

/// The schedule of `cron`, in UTC.
fn every(cron: &str) -> Schedule {
    utc(cron).unwrap()
}

/// The first of January 2026 at midnight, UTC, in seconds since the Unix
/// epoch.
const MIDNIGHT: i64 = 1_767_225_600;

/// [`MIDNIGHT`], and `seconds` after.
fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(MIDNIGHT.checked_add(seconds).unwrap()).unwrap()
}

/// What a job is handed as the instant it was due at, `seconds` after
/// [`MIDNIGHT`].
fn due(seconds: i64) -> SystemTime {
    SystemTime::try_from(at(seconds)).unwrap()
}

/// An application whose job `sweep` runs each minute.
fn sweeping() -> App<Ran> {
    App::new(Ran::default())
        .schedule("sweep", every("* * * * *"), mark)
        .unwrap()
}

/// The rows of the table, by the job's name.
async fn rows(sqlite: &SqliteSql) -> Vec<(String, i64)> {
    let read = Statement::query(
        "SELECT job, ran_to FROM lunarlight_cron ORDER BY job",
        vec![],
    );
    let answers = sqlite.transaction(vec![read]).await.unwrap();
    Answer::first(answers)
        .rows
        .into_iter()
        .map(|row| match row.as_slice() {
            [Value::Text(job), Value::Integer(ran_to)] => (job.clone(), *ran_to),
            _ => panic!("a row of no job"),
        })
        .collect()
}

/// Runs `text` in a transaction of its own.
async fn run_sql(sqlite: &SqliteSql, text: &str) {
    let statement = Statement::change(text, vec![]);
    sqlite.transaction(vec![statement]).await.unwrap();
}

#[tokio::test]
async fn a_job_the_table_does_not_know_is_written_in_and_runs_from_its_next_instant() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        sweeping(),
    );
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(ticked.said(), Ok(()));
    assert_eq!(
        rows(&sqlite).await,
        [("sweep".to_owned(), at(30).as_millisecond())]
    );
    assert_eq!(
        app.context().runs(),
        Vec::<(String, std::time::SystemTime)>::new()
    );

    clock.set(at(70));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs(), [("sweep".to_owned(), due(60))]);
    assert_eq!(
        rows(&sqlite).await,
        [("sweep".to_owned(), at(70).as_millisecond())]
    );

    // Its instant is read up to now: the same tick again runs nothing.
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs().len(), 1);
}

#[tokio::test]
async fn a_job_that_fell_behind_runs_once_for_the_last_instant_it_missed() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        sweeping(),
    );
    tick(&sqlite, &clock, &app, Polling::new()).await;
    clock.set(at(10 * 60 + 5));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs(), [("sweep".to_owned(), due(10 * 60))]);
}

#[tokio::test]
async fn an_instant_a_clock_ahead_wrote_is_not_due_until_now_reaches_it() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        sweeping(),
    );
    tick(&sqlite, &clock, &app, Polling::new()).await;
    let ahead = at(3600).as_millisecond();
    run_sql(
        &sqlite,
        &format!("UPDATE lunarlight_cron SET ran_to = {ahead}"),
    )
    .await;
    clock.set(at(600));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(
        app.context().runs(),
        Vec::<(String, std::time::SystemTime)>::new()
    );
    assert_eq!(rows(&sqlite).await, [("sweep".to_owned(), ahead)]);
}

#[tokio::test]
async fn a_run_another_tick_claimed_first_is_not_run_again() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        sweeping(),
    );
    Ledger::new(&sqlite).lay_out().await.unwrap();
    tick(&sqlite, &clock, &app, Polling::new()).await;
    // Another tick moved the row on first, so this one's claim moves none.
    let claimed =
        "CREATE TRIGGER claimed BEFORE UPDATE ON lunarlight_cron BEGIN SELECT RAISE(IGNORE); END";
    run_sql(&sqlite, claimed).await;
    clock.set(at(90));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(ticked.broke.is_empty());
    assert_eq!(
        app.context().runs(),
        Vec::<(String, std::time::SystemTime)>::new()
    );
}

#[tokio::test]
async fn a_job_that_fails_is_said_by_its_name_and_keeps_no_other_from_running() {
    let app = App::new(Ran::default())
        .schedule("stuck", every("* * * * *"), stuck)
        .unwrap()
        .schedule("sweep", every("* * * * *"), mark)
        .unwrap();
    let (sqlite, clock) = (SqliteSql::in_memory().unwrap(), StoppedClock::at(at(30)));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    clock.set(at(90));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs(), [("sweep".to_owned(), due(60))]);
    assert_eq!(ticked.said(), Err("the job `stuck` failed".to_owned()));
    // The application logged the failure as it fired the job.
    assert_eq!(ticked.lines(), Vec::<(bool, String)>::new());
    assert!(!format!("{:?}", ticked.broke).contains("hunter2"));
}

#[tokio::test]
async fn an_application_of_no_job_and_no_queue_asks_nothing_of_the_database() {
    let sql = ScriptedSql::new(Dialect::Sqlite);
    let app = App::new(());
    let ticked = tick(&sql, &StoppedClock::at(at(0)), &app, Polling::new()).await;
    assert!(ticked.broke.is_empty());
    assert_eq!(ticked.polled, Polled::default());
    sql.finish().unwrap();
}

#[tokio::test]
async fn a_table_that_cannot_be_made_is_said_and_runs_nothing() {
    // The database is down: the list of migrations can be neither read nor
    // made, so the layout fails before its first statement.
    const READ: &str =
        "SELECT number, name FROM lunarlight_migrations WHERE history = ?1 ORDER BY number";
    const MADE: &str = "CREATE TABLE IF NOT EXISTS lunarlight_migrations (history TEXT NOT NULL, number BIGINT NOT NULL, name TEXT NOT NULL, PRIMARY KEY (history, number))";
    let down = || StoreError::unavailable("no answer in 5s");
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .failing([READ], down())
        .failing([MADE], down())
        .failing([READ], down());
    let ticked = tick(&sql, &StoppedClock::at(at(0)), &sweeping(), Polling::new()).await;
    assert!(matches!(
        ticked.broke.as_slice(),
        [Broke::Ledger(LedgerError::Layout(_))]
    ));
    let said = "the table of the scheduled jobs could not be made".to_owned();
    assert_eq!(ticked.said(), Err(said.clone()));
    let lines = ticked.lines();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].0);
    assert!(lines[0].1.starts_with(&format!("{said}: ")));
    sql.finish().unwrap();
}

#[tokio::test]
async fn a_table_that_cannot_be_read_is_said() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        sweeping(),
    );
    Ledger::new(&sqlite).lay_out().await.unwrap();
    run_sql(&sqlite, "DROP TABLE lunarlight_cron").await;
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(matches!(
        ticked.broke.as_slice(),
        [Broke::Ledger(LedgerError::Store(_))]
    ));
    assert_eq!(
        ticked.said(),
        Err("the table of the scheduled jobs could not be read or written".to_owned())
    );
    let lines = ticked.lines();
    assert!(
        lines[0]
            .1
            .starts_with("the table of the scheduled jobs could not be read or written: ")
    );
}

#[tokio::test]
async fn a_row_this_host_did_not_write_is_said_and_runs_nothing() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        sweeping(),
    );
    Ledger::new(&sqlite).lay_out().await.unwrap();
    run_sql(
        &sqlite,
        "INSERT INTO lunarlight_cron (job, ran_to) VALUES ('sweep', 'soon')",
    )
    .await;
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(matches!(
        ticked.broke.as_slice(),
        [Broke::Ledger(LedgerError::Row)]
    ));
    let said = "the table of the scheduled jobs holds a row of no job";
    assert_eq!(ticked.said(), Err(said.to_owned()));
    assert_eq!(ticked.lines(), [(true, said.to_owned())]);
}

#[tokio::test]
async fn a_row_that_cannot_be_written_is_said_and_its_job_does_not_run() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        sweeping(),
    );
    Ledger::new(&sqlite).lay_out().await.unwrap();
    let refuse = |when: &str| {
        format!(
            "CREATE TRIGGER refused_{when} BEFORE {when} ON lunarlight_cron BEGIN SELECT RAISE(ABORT, 'refused'); END"
        )
    };
    run_sql(&sqlite, &refuse("INSERT")).await;
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(matches!(
        ticked.broke.as_slice(),
        [Broke::Ledger(LedgerError::Store(_))]
    ));

    run_sql(&sqlite, "DROP TRIGGER refused_INSERT").await;
    tick(&sqlite, &clock, &app, Polling::new()).await;
    run_sql(&sqlite, &refuse("UPDATE")).await;
    clock.set(at(90));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(matches!(
        ticked.broke.as_slice(),
        [Broke::Ledger(LedgerError::Store(_))]
    ));
    assert_eq!(
        app.context().runs(),
        Vec::<(String, std::time::SystemTime)>::new()
    );
}

#[tokio::test]
async fn a_job_of_an_interval_runs_once_for_the_last_instant_however_many_it_missed() {
    let sqlite = SqliteSql::in_memory().unwrap();
    let ninety = lunarlight_schedule::Interval::minutes(90).unwrap();
    let app = App::new(Ran::default())
        .schedule("sweep", ninety, mark)
        .unwrap();
    let clock = StoppedClock::at(at(0));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    // Midnight is one of its instants, so 04:30 is as well, and two more are
    // between them.
    clock.set(at(5 * 3_600));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    // Another instance of Spin that ticks at once finds it done.
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs(), [("sweep".to_owned(), due(16_200))]);
}

/// An application that consumes the queue `nudges`, each message done.
fn nudged() -> App<Ran> {
    let handler = |_: Received<Nudge>| async { Ok::<(), WorkError>(()) };
    App::new(Ran::default())
        .queue(Consumer::new(nudges(), handler, Undrawn))
        .unwrap()
}

/// Sends `count` nudges to the queue of `sqlite`, laid out first.
async fn nudge(sqlite: &SqliteSql, clock: &StoppedClock, count: u32) {
    let queue = SqlQueue::new(sqlite, clock.clone(), Duration::from_secs(10)).unwrap();
    queue.lay_out().await.unwrap();
    for n in 0..count {
        let id = MessageId::new(&format!("nudge-{n}")).unwrap();
        nudges().send(&queue, id, &Nudge).await.unwrap();
    }
}

#[tokio::test]
async fn a_tick_polls_the_queues_a_batch_at_a_time_as_many_rounds_as_it_may() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(0)),
        nudged(),
    );
    nudge(&sqlite, &clock, 5).await;
    let mut polling = Polling::new();
    polling.claims.batch = 2;
    polling.rounds = 2;
    let ticked = tick(&sqlite, &clock, &app, polling).await;
    assert_eq!(ticked.polled.done, 4);
    assert!(ticked.polled.more);
    let said = "the queues were polled: 4 done, 0 to be tried again, 0 set aside, 0 lost, \
                and more are due";
    assert_eq!(ticked.lines(), [(false, said.to_owned())]);
    let ticked = tick(&sqlite, &clock, &app, polling).await;
    assert_eq!(ticked.polled.done, 1);
    assert!(!ticked.polled.more);
    assert_eq!(
        ticked.lines()[0].1,
        "the queues were polled: 1 done, 0 to be tried again, 0 set aside, 0 lost"
    );
    // A queue with nothing due is polled once, and nothing is said of it.
    let ticked = tick(&sqlite, &clock, &app, polling).await;
    assert_eq!(ticked.polled, Polled::default());
    assert_eq!(ticked.lines(), Vec::<(bool, String)>::new());
}

#[tokio::test]
async fn a_tick_lets_go_of_what_was_done_longer_ago_than_the_polling_says() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(0)),
        nudged(),
    );
    let mut polling = Polling::new();
    polling.claims.remembered = Duration::from_hours(24 * 30);
    let queue = SqlQueue::new(&sqlite, clock.clone(), Duration::from_secs(10)).unwrap();
    queue.lay_out().await.unwrap();
    let done = async |id: &str, polling| {
        let id = MessageId::new(id).unwrap();
        nudges().send(&queue, id, &Nudge).await.unwrap();
        tick(&sqlite, &clock, &app, polling).await.polled.done
    };
    assert_eq!(done("a", polling).await, 1);
    clock.advance(Duration::from_hours(48));
    assert_eq!(done("b", polling).await, 1);
    assert_eq!(done("a", polling).await, 0, "it is remembered still");
    // The tick that does `c` lets go of `a`, as nobody says otherwise.
    assert_eq!(done("c", Polling::new()).await, 1);
    assert_eq!(done("a", polling).await, 1);
}

#[tokio::test]
async fn a_tick_polls_each_queue_the_application_was_handed_and_no_table_beside() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(0)),
        nudged(),
    );
    let minute = Duration::from_secs(60);
    let queue = Arc::new(FakeBacklog::new(&clock, minute).unwrap());
    let send = async |id: &str| {
        let id = MessageId::new(id).unwrap();
        nudges().send(&*queue, id, &Nudge).await.unwrap();
    };
    send("a").await;
    let mut handed = Handed::default();
    handed.others.push(queue.clone());
    // The table is not made, so a poll of it would break.
    let ticked = super::tick(&sqlite, &clock, &app, Polling::new(), &handed).await;
    assert_eq!((ticked.polled.done, ticked.said()), (1, Ok(())));

    queue.fail_next(StoreError::unavailable("no answer"));
    let ticked = super::tick(&sqlite, &clock, &app, Polling::new(), &handed).await;
    assert!(matches!(ticked.broke.as_slice(), [Broke::Queues(_)]));

    nudge(&sqlite, &clock, 1).await;
    send("b").await;
    handed.table = true;
    let ticked = super::tick(&sqlite, &clock, &app, Polling::new(), &handed).await;
    assert_eq!((ticked.polled.done, ticked.said()), (2, Ok(())));
}

#[tokio::test]
async fn no_round_is_still_one_round() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(0)),
        nudged(),
    );
    nudge(&sqlite, &clock, 3).await;
    let mut polling = Polling::new();
    polling.claims.batch = 1;
    polling.rounds = 0;
    let ticked = tick(&sqlite, &clock, &app, polling).await;
    assert_eq!(ticked.polled.done, 1);
}

#[tokio::test]
async fn queues_that_cannot_be_polled_are_said() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(0)),
        nudged(),
    );
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(matches!(ticked.broke.as_slice(), [Broke::Queues(_)]));
    assert_eq!(
        ticked.said(),
        Err("the queues could not be polled".to_owned())
    );
    assert!(
        ticked.lines()[0]
            .1
            .starts_with("the queues could not be polled: ")
    );

    let mut polling = Polling::new();
    polling.claims.visibility = Duration::ZERO;
    let ticked = tick(&sqlite, &clock, &app, polling).await;
    assert!(matches!(ticked.broke.as_slice(), [Broke::Visibility]));
    let said = "the queues' polling claims a message for no while";
    assert_eq!(ticked.said(), Err(said.to_owned()));
    assert_eq!(ticked.lines(), [(true, said.to_owned())]);
}

#[tokio::test]
async fn what_broke_is_said_in_the_order_it_did() {
    let failed = StoreError::new(FailedKind::Unavailable, "the disk is full");
    let ticked = Ticked {
        broke: vec![Broke::Ledger(LedgerError::Row), Broke::Queues(failed)],
        ..Ticked::default()
    };
    assert_eq!(
        ticked.said(),
        Err(
            "the table of the scheduled jobs holds a row of no job; the queues could not be polled"
                .to_owned()
        )
    );
}

#[test]
fn a_poll_is_told_of_where_it_handled_any_message_whatever_became_of_it() {
    let told = |done: u32, again: u32, aside: u32, lost: u32| {
        let ticked = Ticked {
            polled: Polled {
                done,
                again,
                aside,
                lost,
                more: false,
            },
            ..Ticked::default()
        };
        ticked.lines()
    };
    assert_eq!(told(0, 0, 0, 0), Vec::<(bool, String)>::new());
    for (counts, said) in [
        (
            (1, 0, 0, 0),
            "1 done, 0 to be tried again, 0 set aside, 0 lost",
        ),
        (
            (0, 2, 0, 0),
            "0 done, 2 to be tried again, 0 set aside, 0 lost",
        ),
        (
            (0, 0, 3, 0),
            "0 done, 0 to be tried again, 3 set aside, 0 lost",
        ),
        (
            (0, 0, 0, 4),
            "0 done, 0 to be tried again, 0 set aside, 4 lost",
        ),
    ] {
        let (done, again, aside, lost) = counts;
        assert_eq!(
            told(done, again, aside, lost),
            [(false, format!("the queues were polled: {said}"))]
        );
    }
}

/// An application whose job `post` runs at the moment it holds, where it
/// holds one.
fn posting(moment: Option<SystemTime>) -> App<Ran> {
    let held = Arc::new(Mutex::new(moment));
    App::new(Ran::default())
        .schedule_at(
            "post",
            move |_| {
                let moment = *held.lock().unwrap();
                async move { Ok::<_, Stuck>(moment) }
            },
            mark,
        )
        .unwrap()
}

#[tokio::test]
async fn a_job_of_a_moment_runs_once_a_tick_for_its_moment_once_it_came() {
    let sqlite = SqliteSql::in_memory().unwrap();
    let clock = StoppedClock::at(at(30));
    let app = posting(Some(due(45)));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(app.context().runs().is_empty(), "its moment has not come");
    assert_eq!(rows(&sqlite).await, Vec::<(String, i64)>::new());

    clock.set(at(50));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(ticked.said(), Ok(()));
    assert_eq!(app.context().runs(), [("post".to_owned(), due(45))]);
    assert_eq!(
        rows(&sqlite).await,
        [("post".to_owned(), at(50).as_millisecond())]
    );
    // A tick of the same instant, on another instance, runs nothing.
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs().len(), 1);
    // The moment a run left where it was runs again at the next tick.
    clock.set(at(110));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs().len(), 2);
}

#[tokio::test]
async fn a_job_of_no_moment_runs_at_no_tick() {
    let sqlite = SqliteSql::in_memory().unwrap();
    let clock = StoppedClock::at(at(30));
    let app = posting(None);
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(ticked.said(), Ok(()));
    assert_eq!(app.context().runs(), Vec::<(String, SystemTime)>::new());
}

/// An application whose job `post`, at the moment 45 seconds in, fails.
fn failing_post() -> App<Ran> {
    App::new(Ran::default())
        .schedule_at("post", |_| async { Ok::<_, Stuck>(Some(due(45))) }, stuck)
        .unwrap()
}

#[tokio::test]
async fn a_job_of_a_moment_that_fails_is_said_by_its_name() {
    let (sqlite, clock) = (SqliteSql::in_memory().unwrap(), StoppedClock::at(at(50)));
    let ticked = tick(&sqlite, &clock, &failing_post(), Polling::new()).await;
    assert_eq!(ticked.said(), Err("the job `post` failed".to_owned()));
}

#[tokio::test]
async fn a_job_of_a_moment_another_tick_claimed_first_is_not_run_again() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(50)),
        posting(Some(due(45))),
    );
    Ledger::new(&sqlite).lay_out().await.unwrap();
    let claimed =
        "CREATE TRIGGER claimed BEFORE UPDATE ON lunarlight_cron BEGIN SELECT RAISE(IGNORE); END";
    run_sql(&sqlite, claimed).await;
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(ticked.broke.is_empty());
    assert_eq!(app.context().runs(), Vec::<(String, SystemTime)>::new());
}

#[tokio::test]
async fn a_job_of_a_moment_whose_row_cannot_be_written_is_said_and_does_not_run() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(50)),
        posting(Some(due(45))),
    );
    Ledger::new(&sqlite).lay_out().await.unwrap();
    for when in ["INSERT", "UPDATE"] {
        let refused = format!(
            "CREATE TRIGGER refused BEFORE {when} ON lunarlight_cron BEGIN SELECT RAISE(ABORT, 'refused'); END"
        );
        run_sql(&sqlite, &refused).await;
        let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
        assert!(
            matches!(
                ticked.broke.as_slice(),
                [Broke::Ledger(LedgerError::Store(_))]
            ),
            "{when}"
        );
        assert_eq!(app.context().runs(), Vec::<(String, SystemTime)>::new());
        run_sql(&sqlite, "DROP TRIGGER refused").await;
    }
}

#[tokio::test]
async fn a_moment_past_the_last_instant_a_tick_can_be_has_not_come() {
    let far = SystemTime::UNIX_EPOCH + Duration::from_secs(400_000_000_000);
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(50)),
        posting(Some(far)),
    );
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(ticked.said(), Ok(()));
    assert_eq!(app.context().runs(), Vec::<(String, SystemTime)>::new());
}

/// The wakes `sqlite` holds, each its job and its seconds after [`MIDNIGHT`].
async fn held(sqlite: &SqliteSql) -> Vec<(String, i64)> {
    let wakes = Ledger::new(sqlite).wakes(Timestamp::MAX).await.unwrap();
    let after = |at: Timestamp| at.as_second().checked_sub(MIDNIGHT).unwrap();
    let rows = wakes.all().map(|(job, at)| (job.to_owned(), after(at)));
    rows.collect()
}

/// Keeps a wake of `job` at each of `woken`, as an answer of `app` would.
async fn wake(sqlite: &SqliteSql, clock: &StoppedClock, app: &App<Ran>, job: &str, woken: &[i64]) {
    for seconds in woken {
        let wake = Wake::at(job, due(*seconds));
        keep(sqlite, clock, app, &wake).await.unwrap();
    }
}

#[tokio::test]
async fn a_job_an_answer_wakes_runs_once_at_the_first_tick_after_its_instant() {
    let app = App::new(Ran::default())
        .schedule("tidy", every("0 0 1 1 *"), mark)
        .unwrap();
    let (sqlite, clock) = (SqliteSql::in_memory().unwrap(), StoppedClock::at(at(30)));
    // One whose instant has passed is due at once, and two that came are one.
    wake(&sqlite, &clock, &app, "tidy", &[10, 50, 200]).await;
    assert_eq!(
        held(&sqlite).await,
        [30, 50, 200].map(|at| ("tidy".to_owned(), at))
    );
    clock.set(at(60));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(ticked.said(), Ok(()));
    assert_eq!(app.context().runs(), [("tidy".to_owned(), due(50))]);
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs().len(), 1);
    assert_eq!(held(&sqlite).await, [("tidy".to_owned(), 200)]);
}

#[tokio::test]
async fn a_job_woken_as_its_own_instant_is_due_runs_once_for_that() {
    let (sqlite, clock) = (SqliteSql::in_memory().unwrap(), StoppedClock::at(at(30)));
    let (sweeping, posting) = (sweeping(), posting(Some(due(45))));
    tick(&sqlite, &clock, &sweeping, Polling::new()).await;
    wake(&sqlite, &clock, &sweeping, "sweep", &[40, 65]).await;
    wake(&sqlite, &clock, &posting, "post", &[50]).await;
    clock.set(at(70));
    tick(&sqlite, &clock, &sweeping, Polling::new()).await;
    assert_eq!(sweeping.context().runs(), [("sweep".to_owned(), due(60))]);
    tick(&sqlite, &clock, &posting, Polling::new()).await;
    assert_eq!(posting.context().runs(), [("post".to_owned(), due(45))]);
    assert_eq!(held(&sqlite).await.len(), 0);
}

#[tokio::test]
async fn a_job_of_a_moment_that_names_none_is_woken_all_the_same() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        posting(None),
    );
    wake(&sqlite, &clock, &app, "post", &[40]).await;
    clock.set(at(60));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs(), [("post".to_owned(), due(40))]);
}

#[tokio::test]
async fn a_job_that_wakes_another_at_a_tick_has_it_run_at_a_later_one() {
    let app = App::new(Ran::default())
        .schedule("merge", every("* * * * *"), |_, fired: Fired| async move {
            Ok::<_, Stuck>(Wake::at("tidy", fired.due()))
        })
        .unwrap()
        .schedule("lost", every("* * * * *"), |_, _| async {
            Ok::<_, Stuck>(Wake::at("nobody", due(0)))
        })
        .unwrap()
        .schedule("tidy", every("0 0 1 1 *"), mark)
        .unwrap();
    let (sqlite, clock) = (SqliteSql::in_memory().unwrap(), StoppedClock::at(at(30)));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    clock.set(at(61));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    let said = "the job `nobody` was to be woken, and the application has none";
    assert_eq!(ticked.said(), Err(said.to_owned()));
    assert_eq!(ticked.lines(), [(true, said.to_owned())]);
    assert_eq!(app.context().runs().len(), 0);
    clock.set(at(62));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs(), [("tidy".to_owned(), due(61))]);
}

#[tokio::test]
async fn a_wake_that_cannot_be_kept_or_taken_is_said() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        posting(None),
    );
    let far = SystemTime::UNIX_EPOCH + Duration::from_secs(400_000_000_000);
    let past = keep(&sqlite, &clock, &app, &Wake::at("post", far)).await;
    assert_eq!(
        past.unwrap_err().to_string(),
        "the job `post` was to be woken at an instant past the last there is"
    );
    wake(&sqlite, &clock, &app, "post", &[40]).await;
    for when in ["INSERT", "DELETE"] {
        let refused = format!(
            "CREATE TRIGGER refused_{when} BEFORE {when} ON lunarlight_wakes BEGIN SELECT RAISE(ABORT, 'refused'); END"
        );
        run_sql(&sqlite, &refused).await;
    }
    let refused = keep(&sqlite, &clock, &app, &Wake::at("post", due(50))).await;
    assert!(matches!(refused, Err(Broke::Ledger(LedgerError::Store(_)))));
    clock.set(at(60));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert!(matches!(
        ticked.broke.as_slice(),
        [Broke::Ledger(LedgerError::Store(_))]
    ));
    assert_eq!(app.context().runs().len(), 0);
    assert_eq!(held(&sqlite).await, [("post".to_owned(), 40)]);
}

#[tokio::test]
async fn a_wake_is_not_kept_where_the_ledger_cannot_be_laid_out() {
    let sqlite = SqliteSql::in_memory().unwrap();
    run_sql(&sqlite, "CREATE TABLE lunarlight_wakes (x INTEGER)").await;
    let clock = StoppedClock::at(at(30));
    let refused = keep(&sqlite, &clock, &posting(None), &Wake::at("post", due(40))).await;
    assert!(matches!(
        refused,
        Err(Broke::Ledger(LedgerError::Layout(_)))
    ));
}

#[tokio::test]
async fn rows_the_ledger_does_not_write_are_counted_and_the_jobs_run() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        sweeping(),
    );
    tick(&sqlite, &clock, &app, Polling::new()).await;
    for row in [
        "INSERT INTO lunarlight_cron (job, ran_to) VALUES (x'00', 1)",
        "INSERT INTO lunarlight_wakes (job, due) VALUES ('sweep', 1.5)",
    ] {
        run_sql(&sqlite, row).await;
    }
    clock.set(at(59));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(ticked.said(), Ok(()));
    let said = "rows of the scheduled jobs passed over, as they could not be read: 2";
    assert_eq!(ticked.lines(), [(true, said.to_owned())]);
    clock.set(at(70));
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(app.context().runs(), [("sweep".to_owned(), due(60))]);
}

#[tokio::test]
async fn a_wake_past_the_most_of_a_job_is_said_by_the_job_s_name() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        posting(None),
    );
    let most = lunarlight_ledger::MOST_WAKES;
    let rows = format!(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {most}) INSERT INTO lunarlight_wakes (job, due) SELECT 'post', i FROM n"
    );
    Ledger::new(&sqlite).lay_out().await.unwrap();
    run_sql(&sqlite, &rows).await;
    let full = keep(&sqlite, &clock, &app, &Wake::at("post", due(40))).await;
    assert_eq!(
        full.unwrap_err().to_string(),
        "the job `post` is not woken: the job has as many wakes as the ledger holds of one"
    );
}

#[tokio::test]
async fn the_wakes_of_a_job_the_application_has_not_are_let_go_of_and_counted() {
    let (sqlite, clock, app) = (
        SqliteSql::in_memory().unwrap(),
        StoppedClock::at(at(30)),
        posting(None),
    );
    Ledger::new(&sqlite).lay_out().await.unwrap();
    Ledger::new(&sqlite).wake("gone", at(0)).await.unwrap();
    tick(&sqlite, &clock, &app, Polling::new()).await;
    assert_eq!(held(&sqlite).await, [("gone".to_owned(), 0)]);
    clock.set(at(86_400));
    let ticked = tick(&sqlite, &clock, &app, Polling::new()).await;
    let said = "wakes let go of, as the application has no such job: 1";
    assert_eq!(ticked.lines(), [(false, said.to_owned())]);
    assert_eq!(held(&sqlite).await.len(), 0);
}
