//! The ledger's answers, over a scripted database: one that is claimed, one
//! another process claimed first, and one that cannot be read.

use std::sync::Arc;

use lunarlight_store::{Answer, Dialect, StoreError, Value};
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::ScriptedSql;
use lunarlight_testkit::schedule::utc;

use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// The statements a ledger over SQLite sends.
const READ: &str = "SELECT job, CAST(ran_to AS TEXT) FROM lunarlight_cron";
const CLAIM: &str = "UPDATE lunarlight_cron SET ran_to = ?1 WHERE job = ?2 AND ran_to = ?3";

const SERVED: &str = "DELETE FROM lunarlight_wakes WHERE job = ?1 AND due <= ?2 AND EXISTS (SELECT 1 FROM lunarlight_cron WHERE job = ?3 AND ran_to = ?4)";
const WAKE: &str = "INSERT INTO lunarlight_wakes (job, due) SELECT CAST(?1 AS TEXT), CAST(?2 AS BIGINT) WHERE (SELECT COUNT(*) FROM lunarlight_wakes WHERE job = ?3) < ?4 ON CONFLICT (job, due) DO NOTHING";
const THERE: &str = "SELECT job, due FROM lunarlight_wakes WHERE job = ?1 AND due = ?2";
const FORGET: &str = "DELETE FROM lunarlight_wakes WHERE due <= ?1 AND job <> ?2";
const WAKES: &str =
    "SELECT job, CAST(due AS TEXT) FROM lunarlight_wakes WHERE due <= ?1 ORDER BY due, job";
const TAKE: &str = "DELETE FROM lunarlight_wakes WHERE job = ?1 AND due <= ?2";

/// The ledger's answer to a claim, which `moved` the job's row or did not.
fn claim(moved: u64) -> [(&'static str, Answer); 2] {
    [
        (CLAIM, Answer::changed(moved)),
        (SERVED, Answer::changed(0)),
    ]
}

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
        .answering(claim(1))
        .answering([(READ, ledger_of("2026-01-01T00:00:30Z"))])
        .answering(claim(0))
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
        .answering(claim(1))
        .answering([(READ, ledger_of("2026-01-01T00:00:45Z"))])
        .answering([(READ, ledger_of("2026-01-01T00:00:45Z"))])
        .answering(claim(1))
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

#[tokio::test]
async fn a_process_runs_a_wake_where_it_takes_it_out_of_the_ledger() {
    let held = |job: &str, due: i64| vec![Value::from(job), Value::from(due.to_string())];
    let soon = at("2026-01-01T00:00:40Z");
    let read = vec![held("tick", i64::MIN), held("tick", soon.as_millisecond())];
    let down = || StoreError::unavailable("the disk is full");
    let there = Answer::rows(vec![held("tick", soon.as_millisecond())]);
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(WAKE, Answer::changed(1)), (THERE, there)])
        .answering([(WAKES, Answer::rows(read))])
        .answering([(TAKE, Answer::changed(1))])
        .answering([(TAKE, Answer::changed(0))])
        .failing([TAKE], down())
        .failing([WAKE, THERE], down())
        .failing([WAKES], down())
        .answering([(FORGET, Answer::changed(4))])
        .failing([FORGET], down());
    let sql = Arc::new(sql);
    let shared = Shared(Ledger::new(Arc::clone(&sql)));
    assert!(shared.lasts());
    shared.keep("tick", soon).await.unwrap();
    let kept = Kept {
        wakes: vec![("tick".to_owned(), soon)],
        unreadable: 1,
    };
    assert_eq!(shared.kept(soon).await.unwrap(), kept);
    assert_eq!(shared.woken("tick", soon, soon).await, Turn::Run(soon));
    // Another process took it first.
    assert_eq!(shared.woken("tick", soon, soon).await, Turn::Pass);
    let Turn::Broke(line) = shared.woken("tick", soon, soon).await else {
        panic!("a ledger that cannot be written is noted");
    };
    assert!(line.starts_with("the job `tick` did not run: "), "{line}");
    let unkept = shared.keep("tick", soon).await.unwrap_err();
    let said = "the job `tick` is not woken at 2026-01-01T00:00:40Z: ";
    assert!(unkept.starts_with(said), "{unkept}");
    let unread = shared.kept(soon).await.unwrap_err();
    assert!(
        unread.starts_with("no wake another process left is run: "),
        "{unread}"
    );
    let jobs = ["tick".to_owned()];
    assert_eq!(shared.forget(&jobs, soon).await, Ok(4));
    let kept = shared.forget(&jobs, soon).await.unwrap_err();
    assert!(
        kept.starts_with("the wakes of no job are not let go of: "),
        "{kept}"
    );
    sql.finish().unwrap();
}

#[tokio::test]
async fn of_two_processes_one_runs_a_job_woken_for_its_moment_and_runs_it_once() {
    let moment = at("2026-01-01T00:00:40Z");
    let (soon, later) = (at("2026-01-01T00:00:40.005Z"), at("2026-01-01T00:00:41Z"));
    // The one that answered comes first, and then the other.
    for answered_first in [true, false] {
        let sqlite = Arc::new(SqliteSql::in_memory().unwrap());
        let (one, other) = (
            Shared(Ledger::new(Arc::clone(&sqlite))),
            Shared(Ledger::new(sqlite)),
        );
        one.0.lay_out().await.unwrap();
        one.keep("post", moment).await.unwrap();
        // The other knows of the wake too, as it looked within the minute.
        assert_eq!(other.kept(later).await.unwrap().wakes.len(), 1);
        let (first, second) = if answered_first {
            (&one, &other)
        } else {
            (&other, &one)
        };
        let run = first.moment("post", moment, soon).await;
        assert_eq!(run, Turn::Run(moment));
        // Neither its moment nor the wake is the second's to run.
        assert_eq!(second.moment("post", moment, later).await, Turn::Pass);
        assert_eq!(second.woken("post", moment, later).await, Turn::Pass);
    }
}
