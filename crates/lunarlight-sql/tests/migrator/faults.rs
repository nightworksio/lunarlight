//! Runs over a database or a lease store that fails or is raced: a record
//! that cannot be made, read or written, a lease taken over or lost in a
//! race, a migration recorded by another runner first or kept with its
//! answer lost, and one whose record cannot be read after it failed.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use lunarlight_sql::Dialect;
use lunarlight_store::{Answer, Kv, Pair, Stamped, Statement, Value, Versionstamp};

use super::*;

/// A database that fails each transaction one of whose statements
/// holds `on`, and runs the others on SQLite.
struct Failing<'a> {
    sqlite: &'a SqliteSql,
    on: &'static str,
}

impl Sql for Failing<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let fails = statements
            .iter()
            .any(|statement| statement.sql.contains(self.on));
        let sqlite = self.sqlite;
        async move {
            if fails {
                return Err(StoreError::unavailable("the connection broke"));
            }
            sqlite.transaction(statements).await
        }
    }
}

#[tokio::test]
async fn a_record_that_cannot_be_made_read_or_written_stops_the_run() {
    let away = StoreError::unavailable("the connection broke");
    for (on, ddl, kind) in [
        (
            "CREATE TABLE IF NOT EXISTS lunarlight_sql_migrations",
            Ddl::Transactional,
            "layout",
        ),
        ("SELECT version, name", Ddl::Transactional, "unreached"),
        (
            "INSERT INTO lunarlight_sql_migrations",
            Ddl::Kept,
            "unreached",
        ),
        (
            "INSERT INTO lunarlight_sql_migrations",
            Ddl::Transactional,
            "failed",
        ),
    ] {
        let (sqlite, timer) = (database().await, Passing::default());
        let failing = Failing {
            sqlite: &sqlite,
            on,
        };
        let runner = migrator(&failing, &sqlite, &timer, "web-1").ddl(ddl);
        let refused = runner.run(&list(&[NOTES])).await.unwrap_err();
        assert_eq!(refused.kind(), kind, "{on}: {refused:?}");
        assert_eq!(tables(&sqlite).await, Vec::<String>::new(), "{on}");
        assert!(free(&sqlite, &timer).await, "{on}: the lease was let go");
    }
    let (sqlite, timer) = (database().await, Passing::default());
    let runner = migrator(&sqlite, &sqlite, &timer, "web-1").ddl(Ddl::Kept);
    runner.run(&list(&[NOTES, BROKEN])).await.unwrap_err();
    let failing = Failing {
        sqlite: &sqlite,
        on: "UPDATE lunarlight_sql_migrations",
    };
    let repairer = migrator(&failing, &sqlite, &timer, "web-1");
    assert_eq!(
        repairer
            .repair(&list(&[NOTES, TAGS]), 2, Repair::Done)
            .await,
        Err(MigrationError::Unreached {
            error: away.clone(),
            ran: Box::default()
        })
    );
    let failing = Failing {
        sqlite: &sqlite,
        on: "CREATE TABLE IF NOT EXISTS lunarlight_sql_migrations",
    };
    // The table is made, so the layout is not asked for again.
    let repairer = migrator(&failing, &sqlite, &timer, "web-1");
    assert_eq!(
        repairer
            .repair(&list(&[NOTES, TAGS]), 2, Repair::Undone)
            .await,
        Ok(true)
    );
    let (fresh, timer) = (database().await, Passing::default());
    let failing = Failing {
        sqlite: &fresh,
        on: "CREATE TABLE IF NOT EXISTS lunarlight_sql_migrations",
    };
    let repairer = migrator(&failing, &fresh, &timer, "web-1");
    assert_eq!(
        repairer
            .repair(&list(&[NOTES]), 1, Repair::Undone)
            .await
            .map_err(|error| error.kind()),
        Err("layout")
    );
    assert!(free(&fresh, &timer).await);
}

