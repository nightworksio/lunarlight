//! The ledger over SQLite in memory, where what the statements say is what
//! a real database keeps, and over a scripted database for the answers a
//! real one cannot be made to give.

use std::error::Error as _;

use lunarlight_schedule::Interval;
use lunarlight_store::{Dialect, StoreError};
use lunarlight_store_sqlite::Sqlite;
use lunarlight_testkit::ScriptedSql;
use lunarlight_testkit::schedule::utc;

use super::*;

/// The first of January 2026 at midnight, UTC, in seconds since the Unix
/// epoch.
const MIDNIGHT: i64 = 1_767_225_600;

/// [`MIDNIGHT`], and `seconds` after.
fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(MIDNIGHT.checked_add(seconds).unwrap()).unwrap()
}

/// [`at`], in milliseconds since the Unix epoch, as the table holds it.
fn ms(seconds: i64) -> i64 {
    at(seconds).as_millisecond()
}

/// Each minute, on UTC's wall clock.
fn minutely() -> When {
    utc("* * * * *").unwrap().into()
}

/// The rows of the table, by the job's name.
async fn rows(sqlite: &Sqlite) -> Vec<(String, i64)> {
    let read = Statement::query(
        "SELECT job, ran_to FROM lunarlight_cron ORDER BY job",
        vec![],
    );
    let answers = sqlite.transaction(vec![read]).await.unwrap();
    Answer::first(answers)
        .rows
        .into_iter()
        .map(|row| row_of(row).unwrap())
        .collect()
}

/// Runs `text` in a transaction of its own.
async fn run_sql(sqlite: &Sqlite, text: &str) {
    let statement = Statement::change(text, vec![]);
    sqlite.transaction(vec![statement]).await.unwrap();
}

/// A ledger over SQLite in memory, laid out.
async fn laid_out() -> Ledger<Sqlite> {
    let ledger = Ledger::new(Sqlite::in_memory().unwrap());
    assert_eq!(ledger.lay_out().await.unwrap(), 1);
    // Once it is made, it is made.
    assert_eq!(ledger.lay_out().await.unwrap(), 0);
    ledger
}

/// What a caller that reads the ledger and takes `job` at `now` comes to.
async fn taken<S: Sql>(ledger: &Ledger<S>, job: &str, when: &When, now: Timestamp) -> Taken {
    let entries = ledger.read().await.unwrap();
    ledger.take(&entries, job, when, now).await.unwrap()
}

#[test]
fn the_last_instant_since_it_ran_and_no_later_than_now_is_due() {
    let when = minutely();
    assert_eq!(due(&when, ms(30), at(70)), Some(at(60)));
    // One that fell behind is due once, for the last instant it missed.
    assert_eq!(due(&when, ms(30), at(605)), Some(at(600)));
    // An instant at now is due, and one at the instant it ran to is not.
    assert_eq!(due(&when, ms(30), at(60)), Some(at(60)));
    assert_eq!(due(&when, ms(60), at(90)), None);
    assert_eq!(due(&when, ms(30), at(59)), None);
    // An instant a clock ahead wrote is not due until now reaches it.
    assert_eq!(due(&when, ms(3_600), at(600)), None);
    // One no instant can be is never due.
    assert_eq!(due(&when, i64::MIN, at(600)), None);
}

#[tokio::test]
async fn a_job_the_ledger_does_not_know_is_met_and_runs_from_its_next_instant() {
    let ledger = laid_out().await;
    let when = minutely();
    assert_eq!(taken(&ledger, "sweep", &when, at(30)).await, Taken::Met);
    assert_eq!(rows(&ledger.sql).await, [("sweep".to_owned(), ms(30))]);
    assert_eq!(taken(&ledger, "sweep", &when, at(50)).await, Taken::NotDue);
    assert_eq!(rows(&ledger.sql).await, [("sweep".to_owned(), ms(30))]);
    assert_eq!(
        taken(&ledger, "sweep", &when, at(70)).await,
        Taken::Run(at(60))
    );
    assert_eq!(rows(&ledger.sql).await, [("sweep".to_owned(), ms(70))]);
    // Its instant is read up to now: the same take again runs nothing.
    assert_eq!(taken(&ledger, "sweep", &when, at(70)).await, Taken::NotDue);
}

#[tokio::test]
async fn of_two_callers_that_read_one_instant_one_claims_the_run() {
    let ledger = laid_out().await;
    let when = minutely();
    ledger.meet(&["sweep"], at(30)).await.unwrap();
    let (one, other) = (ledger.read().await.unwrap(), ledger.read().await.unwrap());
    let first = ledger.take(&one, "sweep", &when, at(70)).await.unwrap();
    let second = ledger.take(&other, "sweep", &when, at(71)).await.unwrap();
    assert_eq!((first, second), (Taken::Run(at(60)), Taken::Elsewhere));
    assert_eq!(rows(&ledger.sql).await, [("sweep".to_owned(), ms(70))]);
}

#[tokio::test]
async fn a_job_met_twice_keeps_the_instant_it_was_first_met_at() {
    let ledger = laid_out().await;
    ledger.meet(&["sweep", "export"], at(30)).await.unwrap();
    ledger.meet(&["sweep"], at(90)).await.unwrap();
    assert_eq!(
        rows(&ledger.sql).await,
        [("export".to_owned(), ms(30)), ("sweep".to_owned(), ms(30))]
    );
    let entries = ledger.read().await.unwrap();
    assert_eq!(entries.ran_to("export"), Some(ms(30)));
    assert_eq!(entries.ran_to("report"), None);
}

