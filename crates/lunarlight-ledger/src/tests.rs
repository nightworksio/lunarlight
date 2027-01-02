//! The ledger over SQLite in memory, where what the statements say is what
//! a real database keeps, and over a scripted database for the answers a
//! real one cannot be made to give.

use lunarlight_said::Says as _;
use lunarlight_schedule::Interval;
use lunarlight_store::{Dialect, StoreError};
use lunarlight_store_sqlite::SqliteSql;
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
async fn rows(sqlite: &SqliteSql) -> Vec<(String, i64)> {
    let read = Statement::query(
        "SELECT job, CAST(ran_to AS TEXT) FROM lunarlight_cron ORDER BY job",
        vec![],
    );
    let answers = sqlite.transaction(vec![read]).await.unwrap();
    Answer::first(answers)
        .rows
        .into_iter()
        .map(|row| row_of(row).unwrap())
        .map(|(job, ran_to)| (job, ran_to.unwrap()))
        .collect()
}

/// Runs `text` in a transaction of its own.
async fn run_sql(sqlite: &SqliteSql, text: &str) {
    let statement = Statement::change(text, vec![]);
    sqlite.transaction(vec![statement]).await.unwrap();
}

/// A ledger over SQLite in memory, laid out.
async fn laid_out() -> Ledger<SqliteSql> {
    let ledger = Ledger::new(SqliteSql::in_memory().unwrap());
    assert_eq!(ledger.lay_out().await.unwrap(), 2);
    // Once they are made, they are made.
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
    // One long ago is found by halves, whatever lies between: here a schedule
    // whose instants are bunched, each minute of each Monday, on a Thursday.
    let first = Timestamp::MIN.as_millisecond();
    assert_eq!(due(&when, first, at(605)), Some(at(600)));
    let mondays: When = utc("* * * * 1").unwrap().into();
    let last = "2025-12-29T23:59:00Z".parse().unwrap();
    assert_eq!(due(&mondays, first, at(605)), Some(last));
    let yearly: When = utc("@yearly").unwrap().into();
    assert_eq!(
        due(&yearly, first, at(-1)),
        Some("2025-01-01T00:00:00Z".parse().unwrap())
    );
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

/// The pause before a moment a run left where it was is due again.
const MINUTE: Duration = Duration::from_secs(60);

/// What a caller that reads the ledger and takes the job `post`, of the
/// moment `moment`, at `now` comes to.
async fn posted(ledger: &Ledger<SqliteSql>, moment: Timestamp, now: Timestamp) -> Taken {
    let entries = ledger.read().await.unwrap();
    let taken = ledger.take_moment(&entries, "post", moment, MINUTE, now);
    taken.await.unwrap()
}

#[test]
fn a_moment_that_came_is_due_until_a_run_began_and_again_after_the_pause() {
    let due = |ran_to, now| moment_due(at(45), MINUTE, ran_to, now);
    assert!(!due(None, at(44)), "it has not come");
    assert!(due(None, at(45)));
    // A run before the moment was of another, and one at it or after it of
    // this one.
    assert!(due(Some(ms(44)), at(46)));
    assert!(!due(Some(ms(45)), at(46)));
    assert!(!due(Some(ms(50)), at(109)));
    assert!(due(Some(ms(50)), at(110)));
    // A clock ahead wrote it, and now has not reached it.
    assert!(!due(Some(ms(3_600)), at(110)));
    // With no pause it is due at each instant after the one it ran at.
    let unpaused = |now| moment_due(at(45), Duration::ZERO, Some(ms(50)), now);
    assert!(!unpaused(at(50)));
    assert!(unpaused(at(51)));
    // Nor is a run of now due again at now, whatever the moment is.
    let (now, later) = (at(50), at(50).checked_add(Duration::from_nanos(9)).unwrap());
    assert!(!moment_due(now, Duration::ZERO, Some(ms(50)), later));
}

#[tokio::test]
async fn a_job_of_a_moment_runs_once_it_came_though_the_ledger_did_not_know_it() {
    let ledger = laid_out().await;
    assert_eq!(posted(&ledger, at(45), at(30)).await, Taken::NotDue);
    assert_eq!(rows(&ledger.sql).await.len(), 0);
    assert_eq!(posted(&ledger, at(45), at(50)).await, Taken::Run(at(45)));
    assert_eq!(rows(&ledger.sql).await, [("post".to_owned(), ms(50))]);
    // A process that looks a moment later runs nothing another began.
    assert_eq!(posted(&ledger, at(45), at(51)).await, Taken::NotDue);
    // The next moment the program names is due as it comes.
    assert_eq!(posted(&ledger, at(70), at(70)).await, Taken::Run(at(70)));
    // One the run left where it was is due again once the pause passed.
    assert_eq!(posted(&ledger, at(70), at(129)).await, Taken::NotDue);
    assert_eq!(posted(&ledger, at(70), at(130)).await, Taken::Run(at(70)));
}

#[tokio::test]
async fn of_two_callers_that_find_one_moment_come_one_claims_the_run() {
    let ledger = laid_out().await;
    let (one, other) = (ledger.read().await.unwrap(), ledger.read().await.unwrap());
    let take = |entries, now| ledger.take_moment(entries, "post", at(45), MINUTE, now);
    let (first, second) = (take(&one, at(50)).await, take(&other, at(51)).await);
    assert_eq!(
        (first.unwrap(), second.unwrap()),
        (Taken::Run(at(45)), Taken::Elsewhere)
    );
    assert_eq!(rows(&ledger.sql).await, [("post".to_owned(), ms(50))]);
}

/// The wakes `ledger` holds, each its job and its seconds after [`MIDNIGHT`].
async fn woken(ledger: &Ledger<SqliteSql>) -> Vec<(String, i64)> {
    let wakes = ledger.wakes(Timestamp::MAX).await.unwrap();
    let after = |at: Timestamp| at.as_second().checked_sub(MIDNIGHT).unwrap();
    let rows = wakes.all().map(|(job, at)| (job.to_owned(), after(at)));
    rows.collect()
}

#[tokio::test]
async fn a_wake_is_held_once_for_an_instant_and_read_the_soonest_first() {
    let ledger = laid_out().await;
    for (job, seconds) in [("post", 60), ("post", 30), ("sweep", 30), ("post", 60)] {
        ledger.wake(job, at(seconds)).await.unwrap();
    }
    let named = |job: &str, seconds| (job.to_owned(), seconds);
    let held = [named("post", 30), named("sweep", 30), named("post", 60)];
    assert_eq!(woken(&ledger).await, held);
    let wakes = ledger.wakes(Timestamp::MAX).await.unwrap();
    assert_eq!(wakes.due("post", at(29)), None);
    assert_eq!(wakes.due("post", at(30)), Some(at(30)));
    assert_eq!(wakes.due("post", at(90)), Some(at(60)));
    assert_eq!(wakes.due("report", at(90)), None);
}

#[tokio::test]
async fn a_wake_is_held_for_a_whole_millisecond_no_sooner_than_its_instant() {
    let ledger = laid_out().await;
    let part = at(30).checked_add(Duration::from_nanos(1)).unwrap();
    ledger.wake("post", part).await.unwrap();
    let wakes = ledger.wakes(Timestamp::MAX).await.unwrap();
    let next = at(30).checked_add(Duration::from_millis(1)).unwrap();
    assert_eq!(wakes.all().collect::<Vec<_>>(), [("post", next)]);
    assert_eq!(rounded_up(at(30)), ms(30));
}

#[tokio::test]
async fn of_two_callers_that_find_a_wake_come_one_runs_what_every_wake_by_then_asked() {
    let ledger = laid_out().await;
    for seconds in [30, 40, 60] {
        ledger.wake("post", at(seconds)).await.unwrap();
    }
    ledger.wake("sweep", at(40)).await.unwrap();
    let take = |at_, now| ledger.take_wake("post", at(at_), at(now));
    assert_eq!(take(30, 29).await.unwrap(), Taken::NotDue);
    assert_eq!(woken(&ledger).await.len(), 4);
    assert_eq!(take(40, 40).await.unwrap(), Taken::Run(at(40)));
    assert_eq!(take(30, 41).await.unwrap(), Taken::Elsewhere);
    // One that has not come is left, and another job's are its own.
    let left = [("sweep".to_owned(), 40), ("post".to_owned(), 60)];
    assert_eq!(woken(&ledger).await, left);
    assert!(rows(&ledger.sql).await.is_empty(), "no schedule is read");
}

#[tokio::test]
async fn a_run_its_own_trigger_claims_takes_the_wakes_that_have_come_away() {
    let ledger = laid_out().await;
    ledger.meet(&["sweep"], at(30)).await.unwrap();
    for (job, seconds) in [("sweep", 60), ("sweep", 71), ("post", 45), ("post", 51)] {
        ledger.wake(job, at(seconds)).await.unwrap();
    }
    let run = taken(&ledger, "sweep", &minutely(), at(70)).await;
    assert_eq!(run, Taken::Run(at(60)));
    assert_eq!(posted(&ledger, at(45), at(50)).await, Taken::Run(at(45)));
    let left = [("post".to_owned(), 51), ("sweep".to_owned(), 71)];
    assert_eq!(woken(&ledger).await, left);
}

#[tokio::test]
async fn a_job_woken_for_its_moment_runs_once_though_that_is_part_of_a_millisecond() {
    let ledger = laid_out().await;
    let moment = at(45).checked_add(Duration::from_micros(300)).unwrap();
    ledger.wake("post", moment).await.unwrap();
    let within = at(45).checked_add(Duration::from_micros(600)).unwrap();
    assert_eq!(posted(&ledger, moment, within).await, Taken::NotDue);
    let whole = at(45).checked_add(Duration::from_millis(1)).unwrap();
    let wake = ledger.wakes(whole).await.unwrap().due("post", whole);
    assert_eq!(wake, Some(whole), "due as the moment is");
    assert_eq!(posted(&ledger, moment, whole).await, Taken::Run(moment));
    // Another process that knew of the wake finds it taken.
    let other = ledger.take_wake("post", whole, whole).await.unwrap();
    assert_eq!(other, Taken::Elsewhere);
}

#[tokio::test]
async fn a_run_another_caller_claimed_leaves_the_wakes_that_came_after_it_began() {
    let ledger = laid_out().await;
    ledger.meet(&["sweep"], at(30)).await.unwrap();
    let (one, other) = (ledger.read().await.unwrap(), ledger.read().await.unwrap());
    let when = minutely();
    ledger.take(&one, "sweep", &when, at(70)).await.unwrap();
    // Left once that run began, which may not have seen what it is for.
    ledger.wake("sweep", at(70)).await.unwrap();
    let second = ledger.take(&other, "sweep", &when, at(71)).await.unwrap();
    assert_eq!(second, Taken::Elsewhere);
    assert_eq!(woken(&ledger).await, [("sweep".to_owned(), 70)]);
    let wake = ledger.take_wake("sweep", at(70), at(71)).await.unwrap();
    assert_eq!(wake, Taken::Run(at(70)));
}

#[tokio::test]
async fn a_wake_that_cannot_be_written_read_or_claimed_is_refused_and_still_due() {
    let ledger = laid_out().await;
    ledger.wake("post", at(30)).await.unwrap();
    for when in ["INSERT", "DELETE"] {
        let refuse = format!(
            "CREATE TRIGGER refused BEFORE {when} ON lunarlight_wakes BEGIN SELECT RAISE(ABORT, 'refused'); END"
        );
        run_sql(&ledger.sql, &refuse).await;
        let refused = match when {
            "INSERT" => ledger.wake("post", at(40)).await.unwrap_err(),
            _ => ledger.take_wake("post", at(30), at(30)).await.unwrap_err(),
        };
        assert!(matches!(refused, LedgerError::Store(_)), "{when}");
        run_sql(&ledger.sql, "DROP TRIGGER refused").await;
    }
    assert_eq!(woken(&ledger).await, [("post".to_owned(), 30)]);
    run_sql(&ledger.sql, "DROP TABLE lunarlight_wakes").await;
    let unread = ledger.wakes(at(30)).await;
    assert!(matches!(unread, Err(LedgerError::Store(_))));
}

/// What walks every instant there is between the two, which [`due`] does not.
#[test]
fn the_last_instant_found_by_halves_is_the_last_there_is() {
    for cron in ["* * * * *", "*/7 * * * *", "0 3 * * *", "1,2,50 4 * * 1,4"] {
        let when: When = utc(cron).unwrap().into();
        for (from, now) in [(0, 86_400 * 8), (30, 40_000), (59, 61), (7_000, 90_061)] {
            let walked = when
                .fires(at(from))
                .take_while(|fire| *fire <= at(now))
                .last();
            assert_eq!(
                due(&when, ms(from), at(now)),
                walked,
                "{cron}, {from} to {now}"
            );
        }
    }
}

#[tokio::test]
async fn a_job_has_so_many_wakes_and_one_more_is_refused_and_another_s_is_not() {
    let ledger = laid_out().await;
    for instant in 0..MOST_WAKES {
        ledger.wake("post", at(instant)).await.unwrap();
    }
    let full = ledger.wake("post", at(MOST_WAKES)).await.unwrap_err();
    assert!(matches!(full, LedgerError::Full));
    assert_eq!(full.kind(), "full");
    assert_eq!(full.to_string(), full.sentence().to_string());
    assert_eq!(full.said().id(), "ledger.error.full");
    assert!(full.source().is_none());
    // One it has is held, and so is one of another job.
    ledger.wake("post", at(0)).await.unwrap();
    ledger.wake("sweep", at(MOST_WAKES)).await.unwrap();
    // A run takes those that have come, which leaves room.
    let run = ledger.take_wake("post", at(0), at(0)).await.unwrap();
    assert_eq!(run, Taken::Run(at(0)));
    ledger.wake("post", at(MOST_WAKES)).await.unwrap();
}

#[tokio::test]
async fn the_wakes_of_a_job_no_program_has_are_forgotten_a_day_after_they_came() {
    let ledger = laid_out().await;
    for (job, instant) in [("gone", 0), ("gone", 60), ("post", 0)] {
        ledger.wake(job, at(instant)).await.unwrap();
    }
    assert_eq!(ledger.forget(&["post"], at(86_399)).await.unwrap(), 0);
    assert_eq!(ledger.forget(&["post"], at(86_400)).await.unwrap(), 1);
    let left = [("post".to_owned(), 0), ("gone".to_owned(), 60)];
    assert_eq!(woken(&ledger).await, left);
    assert_eq!(ledger.forget(&[], at(200_000)).await.unwrap(), 2);
    run_sql(&ledger.sql, "DROP TABLE lunarlight_wakes").await;
    let refused = ledger.forget(&[], at(0)).await;
    assert!(matches!(refused, Err(LedgerError::Store(_))));
}

#[tokio::test]
async fn a_wake_at_either_end_of_time_is_read_back_and_holds_back_no_other() {
    let ledger = laid_out().await;
    for instant in [Timestamp::MAX, Timestamp::MIN, at(30)] {
        ledger.wake("post", instant).await.unwrap();
    }
    // The last part of a millisecond there is has no whole one after it.
    let last = Timestamp::from_millisecond(Timestamp::MAX.as_millisecond()).unwrap();
    assert!(last < Timestamp::MAX);
    let wakes = ledger.wakes(Timestamp::MAX).await.unwrap();
    let held: Vec<(&str, Timestamp)> = wakes.all().collect();
    assert_eq!(
        held,
        [("post", Timestamp::MIN), ("post", at(30)), ("post", last)]
    );
    assert_eq!(wakes.unreadable(), 0);
    let run = ledger.take_wake("post", at(30), at(31)).await.unwrap();
    assert_eq!(run, Taken::Run(at(30)));
    let left = ledger.wakes(Timestamp::MAX).await.unwrap();
    assert_eq!(left.all().collect::<Vec<_>>(), [("post", last)]);
}

#[tokio::test]
async fn the_wakes_read_are_those_due_by_the_instant_asked_for() {
    let ledger = laid_out().await;
    for instant in [at(30), at(31), Timestamp::MAX] {
        ledger.wake("post", instant).await.unwrap();
    }
    let wakes = ledger.wakes(at(30)).await.unwrap();
    assert_eq!(wakes.all().collect::<Vec<_>>(), [("post", at(30))]);
}

/// A millisecond a second before the first a [`Timestamp`] holds.
fn before_time() -> i64 {
    Timestamp::MIN.as_millisecond().checked_sub(1_000).unwrap()
}

#[tokio::test]
async fn a_wake_the_ledger_does_not_write_is_passed_over_and_counted() {
    let ledger = laid_out().await;
    ledger.wake("post", at(30)).await.unwrap();
    let unwritten = [
        format!("('post', {})", before_time()),
        "('post', 1.5)".to_owned(),
        "(x'00', 1)".to_owned(),
    ];
    for row in unwritten {
        let text = format!("INSERT INTO lunarlight_wakes (job, due) VALUES {row}");
        run_sql(&ledger.sql, &text).await;
    }
    ledger.wake("sweep", at(40)).await.unwrap();
    let wakes = ledger.wakes(at(50)).await.unwrap();
    let held: Vec<(&str, Timestamp)> = wakes.all().collect();
    assert_eq!(held, [("post", at(30)), ("sweep", at(40))]);
    assert_eq!(wakes.unreadable(), 3);
}

#[tokio::test]
async fn a_row_of_no_instant_is_refused_for_its_own_job_and_holds_back_no_other() {
    let ledger = laid_out().await;
    ledger.meet(&["export"], at(30)).await.unwrap();
    for row in [
        "('sweep', 'soon')",
        "('post', 1.5)",
        "(x'00', 1)",
        "(x'01', 1)",
    ] {
        let text = format!("INSERT INTO lunarlight_cron (job, ran_to) VALUES {row}");
        run_sql(&ledger.sql, &text).await;
    }
    let entries = ledger.read().await.unwrap();
    assert_eq!(entries.unreadable(), 2);
    assert_eq!(entries.ran_to("sweep"), None);
    let when = minutely();
    let refused = ledger.take(&entries, "sweep", &when, at(70)).await;
    let refused = refused.unwrap_err();
    assert!(matches!(refused, LedgerError::Row));
    assert_eq!(refused.kind(), "row");
    let said = "the table of the scheduled jobs holds a row of no job";
    assert_eq!(refused.to_string(), said);
    assert_eq!(refused.said().id(), "ledger.error.row");
    assert!(refused.source().is_none());
    let refused = ledger.take_moment(&entries, "post", at(45), MINUTE, at(50));
    assert!(matches!(refused.await, Err(LedgerError::Row)));
    let run = ledger.take(&entries, "export", &when, at(70)).await;
    assert_eq!(run.unwrap(), Taken::Run(at(60)));
}

/// The instant is asked for as text, so a store that answers one otherwise is
/// not read as it: a row of that job alone, which it refuses for itself.
#[test]
fn an_instant_is_read_as_text_and_as_nothing_else() {
    let row = |at| row_of(vec![Value::Text("sweep".to_owned()), at]);
    let job = |at| Some(("sweep".to_owned(), at));
    assert_eq!(row(Value::Text("7".to_owned())), job(Some(7)));
    for other in [Value::Integer(7), Value::Null, Value::Bytes(vec![b'7'])] {
        assert_eq!(row(other), job(None));
    }
    assert_eq!(row_of(vec![Value::Integer(7), Value::Integer(7)]), None);
}

#[tokio::test]
async fn a_schedule_read_up_to_no_instant_there_is_is_met_and_runs_from_its_next() {
    let when = minutely();
    for ran_to in [NEVER, before_time(), i64::MAX] {
        let ledger = laid_out().await;
        ledger.write_in(&["sweep"], ran_to).await.unwrap();
        let (one, other) = (ledger.read().await.unwrap(), ledger.read().await.unwrap());
        ledger.wake("sweep", at(20)).await.unwrap();
        let met = ledger.take(&one, "sweep", &when, at(30)).await.unwrap();
        assert_eq!(met, Taken::Met, "{ran_to}");
        // It began no run, so what the job is woken for is still due.
        let left = [("sweep".to_owned(), 20)];
        assert_eq!(woken(&ledger).await, left, "{ran_to}");
        let second = ledger.take(&other, "sweep", &when, at(31)).await.unwrap();
        assert_eq!(second, Taken::Elsewhere, "{ran_to}");
        let run = taken(&ledger, "sweep", &when, at(70)).await;
        assert_eq!(run, Taken::Run(at(60)), "{ran_to}");
    }
}

#[tokio::test]
async fn a_moment_last_run_at_no_instant_there_is_runs_once_it_came() {
    for ran_to in [before_time(), i64::MAX] {
        assert!(!moment_due(at(45), MINUTE, Some(ran_to), at(44)));
        assert!(moment_due(at(45), MINUTE, Some(ran_to), at(45)));
        let ledger = laid_out().await;
        ledger.write_in(&["post"], ran_to).await.unwrap();
        assert_eq!(posted(&ledger, at(45), at(50)).await, Taken::Run(at(45)));
        assert_eq!(posted(&ledger, at(45), at(51)).await, Taken::NotDue);
    }
    // A moment at either end of time is due as any other is.
    assert!(moment_due(Timestamp::MIN, MINUTE, None, at(0)));
    assert!(!moment_due(Timestamp::MAX, MINUTE, None, at(0)));
}

#[tokio::test]
async fn a_table_that_cannot_be_read_is_refused_with_its_fault() {
    let ledger = laid_out().await;
    run_sql(&ledger.sql, "DROP TABLE lunarlight_cron").await;
    let refused = ledger.read().await.unwrap_err();
    assert!(matches!(refused, LedgerError::Store(_)));
    assert_eq!(refused.kind(), "store");
    let said = "the table of the scheduled jobs could not be read or written";
    assert_eq!(refused.sentence().to_string(), said);
    assert!(refused.to_string().starts_with(&format!("{said}: ")));
    // The database's own words are in the log alone.
    assert!(refused.to_string().contains("no such table"));
    let json = refused.said().json();
    assert!(json.contains("ledger.error.store"), "{json}");
    assert!(!json.contains("no such table"), "{json}");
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
async fn a_moment_whose_row_cannot_be_written_is_refused_and_its_run_is_not_claimed() {
    let ledger = laid_out().await;
    for when in ["INSERT", "UPDATE"] {
        let refuse = format!(
            "CREATE TRIGGER refused BEFORE {when} ON lunarlight_cron BEGIN SELECT RAISE(ABORT, 'refused'); END"
        );
        run_sql(&ledger.sql, &refuse).await;
        let entries = ledger.read().await.unwrap();
        let refused = ledger.take_moment(&entries, "post", at(45), MINUTE, at(50));
        assert!(
            matches!(refused.await, Err(LedgerError::Store(_))),
            "{when}"
        );
        run_sql(&ledger.sql, "DROP TRIGGER refused").await;
    }
    // The row is there, of a job that never ran, so the run is still due.
    assert_eq!(rows(&ledger.sql).await, [("post".to_owned(), NEVER)]);
    assert_eq!(posted(&ledger, at(45), at(50)).await, Taken::Run(at(45)));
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
    assert_eq!(refused.sentence().to_string(), said);
    assert!(refused.to_string().starts_with(&format!("{said}: ")));
    // The database's own words are in the log alone.
    let json = refused.said().json();
    assert!(json.contains("ledger.error.layout"), "{json}");
    assert!(!json.contains("no answer"), "{json}");
    assert!(refused.source().is_some());
    sql.finish().unwrap();
}

#[tokio::test]
async fn the_statements_bind_each_value_where_the_dialect_says() {
    const MET: &str =
        "INSERT INTO lunarlight_cron (job, ran_to) VALUES ($1, $2) ON CONFLICT (job) DO NOTHING";
    const CLAIM: &str = "UPDATE lunarlight_cron SET ran_to = $1 WHERE job = $2 AND ran_to = $3";
    const SERVED: &str = "DELETE FROM lunarlight_wakes WHERE job = $1 AND due <= $2 AND EXISTS (SELECT 1 FROM lunarlight_cron WHERE job = $3 AND ran_to = $4)";
    const WOKEN: &str = "INSERT INTO lunarlight_wakes (job, due) SELECT CAST($1 AS TEXT), CAST($2 AS BIGINT) WHERE (SELECT COUNT(*) FROM lunarlight_wakes WHERE job = $3) < $4 ON CONFLICT (job, due) DO NOTHING";
    const THERE: &str = "SELECT job, due FROM lunarlight_wakes WHERE job = $1 AND due = $2";
    const FORGOTTEN: &str =
        "DELETE FROM lunarlight_wakes WHERE due <= $1 AND job <> $2 AND job <> $3";
    const TAKEN: &str = "DELETE FROM lunarlight_wakes WHERE job = $1 AND due <= $2";
    let held = Answer::rows(vec![vec![Value::from("sweep"), Value::from(ms(80))]]);
    let sql = ScriptedSql::new(Dialect::Postgres)
        .answering([(MET, Answer::changed(1))])
        .answering([(CLAIM, Answer::changed(1)), (SERVED, Answer::changed(0))])
        .answering([(WOKEN, Answer::changed(1)), (THERE, held)])
        .answering([(FORGOTTEN, Answer::changed(3))])
        .answering([(TAKEN, Answer::changed(1))]);
    let ledger = Ledger::new(&sql);
    let when = minutely();
    let met = ledger
        .take(&Entries::default(), "sweep", &when, at(30))
        .await;
    assert_eq!(met.unwrap(), Taken::Met);
    let entries = Entries {
        rows: vec![("sweep".to_owned(), Some(ms(30)))],
        unreadable: 0,
    };
    let run = ledger.take(&entries, "sweep", &when, at(70)).await;
    assert_eq!(run.unwrap(), Taken::Run(at(60)));
    ledger.wake("sweep", at(80)).await.unwrap();
    let forgotten = ledger.forget(&["sweep", "post"], at(86_400)).await;
    assert_eq!(forgotten.unwrap(), 3);
    let woken = ledger.take_wake("sweep", at(80), at(90)).await;
    assert_eq!(woken.unwrap(), Taken::Run(at(80)));
    sql.finish().unwrap();
    let sent = sql.sent();
    let values: Vec<Vec<Value>> = sent
        .iter()
        .flatten()
        .map(|statement| statement.params.clone())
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
            vec![
                Value::from("sweep"),
                Value::from(ms(70)),
                Value::from("sweep"),
                Value::from(ms(70))
            ],
            vec![
                Value::from("sweep"),
                Value::from(ms(80)),
                Value::from("sweep"),
                Value::from(MOST_WAKES)
            ],
            vec![Value::from("sweep"), Value::from(ms(80))],
            vec![
                Value::from(ms(0)),
                Value::from("sweep"),
                Value::from("post")
            ],
            vec![Value::from("sweep"), Value::from(ms(90))],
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