/// A database whose first migration's transaction is followed by
/// another runner taking the lease over, as one does where the runner
/// held it past its lifetime.
struct Meddling<'a> {
    sqlite: &'a SqliteSql,
    timer: &'a Passing,
    meddled: AtomicBool,
}

impl Sql for Meddling<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let migrates = statements.iter().any(|statement| {
            statement
                .sql
                .starts_with("INSERT INTO lunarlight_sql_migrations")
        });
        async move {
            let answers = self.sqlite.transaction(statements).await;
            if migrates && !self.meddled.swap(true, Ordering::SeqCst) {
                self.timer.clock.advance(LIFETIME);
                let leases = leases(self.sqlite, self.timer);
                let taken = leases.lease("app").take("thief").await.unwrap();
                assert!(matches!(taken, Taken::Held(_)), "{taken:?}");
            }
            answers
        }
    }
}

#[tokio::test]
async fn a_runner_whose_lease_was_taken_over_stops() {
    let (sqlite, timer) = (database().await, Passing::default());
    let meddling = Meddling {
        sqlite: &sqlite,
        timer: &timer,
        meddled: AtomicBool::new(false),
    };
    let runner = migrator(&meddling, &sqlite, &timer, "web-1");
    assert_eq!(
        runner.run(&list(&[NOTES, TAGS])).await,
        Err(MigrationError::LeaseLost {
            ran: applied(&[(1, "notes")]).into()
        })
    );
    assert_eq!(recorded(&sqlite).await, [(1, "done".to_owned())]);
    assert_eq!(tables(&sqlite).await, ["notes"]);
    // The thief's lease was not let go by the runner that lost it.
    let leases = leases(&sqlite, &timer);
    let busy = leases.lease("app").take("another").await.unwrap();
    assert!(
        matches!(&busy, Taken::Busy { holder, .. } if holder == "thief"),
        "{busy:?}"
    );
}

/// A store of leases over the table, which lets `web-1` take the lease
/// between a runner's first read and its write where it is told to
/// race, and fails the write it is told to, counted from 1.
struct Contested<'a> {
    sqlite: &'a SqliteSql,
    kv: SqlKv<&'a SqliteSql>,
    timer: &'a Passing,
    race: AtomicBool,
    failing: Option<usize>,
    writes: AtomicUsize,
}

impl<'a> Contested<'a> {
    fn new(sqlite: &'a SqliteSql, timer: &'a Passing, race: bool, failing: Option<usize>) -> Self {
        Self {
            sqlite,
            kv: SqlKv::new(sqlite, LEASES),
            timer,
            race: AtomicBool::new(race),
            failing,
            writes: AtomicUsize::new(0),
        }
    }
}

impl Kv for Contested<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let found = self.kv.get(key).await;
        if self.race.swap(false, Ordering::SeqCst) {
            let leases = leases(self.sqlite, self.timer);
            let taken = leases.lease("app").take("web-1").await.unwrap();
            assert!(matches!(taken, Taken::Held(_)), "{taken:?}");
        }
        found
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        let write = self.writes.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        let fails = self.failing == Some(write);
        async move {
            if fails {
                return Err(StoreError::unavailable("the connection broke"));
            }
            self.kv.set_if(key, value, expected).await
        }
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.kv.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.kv.list(prefix)
    }
}

#[tokio::test]
async fn a_runner_that_loses_the_race_for_the_lease_waits_for_it() {
    let (sqlite, timer) = (database().await, Passing::default());
    let contested = Contested::new(&sqlite, &timer, true, None);
    let leases = Leases::new(
        &contested,
        &timer.clock,
        vec!["migrations".to_owned()],
        LIFETIME,
    )
    .unwrap();
    let runner = Migrator::new(&sqlite, leases, &timer, "web-2").patience(Duration::from_secs(4));
    assert_eq!(
        runner.run(&list(&[NOTES])).await,
        Err(MigrationError::Busy {
            holder: Some("web-1".to_owned())
        })
    );
    let two = Duration::from_secs(2);
    assert_eq!(timer.waits(), [two, two]);
    // One that loses the race and does not wait has seen nobody hold it.
    let (sqlite, timer) = (database().await, Passing::default());
    let contested = Contested::new(&sqlite, &timer, true, None);
    let leases = Leases::new(
        &contested,
        &timer.clock,
        vec!["migrations".to_owned()],
        LIFETIME,
    )
    .unwrap();
    let hasty = Migrator::new(&sqlite, leases, &timer, "web-2").patience(Duration::ZERO);
    assert_eq!(
        hasty.run(&list(&[NOTES])).await,
        Err(MigrationError::Busy { holder: None })
    );
}