#[tokio::test]
async fn a_job_of_an_interval_runs_once_for_the_last_instant_however_many_it_missed() {
    let ledger = laid_out().await;
    let ninety: When = Interval::minutes(90).unwrap().into();
    assert_eq!(taken(&ledger, "sweep", &ninety, at(0)).await, Taken::Met);
    // Midnight is one of its instants, so 04:30 is as well, and two more are
    // between them.
    let late = taken(&ledger, "sweep", &ninety, at(5 * 3_600)).await;
    assert_eq!(late, Taken::Run(at(16_200)));
    assert_eq!(late.kind(), "run");
}

#[tokio::test]
async fn a_row_the_ledger_does_not_write_is_refused() {
    let ledger = laid_out().await;
    let soon = "INSERT INTO lunarlight_cron (job, ran_to) VALUES ('sweep', 'soon')";
    run_sql(&ledger.sql, soon).await;
    let refused = ledger.read().await.unwrap_err();
    assert!(matches!(refused, LedgerError::Row));
    assert_eq!(refused.kind(), "row");
    let said = "the table of the scheduled jobs holds a row of no job";
    assert_eq!(refused.to_string(), said);
    assert!(refused.source().is_none());
    assert_eq!(row_of(vec![Value::Text("sweep".to_owned())]), None);
}

#[tokio::test]
async fn a_table_that_cannot_be_read_is_refused_with_its_fault() {
    let ledger = laid_out().await;
    run_sql(&ledger.sql, "DROP TABLE lunarlight_cron").await;
    let refused = ledger.read().await.unwrap_err();
    assert!(matches!(refused, LedgerError::Store(_)));
    assert_eq!(refused.kind(), "store");
    let said = "the table of the scheduled jobs could not be read or written";
    assert_eq!(refused.said(), said);
    assert!(refused.to_string().starts_with(&format!("{said}: ")));
    assert!(refused.source().is_some());
}

#[tokio::test]
async fn a_row_that_cannot_be_written_is_refused_and_its_run_is_not_claimed() {
    let ledger = laid_out().await;
    let when = minutely();
    let refuse = |when: &str| {
        format!(
            "CREATE TRIGGER refused_{when} BEFORE {when} ON lunarlight_cron BEGIN SELECT RAISE(ABORT, 'refused'); END"
        )
    };
    run_sql(&ledger.sql, &refuse("INSERT")).await;
    let entries = ledger.read().await.unwrap();
    let refused = ledger.take(&entries, "sweep", &when, at(30)).await;
    assert!(matches!(refused, Err(LedgerError::Store(_))));

    run_sql(&ledger.sql, "DROP TRIGGER refused_INSERT").await;
    assert_eq!(taken(&ledger, "sweep", &when, at(30)).await, Taken::Met);
    run_sql(&ledger.sql, &refuse("UPDATE")).await;
    let entries = ledger.read().await.unwrap();
    let refused = ledger.take(&entries, "sweep", &when, at(90)).await;
    assert!(matches!(refused, Err(LedgerError::Store(_))));
    assert_eq!(rows(&ledger.sql).await, [("sweep".to_owned(), ms(30))]);
}

#[tokio::test]
async fn a_table_that_cannot_be_made_is_refused_with_its_fault() {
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
    let refused = Ledger::new(&sql).lay_out().await.unwrap_err();
    assert!(matches!(refused, LedgerError::Layout(_)));
    assert_eq!(refused.kind(), "layout");
    let said = "the table of the scheduled jobs could not be made";
    assert_eq!(refused.said(), said);
    assert!(refused.to_string().starts_with(&format!("{said}: ")));
    assert!(refused.source().is_some());
    sql.finish().unwrap();
}

#[tokio::test]
async fn the_statements_bind_each_value_where_the_dialect_says() {
    const MET: &str =
        "INSERT INTO lunarlight_cron (job, ran_to) VALUES ($1, $2) ON CONFLICT (job) DO NOTHING";
    const CLAIM: &str = "UPDATE lunarlight_cron SET ran_to = $1 WHERE job = $2 AND ran_to = $3";
    let sql = ScriptedSql::new(Dialect::Postgres)
        .answering([(MET, Answer::changed(1))])
        .answering([(CLAIM, Answer::changed(1))]);
    let ledger = Ledger::new(&sql);
    let when = minutely();
    let met = ledger
        .take(&Entries::default(), "sweep", &when, at(30))
        .await;
    assert_eq!(met.unwrap(), Taken::Met);
    let entries = Entries {
        rows: vec![("sweep".to_owned(), ms(30))],
    };
    let run = ledger.take(&entries, "sweep", &when, at(70)).await;
    assert_eq!(run.unwrap(), Taken::Run(at(60)));
    sql.finish().unwrap();
    let sent = sql.sent();
    let values: Vec<Vec<Value>> = sent
        .iter()
        .map(|statements| statements[0].params.clone())
        .collect();
    assert_eq!(
        values,
        [
            vec![Value::from("sweep"), Value::from(ms(30))],
            vec![
                Value::from(ms(70)),
                Value::from("sweep"),
                Value::from(ms(30))
            ],
        ]
    );
}

#[test]
fn each_take_and_each_error_names_its_kind() {
    let kinds = [
        Taken::Met,
        Taken::NotDue,
        Taken::Run(at(0)),
        Taken::Elsewhere,
    ]
    .map(Taken::kind);
    assert_eq!(kinds, ["met", "not_due", "run", "elsewhere"]);
}
