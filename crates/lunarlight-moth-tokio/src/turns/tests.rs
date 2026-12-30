//! The ledger's answers, over a scripted database: one that is claimed, one
//! another process claimed first, and one that cannot be read.

use std::sync::Arc;

use lunarlight_store::{Answer, Dialect, StoreError, Value};
use lunarlight_testkit::ScriptedSql;
use lunarlight_testkit::schedule::utc;

use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// The statements a ledger over SQLite sends.
const READ: &str = "SELECT job, CAST(ran_to AS TEXT) FROM lunarlight_cron";
const CLAIM: &str = "UPDATE lunarlight_cron SET ran_to = ?1 WHERE job = ?2 AND ran_to = ?3";

/// What the ledger reads: the job `tick`, read up to `ran_to`.
fn ledger_of(ran_to: &str) -> Answer {
    let ran_to = at(ran_to).as_millisecond();
    Answer::rows(vec![vec![
        Value::from("tick"),
        Value::from(ran_to.to_string()),
    ]])
}

/// What a process does with the job `tick`, each minute, at `now` by the
/// ledger.
async fn turn(shared: &Shared<Arc<ScriptedSql>>, now: &str) -> Turn {
    let when: When = utc("* * * * *").unwrap().into();
    shared.turn("tick", &when, at(now), at(now)).await
}

#[tokio::test]
async fn a_process_runs_a_job_where_it_claims_the_run_in_the_ledger() {
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(READ, ledger_of("2026-01-01T00:00:30Z"))])
        .answering([(CLAIM, Answer::changed(1))])
        .answering([(READ, ledger_of("2026-01-01T00:00:30Z"))])
        .answering([(CLAIM, Answer::changed(0))])
        .answering([(READ, ledger_of("2026-01-01T00:02:00Z"))])
        .failing([READ], StoreError::unavailable("the disk is full"));
    let sql = Arc::new(sql);
    let shared = Shared(Ledger::new(Arc::clone(&sql)));
    // A process that woke late runs the last instant it missed.
    let late = "2026-01-01T00:02:10Z";
    let ran = turn(&shared, late).await;
    assert_eq!(ran, Turn::Run(at("2026-01-01T00:02:00Z")));
    // Another process claimed it first.
    assert_eq!(turn(&shared, late).await, Turn::Pass);
    // Another ran it, and moved its instant on.
    assert_eq!(turn(&shared, "2026-01-01T00:02:01Z").await, Turn::Pass);
    let Turn::Broke(line) = turn(&shared, late).await else {
        panic!("a ledger that cannot be read is noted");
    };
    let broke = "the job `tick` did not run: the table of the scheduled jobs could not be \
                 read or written: ";
    assert!(line.starts_with(broke), "{line}");
    sql.finish().unwrap();
}

#[tokio::test]
async fn a_process_runs_a_moment_where_it_claims_the_run_in_the_ledger() {
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(READ, ledger_of("2026-01-01T00:00:30Z"))])
        .answering([(CLAIM, Answer::changed(1))])
        .answering([(READ, ledger_of("2026-01-01T00:00:45Z"))])
        .answering([(READ, ledger_of("2026-01-01T00:00:45Z"))])
        .answering([(CLAIM, Answer::changed(1))])
        .failing([READ], StoreError::unavailable("the disk is full"));
    let sql = Arc::new(sql);
    let shared = Shared(Ledger::new(Arc::clone(&sql)));
    let moment = at("2026-01-01T00:00:40Z");
    let asked = async |now: &str| shared.moment("tick", moment, at(now)).await;
    assert_eq!(asked("2026-01-01T00:00:45Z").await, Turn::Run(moment));
    // Another process ran it a second ago.
    assert_eq!(asked("2026-01-01T00:00:46Z").await, Turn::Pass);
    // The run left it where it was, so it runs again a minute later.
    assert_eq!(asked("2026-01-01T00:01:45Z").await, Turn::Run(moment));
    let Turn::Broke(line) = asked("2026-01-01T00:02:45Z").await else {
        panic!("a ledger that cannot be read is noted");
    };
    assert!(line.starts_with("the job `tick` did not run: "), "{line}");
    sql.finish().unwrap();
}