#[tokio::test]
async fn a_lease_that_cannot_be_renewed_stops_the_run_and_is_let_go() {
    let (sqlite, timer) = (database().await, Passing::default());
    // The first write takes the lease, and the second renews it.
    let contested = Contested::new(&sqlite, &timer, false, Some(2));
    let leases = Leases::new(
        &contested,
        &timer.clock,
        vec!["migrations".to_owned()],
        LIFETIME,
    )
    .unwrap();
    let runner = Migrator::new(&sqlite, leases, &timer, "web-1");
    assert_eq!(
        runner.run(&list(&[NOTES])).await,
        Err(MigrationError::Unreached {
            error: StoreError::unavailable("the connection broke"),
            ran: Box::default()
        })
    );
    assert_eq!(tables(&sqlite).await, Vec::<String>::new());
    assert!(free(&sqlite, &timer).await, "the lease was let go");
    // The third renews it again, after the first migration ran, which the
    // error names and the record keeps.
    let (sqlite, timer) = (database().await, Passing::default());
    let contested = Contested::new(&sqlite, &timer, false, Some(3));
    let leases = Leases::new(
        &contested,
        &timer.clock,
        vec!["migrations".to_owned()],
        LIFETIME,
    )
    .unwrap();
    let runner = Migrator::new(&sqlite, leases, &timer, "web-1");
    assert_eq!(
        runner.run(&list(&[NOTES, TAGS])).await,
        Err(MigrationError::Unreached {
            error: StoreError::unavailable("the connection broke"),
            ran: applied(&[(1, "notes")]).into()
        })
    );
    assert_eq!(tables(&sqlite).await, ["notes"]);
    assert!(free(&sqlite, &timer).await, "the lease was let go");
}

/// A database on which another runner runs the first transaction that
/// records a migration just before this one does: as this one would, or,
/// `finishing`, recording it done, as a runner that ran it in one
/// transaction does.
struct Beaten<'a> {
    sqlite: &'a SqliteSql,
    raced: AtomicBool,
    finishing: bool,
}

impl Sql for Beaten<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let records = statements.first().is_some_and(|statement| {
            statement
                .sql
                .starts_with("INSERT INTO lunarlight_sql_migrations")
        });
        async move {
            if records && !self.raced.swap(true, Ordering::SeqCst) {
                let mut theirs = statements.clone();
                for param in theirs
                    .iter_mut()
                    .flat_map(|statement| &mut statement.params)
                {
                    if self.finishing && *param == Value::Text("started".to_owned()) {
                        *param = Value::Text("done".to_owned());
                    }
                }
                self.sqlite.transaction(theirs).await.unwrap();
            }
            self.sqlite.transaction(statements).await
        }
    }
}

