//! Runs over a database or a lease store that fails or is raced: a record
//! that cannot be made, read or written, a lease taken over or lost in a
//! race, and a migration recorded by another runner first or kept with its
//! answer lost.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use lunarlight_sql::Dialect;
use lunarlight_store::{Answer, Kv, Pair, Stamped, Statement, Value, Versionstamp};

use super::*;

/// A database that fails each transaction one of whose statements
/// holds `on`, and runs the others on SQLite.
struct Failing<'a> {
    sqlite: &'a Sqlite,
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
    sqlite: &'a Sqlite,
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
    sqlite: &'a Sqlite,
    kv: SqlKv<&'a Sqlite>,
    timer: &'a Passing,
    race: AtomicBool,
    failing: Option<usize>,
    writes: AtomicUsize,
}

impl<'a> Contested<'a> {
    fn new(sqlite: &'a Sqlite, timer: &'a Passing, race: bool, failing: Option<usize>) -> Self {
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
    sqlite: &'a Sqlite,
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
    let done = Ok(Migrated {
        ran: applied(&[(1, "notes"), (2, "tags")]),
        lapses: 0,
    });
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
    let done = Ok(Migrated {
        ran: applied(&[(2, "tags")]),
        lapses: 0,
    });
    assert_eq!(runner.run(&list(&[NOTES, TAGS])).await, done);
    let both = [(1, "done".to_owned()), (2, "done".to_owned())];
    assert_eq!(recorded(&sqlite).await, both);
}

/// A database whose transactions that record a migration are kept and
/// answered as failed, as where a connection breaks after a commit.
struct Unanswered<'a> {
    sqlite: &'a Sqlite,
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
        Ok(Migrated {
            ran: applied(&[(1, "notes"), (2, "tags")]),
            lapses: 0
        })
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