#[tokio::test]
async fn a_migration_recorded_by_another_runner_first_is_read_from_its_record() {
    let unfinished = Err(MigrationError::Unfinished {
        version: 1,
        name: "notes".to_owned(),
        ran: Box::default(),
    });
    let done = Ok(Migrated::new(applied(&[(1, "notes"), (2, "tags")]), 0));
    // Done as it is written is done while this run holds the lease, and
    // the run goes on; begun is not known to have run, and stops it.
    let cases = [
        (
            Ddl::Transactional,
            vec![(1, "done"), (2, "done")],
            done,
            vec!["notes", "tags"],
        ),
        (Ddl::Kept, vec![(1, "started")], unfinished, Vec::new()),
    ];
    for (ddl, states, answer, made) in cases {
        let (sqlite, timer) = (database().await, Passing::default());
        let beaten = Beaten {
            sqlite: &sqlite,
            raced: AtomicBool::new(false),
            finishing: false,
        };
        let runner = migrator(&beaten, &sqlite, &timer, "web-1").ddl(ddl);
        assert_eq!(runner.run(&list(&[NOTES, TAGS])).await, answer, "{ddl:?}");
        let states: Vec<(i64, String)> = states
            .into_iter()
            .map(|(version, state)| (version, state.to_owned()))
            .collect();
        assert_eq!(recorded(&sqlite).await, states, "{ddl:?}");
        assert_eq!(tables(&sqlite).await, made, "{ddl:?}");
    }
    // Where DDL is kept and the other runner finished it first, it is done
    // and did not run here, and the run goes on.
    let (sqlite, timer) = (database().await, Passing::default());
    let beaten = Beaten {
        sqlite: &sqlite,
        raced: AtomicBool::new(false),
        finishing: true,
    };
    let runner = migrator(&beaten, &sqlite, &timer, "web-1").ddl(Ddl::Kept);
    let done = Ok(Migrated::new(applied(&[(2, "tags")]), 0));
    assert_eq!(runner.run(&list(&[NOTES, TAGS])).await, done);
    let both = [(1, "done".to_owned()), (2, "done".to_owned())];
    assert_eq!(recorded(&sqlite).await, both);
}

/// A database whose transactions that record a migration are kept and
/// answered as failed, as where a connection breaks after a commit.
struct Unanswered<'a> {
    sqlite: &'a SqliteSql,
}

impl Sql for Unanswered<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let records = statements.first().is_some_and(|statement| {
            statement
                .sql
                .starts_with("INSERT INTO lunarlight_sql_migrations")
        });
        async move {
            let answer = self.sqlite.transaction(statements).await;
            if records {
                return Err(StoreError::unavailable("the connection broke"));
            }
            answer
        }
    }
}

#[tokio::test]
async fn a_migration_kept_whose_answer_was_lost_is_read_from_its_record() {
    // In one transaction, it is done and ran here.
    let (sqlite, timer) = (database().await, Passing::default());
    let unanswered = Unanswered { sqlite: &sqlite };
    let runner = migrator(&unanswered, &sqlite, &timer, "web-1");
    assert_eq!(
        runner.run(&list(&[NOTES, TAGS])).await,
        Ok(Migrated::new(applied(&[(1, "notes"), (2, "tags")]), 0))
    );
    assert_eq!(tables(&sqlite).await, ["notes", "tags"]);
    // Where DDL is kept, its statements never ran, and it waits to be
    // repaired as begun; nothing after it runs.
    let (sqlite, timer) = (database().await, Passing::default());
    let unanswered = Unanswered { sqlite: &sqlite };
    let runner = migrator(&unanswered, &sqlite, &timer, "web-1").ddl(Ddl::Kept);
    assert_eq!(
        runner.run(&list(&[NOTES, TAGS])).await,
        Err(MigrationError::Unfinished {
            version: 1,
            name: "notes".to_owned(),
            ran: Box::default(),
        })
    );
    assert_eq!(recorded(&sqlite).await, [(1, "started".to_owned())]);
    assert_eq!(tables(&sqlite).await, Vec::<String>::new());
    assert!(free(&sqlite, &timer).await, "the lease was let go");
}

/// A database in which somebody does `repaired` to the migration that was
/// begun before its statements run, as where its runner's lease lapsed.
struct Repaired<'a> {
    sqlite: &'a SqliteSql,
    repaired: &'static str,
}

impl Sql for Repaired<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let finishes = statements
            .last()
            .is_some_and(|last| last.sql.starts_with("UPDATE lunarlight_sql_migrations"));
        async move {
            if finishes {
                let repaired = Statement::change(self.repaired, Vec::new());
                self.sqlite.transaction(vec![repaired]).await.unwrap();
            }
            self.sqlite.transaction(statements).await
        }
    }
}

#[tokio::test]
async fn a_migration_repaired_while_it_ran_is_what_its_record_says() {
    let (version, name) = (1, "notes".to_owned());
    let moved = MigrationError::Moved {
        version,
        name: name.clone(),
        ran: Box::default(),
    };
    let changed = MigrationError::Changed {
        version,
        name,
        ran: Box::default(),
    };
    let cases = [
        // Let go of as undone, nothing says that it ran.
        ("DELETE FROM lunarlight_sql_migrations", Err(moved), vec![]),
        // Recorded as done as it is written, it ran.
        (
            "UPDATE lunarlight_sql_migrations SET state = 'done'",
            Ok(Migrated::new(applied(&[(1, "notes")]), 0)),
            vec![(1, "done".to_owned())],
        ),
        // Recorded as done as another text, it was changed.
        (
            "UPDATE lunarlight_sql_migrations SET state = 'done', checksum = 'x'",
            Err(changed),
            vec![(1, "done".to_owned())],
        ),
    ];
    for (repaired, answer, states) in cases {
        let (sqlite, timer) = (database().await, Passing::default());
        let sql = Repaired {
            sqlite: &sqlite,
            repaired,
        };
        let runner = migrator(&sql, &sqlite, &timer, "web-1").ddl(Ddl::Kept);
        assert_eq!(runner.run(&list(&[NOTES])).await, answer, "{repaired}");
        assert_eq!(recorded(&sqlite).await, states, "{repaired}");
        assert_eq!(tables(&sqlite).await, ["notes"], "{repaired}");
        assert!(free(&sqlite, &timer).await, "the lease was let go");
    }
}

/// What a database whose connection broke answers after.
#[derive(Debug, Clone, Copy)]
enum After {
    /// Nothing: every transaction fails.
    Gone,
    /// Rows of one column, which are no record of a migration.
    Garbled,
}

/// A database whose first transaction that records a migration ends with
/// its connection broken, the transaction kept where `keeps` says, and
/// that answers as `after` says from then on.
struct Broken<'a> {
    sqlite: &'a SqliteSql,
    keeps: bool,
    after: After,
    severed: AtomicBool,
}

impl<'a> Broken<'a> {
    fn new(sqlite: &'a SqliteSql, keeps: bool, after: After) -> Self {
        Self {
            sqlite,
            keeps,
            after,
            severed: AtomicBool::new(false),
        }
    }
}

impl Sql for Broken<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let records = statements.first().is_some_and(|statement| {
            statement
                .sql
                .starts_with("INSERT INTO lunarlight_sql_migrations")
        });
        async move {
            if self.severed.load(Ordering::SeqCst) {
                return match self.after {
                    After::Gone => Err(StoreError::unavailable("the connection is gone")),
                    After::Garbled => Ok(vec![Answer::rows(vec![vec![Value::Integer(1)]])]),
                };
            }
            if !records {
                return self.sqlite.transaction(statements).await;
            }
            self.severed.store(true, Ordering::SeqCst);
            if self.keeps {
                self.sqlite.transaction(statements).await.unwrap();
            }
            Err(StoreError::unavailable("the connection broke"))
        }
    }
}

#[tokio::test]
async fn a_migration_whose_record_cannot_be_read_after_it_failed_is_not_said_to_be_undone() {
    let broke = StoreError::unavailable("the connection broke");
    let gone = StoreError::unavailable("the connection is gone");
    for keeps in [true, false] {
        let (sqlite, timer) = (database().await, Passing::default());
        let broken = Broken::new(&sqlite, keeps, After::Gone);
        let runner = migrator(&broken, &sqlite, &timer, "web-1");
        let failed = runner.run(&list(&[NOTES, TAGS])).await;
        assert_eq!(
            failed,
            Err(MigrationError::Failed {
                version: 1,
                name: "notes".to_owned(),
                kept: Kept::Unknown(Box::new(gone.clone())),
                error: Box::new(broke.clone()),
                ran: Box::default(),
            }),
            "kept: {keeps}"
        );
        assert_eq!(
            failed.err().map(|error| error.to_string()),
            Some(format!(
                "migration 1, \"notes\", failed: {broke}; whether it was kept is not known, as the record of the migrations could not be read after: {gone}"
            )),
            "kept: {keeps}"
        );
        assert!(
            free(&sqlite, &timer).await,
            "kept: {keeps}: the lease was let go"
        );
        // Read again over a connection that answers, the record tells
        // which it was: done and not run again, or not there and run.
        let again = migrator(&sqlite, &sqlite, &timer, "web-2");
        let ran = if keeps {
            applied(&[(2, "tags")])
        } else {
            applied(&[(1, "notes"), (2, "tags")])
        };
        assert_eq!(
            again.run(&list(&[NOTES, TAGS])).await,
            Ok(Migrated::new(ran, 0)),
            "kept: {keeps}"
        );
        assert_eq!(tables(&sqlite).await, ["notes", "tags"], "kept: {keeps}");
    }
}

#[tokio::test]
async fn a_record_read_after_a_failure_as_no_record_is_said_to_be_one() {
    let (sqlite, timer) = (database().await, Passing::default());
    let broken = Broken::new(&sqlite, false, After::Garbled);
    let runner = migrator(&broken, &sqlite, &timer, "web-1");
    assert_eq!(
        runner.run(&list(&[NOTES])).await,
        Err(MigrationError::Foreign {
            ran: Box::default()
        })
    );
    assert!(free(&sqlite, &timer).await, "the lease was let go");
}

#[tokio::test]
async fn a_row_begun_whose_record_cannot_be_read_after_is_unreached_by_its_write() {
    for keeps in [true, false] {
        let (sqlite, timer) = (database().await, Passing::default());
        let broken = Broken::new(&sqlite, keeps, After::Gone);
        let runner = migrator(&broken, &sqlite, &timer, "web-1").ddl(Ddl::Kept);
        assert_eq!(
            runner.run(&list(&[NOTES])).await,
            Err(MigrationError::Unreached {
                error: StoreError::unavailable("the connection broke"),
                ran: Box::default(),
            }),
            "kept: {keeps}"
        );
        let begun = if keeps {
            vec![(1, "started".to_owned())]
        } else {
            Vec::new()
        };
        assert_eq!(recorded(&sqlite).await, begun, "kept: {keeps}");
        assert_eq!(tables(&sqlite).await, Vec::<String>::new(), "kept: {keeps}");
    }
}

/// A database that answers nothing more once a migration was recorded as done.
struct Finishing<'a> {
    sqlite: &'a SqliteSql,
    finished: AtomicBool,
}

impl Sql for Finishing<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let finishes = statements
            .last()
            .is_some_and(|last| last.sql.starts_with("UPDATE lunarlight_sql_migrations"));
        async move {
            if self.finished.load(Ordering::SeqCst) {
                return Err(StoreError::unavailable("the connection is gone"));
            }
            let answers = self.sqlite.transaction(statements).await;
            self.finished.store(finishes, Ordering::SeqCst);
            answers
        }
    }
}

/// The write that records a migration as done says so itself: a record that
/// cannot be read after it makes no failure of one that ran.
#[tokio::test]
async fn a_migration_recorded_as_done_is_done_though_its_record_cannot_be_read_after() {
    let (sqlite, timer) = (database().await, Passing::default());
    let finishing = Finishing {
        sqlite: &sqlite,
        finished: AtomicBool::new(false),
    };
    let runner = migrator(&finishing, &sqlite, &timer, "web-1").ddl(Ddl::Kept);
    assert_eq!(
        runner.run(&list(&[NOTES])).await,
        Ok(Migrated::new(applied(&[(1, "notes")]), 0))
    );
    assert_eq!(recorded(&sqlite).await, [(1, "done".to_owned())]);
    assert_eq!(tables(&sqlite).await, ["notes"]);
}
