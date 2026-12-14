//! Migrations run over SQLite in memory, under a lease kept in a table of
//! the same database, on a clock the test moves: each runs once and in
//! order, two runners that race run each once between them, a runner
//! waits for a lease another holds and takes over one that lapsed, a
//! migration changed after it ran is refused by its name, and one that
//! fails is rolled back, or recorded as begun and repaired.

#[cfg(test)]
mod migrator {
    use std::future::Future;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    use lunarlight_clock::Timer;
    use lunarlight_moth_sql::{
        Applied, Database, Ddl, Dialect, Migrated, Migration, MigrationError, Migrations,
        Migrator, Repair, SetError, Sql, migrations,
    };
    use lunarlight_store::{
        Answer, Kv, Leases, Pair, SqlKv, Stamped, Statement, StoreError, Taken, Versionstamp,
    };
    use lunarlight_store_sqlite::Sqlite;
    use lunarlight_testkit::{FakeClock, FakeKv, sendable};

    /// The store of `lunarlight_kv` the leases are kept in.
    const LEASES: &str = "leases";

    /// How long a lease holds.
    const LIFETIME: Duration = Duration::from_secs(300);

    const NOTES: (i64, &str, &str) = (
        1,
        "notes",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT);\nCREATE INDEX notes_body ON notes (body);\n",
    );

    const TAGS: (i64, &str, &str) = (
        2,
        "tags",
        "CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL);\nINSERT INTO tags (id, name) VALUES (1, 'first; and only');\n",
    );

    const LINKS: (i64, &str, &str) = (3, "links", "CREATE TABLE links (note INTEGER, tag INTEGER);");

    const FLAGS: (i64, &str, &str) = (4, "flags", "CREATE TABLE flags (id INTEGER);");

    /// Migration 2, which makes its table and then fails.
    const BROKEN: (i64, &str, &str) = (
        2,
        "tags",
        "CREATE TABLE tags (id INTEGER PRIMARY KEY);\nINSERT INTO nowhere VALUES (1);",
    );

    /// A timer whose wait lets the time pass on the clock the leases read,
    /// and lets the other runner go on, with every wait it was asked for.
    #[derive(Default)]
    struct Passing {
        clock: FakeClock,
        waits: Mutex<Vec<Duration>>,
    }

    impl Passing {
        fn waits(&self) -> Vec<Duration> {
            self.waits.lock().unwrap().clone()
        }
    }

    impl Timer for Passing {
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
            self.waits.lock().unwrap().push(duration);
            self.clock.advance(duration);
            tokio::task::yield_now()
        }
    }

    /// A database in memory, with the table its leases are kept in.
    async fn database() -> Sqlite {
        let sqlite = Sqlite::in_memory().unwrap();
        SqlKv::new(&sqlite, LEASES).lay_out().await.unwrap();
        sqlite
    }

    /// The leases kept in `sqlite`, on the timer's clock.
    fn leases<'a>(
        sqlite: &'a Sqlite,
        timer: &'a Passing,
    ) -> Leases<SqlKv<&'a Sqlite>, &'a FakeClock> {
        let kv = SqlKv::new(sqlite, LEASES);
        Leases::new(kv, &timer.clock, vec!["migrations".to_owned()], LIFETIME).unwrap()
    }

    type Runner<'a, S> = Migrator<S, SqlKv<&'a Sqlite>, &'a FakeClock, &'a Passing>;

    /// The runner `holder` of `sql`, whose leases are kept in `sqlite`.
    fn migrator<'a, S: Sql>(
        sql: S,
        sqlite: &'a Sqlite,
        timer: &'a Passing,
        holder: &str,
    ) -> Runner<'a, S> {
        Migrator::new(sql, leases(sqlite, timer), timer, holder)
    }

    fn list(migrations: &[(i64, &str, &str)]) -> Migrations {
        Migrations::new(
            "app",
            migrations
                .iter()
                .map(|(version, name, text)| Migration::new(*version, *name, *text).unwrap()),
        )
        .unwrap()
    }

    fn applied(migrations: &[(i64, &str)]) -> Vec<Applied> {
        migrations
            .iter()
            .map(|(version, name)| Applied {
                version: *version,
                name: (*name).to_owned(),
            })
            .collect()
    }

    /// Which of the application's tables `sqlite` has.
    async fn tables(sqlite: &Sqlite) -> Vec<String> {
        let rows: Vec<(String,)> = Database::new(sqlite)
            .rows(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('notes', 'tags', 'links') ORDER BY name",
                (),
            )
            .await
            .unwrap();
        rows.into_iter().map(|(name,)| name).collect()
    }

    /// What the record holds of the list `app`: each version and its state.
    async fn recorded(sqlite: &Sqlite) -> Vec<(i64, String)> {
        Database::new(sqlite)
            .rows(
                "SELECT version, state FROM moth_migrations WHERE history = $1 ORDER BY version",
                ("app",),
            )
            .await
            .unwrap()
    }

    /// Where each entry stands, by its version and the name of its state.
    fn states(entries: &[lunarlight_moth_sql::Entry]) -> Vec<(i64, &'static str)> {
        entries
            .iter()
            .map(|entry| (entry.version, entry.state.name()))
            .collect()
    }

    /// Whether a runner that asks for the lease of `app` now is given it,
    /// which it then lets go.
    async fn free(sqlite: &Sqlite, timer: &Passing) -> bool {
        let leases = leases(sqlite, timer);
        let lease = leases.lease("app");
        match lease.take("another").await.unwrap() {
            Taken::Held(held) => lease.release(held).await.unwrap(),
            _ => false,
        }
    }

    #[tokio::test]
    async fn every_migration_runs_once_and_in_order() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        assert_eq!(
            runner.run(&list(&[NOTES])).await,
            Ok(Migrated {
                ran: applied(&[(1, "notes")]),
                lapses: 0
            })
        );
        assert_eq!(tables(&sqlite).await, ["notes"]);
        let all = list(&[NOTES, TAGS, LINKS]);
        let second = runner.run(&all).await.unwrap();
        assert_eq!(second.ran, applied(&[(2, "tags"), (3, "links")]));
        assert_eq!(runner.run(&all).await.unwrap().ran, Vec::<Applied>::new());
        assert_eq!(tables(&sqlite).await, ["links", "notes", "tags"]);
        assert_eq!(
            recorded(&sqlite).await,
            [
                (1, "done".to_owned()),
                (2, "done".to_owned()),
                (3, "done".to_owned())
            ]
        );
        // The `;` in the tag's name ended nothing.
        let names: Vec<(String,)> = Database::new(&sqlite)
            .rows("SELECT name FROM tags", ())
            .await
            .unwrap();
        assert_eq!(names, [("first; and only".to_owned(),)]);
        let entries = runner.status(&all).await.unwrap();
        assert_eq!(
            states(&entries),
            [(1, "done"), (2, "done"), (3, "done")]
        );
        assert!(entries.iter().all(|entry| entry.ran_at.is_some()));
        assert!(free(&sqlite, &timer).await, "the lease was let go");
        assert_eq!(timer.waits(), Vec::<Duration>::new());
    }

    #[tokio::test]
    async fn the_status_of_a_list_that_never_ran_is_pending() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        let entries = runner.status(&list(&[NOTES, TAGS])).await.unwrap();
        assert_eq!(states(&entries), [(1, "pending"), (2, "pending")]);
        assert!(entries.iter().all(|entry| entry.ran_at.is_none()));
        assert_eq!(tables(&sqlite).await, Vec::<String>::new());
    }

    #[tokio::test]
    async fn two_runners_that_race_run_each_migration_once_between_them() {
        let (sqlite, first_timer) = (database().await, Passing::default());
        // Both read one clock, as two copies of a program read one time.
        let second_timer = Passing {
            clock: first_timer.clock.clone(),
            waits: Mutex::default(),
        };
        let first = migrator(&sqlite, &sqlite, &first_timer, "web-1");
        let second = migrator(&sqlite, &sqlite, &second_timer, "web-2");
        let all = list(&[NOTES, TAGS, LINKS]);
        let (one, two) = tokio::join!(first.run(&all), second.run(&all));
        let (one, two) = (one.unwrap(), two.unwrap());
        let mut ran: Vec<i64> = one
            .ran
            .iter()
            .chain(&two.ran)
            .map(|applied| applied.version)
            .collect();
        ran.sort_unstable();
        assert_eq!(ran, [1, 2, 3], "{one:?} {two:?}");
        assert!(one.ran.is_empty() || two.ran.is_empty(), "{one:?} {two:?}");
        assert_eq!(tables(&sqlite).await, ["links", "notes", "tags"]);
        assert_eq!(recorded(&sqlite).await.len(), 3);
        assert!(free(&sqlite, &first_timer).await);
    }

    #[tokio::test]
    async fn a_runner_waits_for_the_lease_and_takes_over_one_that_lapsed() {
        let (sqlite, timer) = (database().await, Passing::default());
        let held = leases(&sqlite, &timer);
        let Taken::Held(_) = held.lease("app").take("web-1").await.unwrap() else {
            panic!("the lease is free");
        };
        let all = list(&[NOTES, TAGS, LINKS]);
        let patient = migrator(&sqlite, &sqlite, &timer, "web-2").patience(Duration::from_secs(5));
        assert_eq!(
            patient.run(&all).await,
            Err(MigrationError::Busy {
                holder: Some("web-1".to_owned())
            })
        );
        let two = Duration::from_secs(2);
        assert_eq!(timer.waits(), [two, two, Duration::from_secs(1)]);
        assert_eq!(tables(&sqlite).await, Vec::<String>::new());
        // web-1 stopped without letting it go, so it lapses at its time.
        timer.clock.advance(LIFETIME);
        let taken = migrator(&sqlite, &sqlite, &timer, "web-2").run(&all).await.unwrap();
        assert_eq!(taken.lapses, 1);
        assert_eq!(taken.ran.len(), 3);
    }

    #[tokio::test]
    async fn a_runner_with_no_patience_does_not_wait() {
        let (sqlite, timer) = (database().await, Passing::default());
        let held = leases(&sqlite, &timer);
        let Taken::Held(_) = held.lease("app").take("web-1").await.unwrap() else {
            panic!("the lease is free");
        };
        let hasty = migrator(&sqlite, &sqlite, &timer, "web-2").patience(Duration::ZERO);
        let busy = hasty.run(&list(&[NOTES])).await;
        assert_eq!(busy.map_err(|error| error.kind()), Err("busy"));
        assert_eq!(timer.waits(), Vec::<Duration>::new());
        // A wait of no time is a millisecond, so time passes.
        let eager = migrator(&sqlite, &sqlite, &timer, "web-2")
            .patience(Duration::from_millis(3))
            .poll(Duration::ZERO);
        assert!(eager.run(&list(&[NOTES])).await.is_err());
        let milli = Duration::from_millis(1);
        assert_eq!(timer.waits(), [milli, milli, milli]);
        let polled = migrator(&sqlite, &sqlite, &timer, "web-2")
            .patience(Duration::from_secs(10))
            .poll(Duration::from_secs(4));
        assert!(polled.run(&list(&[NOTES])).await.is_err());
        let four = Duration::from_secs(4);
        assert_eq!(
            timer.waits().get(3..),
            Some([four, four, Duration::from_secs(2)].as_slice())
        );
    }

    #[tokio::test]
    async fn a_lease_whose_key_holds_something_else_is_not_taken() {
        let (sqlite, timer) = (database().await, Passing::default());
        let key = ["migrations".to_owned(), "app".to_owned()];
        let kv = SqlKv::new(&sqlite, LEASES);
        kv.set_if(&key, b"not a lease".to_vec(), None).await.unwrap();
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        assert_eq!(
            runner.run(&list(&[NOTES])).await,
            Err(MigrationError::LeaseForeign)
        );
        assert_eq!(
            runner.repair(&list(&[NOTES]), 1, Repair::Undone).await,
            Err(MigrationError::LeaseForeign)
        );
        assert_eq!(tables(&sqlite).await, Vec::<String>::new());
    }

    #[tokio::test]
    async fn a_lease_that_cannot_be_read_stops_the_run() {
        let (sqlite, timer) = (database().await, Passing::default());
        let kv = FakeKv::default();
        let away = StoreError::unavailable("no answer in 5s");
        kv.fail_next(away.clone());
        let leases = Leases::new(&kv, &timer.clock, vec!["migrations".to_owned()], LIFETIME).unwrap();
        let runner = Migrator::new(&sqlite, leases, &timer, "web-1");
        assert_eq!(
            runner.run(&list(&[NOTES])).await,
            Err(MigrationError::Unreached(away))
        );
        assert_eq!(tables(&sqlite).await, Vec::<String>::new());
    }

    #[tokio::test]
    async fn a_migration_changed_after_it_ran_is_refused_by_its_name() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        runner.run(&list(&[NOTES])).await.unwrap();
        let changed = (1, "notes", "CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT);");
        let refused = runner.run(&list(&[changed, TAGS])).await.unwrap_err();
        assert_eq!(
            refused,
            MigrationError::Changed {
                version: 1,
                name: "notes".to_owned()
            }
        );
        assert!(refused.to_string().contains("\"notes\""), "{refused}");
        let renamed = (1, "posts", NOTES.2);
        assert_eq!(
            runner.run(&list(&[renamed])).await.map_err(|error| error.kind()),
            Err("changed")
        );
        // Nothing after it ran.
        assert_eq!(tables(&sqlite).await, ["notes"]);
        assert!(free(&sqlite, &timer).await);
        // A checkout that ends its lines otherwise changed nothing.
        let crlf = NOTES.2.replace('\n', "\r\n");
        let same = (1, "notes", crlf.as_str());
        assert_eq!(runner.run(&list(&[same])).await.unwrap().ran, Vec::<Applied>::new());
    }

    #[tokio::test]
    async fn a_migration_that_ran_and_is_not_listed_is_refused() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        runner.run(&list(&[NOTES, TAGS])).await.unwrap();
        assert_eq!(
            runner.run(&list(&[NOTES])).await,
            Err(MigrationError::Unlisted {
                version: 2,
                name: "tags".to_owned()
            })
        );
    }

    #[tokio::test]
    async fn a_migration_below_one_that_ran_is_refused() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        runner.run(&list(&[NOTES, LINKS])).await.unwrap();
        assert_eq!(
            runner.run(&list(&[NOTES, TAGS, LINKS])).await,
            Err(MigrationError::OutOfOrder {
                version: 2,
                name: "tags".to_owned()
            })
        );
        assert_eq!(tables(&sqlite).await, ["links", "notes"]);
        assert_eq!(
            states(&runner.status(&list(&[NOTES, TAGS, LINKS])).await.unwrap()),
            [(1, "done"), (2, "out_of_order"), (3, "done")]
        );
    }

    #[tokio::test]
    async fn a_migration_below_one_that_ran_runs_where_the_runner_is_told() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        runner.run(&list(&[NOTES, LINKS])).await.unwrap();
        let told = migrator(&sqlite, &sqlite, &timer, "web-1").out_of_order(true);
        let all = list(&[NOTES, TAGS, LINKS]);
        // It stands out of order until it runs.
        assert_eq!(
            states(&told.status(&all).await.unwrap()),
            [(1, "done"), (2, "out_of_order"), (3, "done")]
        );
        assert_eq!(told.run(&all).await.unwrap().ran, applied(&[(2, "tags")]));
        assert_eq!(tables(&sqlite).await, ["links", "notes", "tags"]);
        assert_eq!(
            states(&told.status(&all).await.unwrap()),
            [(1, "done"), (2, "done"), (3, "done")]
        );
        assert_eq!(told.run(&all).await.unwrap().ran, Vec::<Applied>::new());
        // A runner not told is refused no more, as none stands so.
        assert_eq!(runner.run(&all).await.unwrap().ran, Vec::<Applied>::new());
        assert!(free(&sqlite, &timer).await, "the lease was let go");
    }

    #[tokio::test]
    async fn migrations_out_of_order_run_with_the_rest_in_the_order_of_their_versions() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1").out_of_order(true);
        runner.run(&list(&[LINKS])).await.unwrap();
        let all = list(&[NOTES, TAGS, LINKS, FLAGS]);
        assert_eq!(
            states(&runner.status(&all).await.unwrap()),
            [
                (1, "out_of_order"),
                (2, "out_of_order"),
                (3, "done"),
                (4, "pending")
            ]
        );
        assert_eq!(
            runner.run(&all).await.unwrap().ran,
            applied(&[(1, "notes"), (2, "tags"), (4, "flags")])
        );
        assert_eq!(
            recorded(&sqlite).await,
            [
                (1, "done".to_owned()),
                (2, "done".to_owned()),
                (3, "done".to_owned()),
                (4, "done".to_owned())
            ]
        );
        // Told so, it is refused all the same a migration that ran and was
        // changed, or that the program does not list.
        let changed = (1, "notes", "CREATE TABLE notes (id INTEGER);");
        assert_eq!(
            runner.run(&list(&[changed, TAGS, LINKS, FLAGS])).await.map_err(|error| error.kind()),
            Err("changed")
        );
        assert_eq!(
            runner.run(&list(&[NOTES, TAGS, LINKS])).await.map_err(|error| error.kind()),
            Err("unlisted")
        );
    }

    #[tokio::test]
    async fn a_migration_that_holds_its_own_transaction_is_refused() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        let own = (2, "own", "BEGIN;\nCREATE TABLE tags (id INTEGER);\nCOMMIT;");
        assert_eq!(
            runner.run(&list(&[NOTES, own])).await,
            Err(MigrationError::Control {
                version: 2,
                name: "own".to_owned()
            })
        );
        // It was refused before any ran.
        assert_eq!(tables(&sqlite).await, Vec::<String>::new());
    }

    #[tokio::test]
    async fn a_migration_that_fails_is_rolled_back_with_its_record() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        let failed = runner.run(&list(&[NOTES, BROKEN, LINKS])).await.unwrap_err();
        let MigrationError::Failed {
            version: 2,
            ref name,
            rolled_back: true,
            ..
        } = failed
        else {
            panic!("not failed and rolled back: {failed:?}");
        };
        assert_eq!(name, "tags");
        assert_eq!(tables(&sqlite).await, ["notes"]);
        assert_eq!(recorded(&sqlite).await, [(1, "done".to_owned())]);
        let entries = runner.status(&list(&[NOTES, BROKEN, LINKS])).await.unwrap();
        assert_eq!(
            states(&entries),
            [(1, "done"), (2, "pending"), (3, "pending")]
        );
        assert!(free(&sqlite, &timer).await, "the lease was let go");
        // Mended, it runs from its start.
        let ran = runner.run(&list(&[NOTES, TAGS, LINKS])).await.unwrap();
        assert_eq!(ran.ran, applied(&[(2, "tags"), (3, "links")]));
    }

    #[tokio::test]
    async fn a_migration_that_fails_where_ddl_is_kept_waits_to_be_repaired_as_undone() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1").ddl(Ddl::Kept);
        let failed = runner.run(&list(&[NOTES, BROKEN])).await.unwrap_err();
        assert!(
            matches!(
                failed,
                MigrationError::Failed {
                    version: 2,
                    rolled_back: false,
                    ..
                }
            ),
            "{failed:?}"
        );
        assert_eq!(
            recorded(&sqlite).await,
            [(1, "done".to_owned()), (2, "started".to_owned())]
        );
        let mended = list(&[NOTES, TAGS]);
        let entries = runner.status(&mended).await.unwrap();
        assert_eq!(states(&entries), [(1, "done"), (2, "unfinished")]);
        assert_eq!(
            runner.run(&mended).await,
            Err(MigrationError::Unfinished {
                version: 2,
                name: "tags".to_owned()
            })
        );
        assert_eq!(runner.repair(&mended, 2, Repair::Undone).await, Ok(true));
        assert_eq!(runner.repair(&mended, 2, Repair::Undone).await, Ok(false));
        assert_eq!(recorded(&sqlite).await, [(1, "done".to_owned())]);
        let ran = runner.run(&mended).await.unwrap();
        assert_eq!(ran.ran, applied(&[(2, "tags")]));
        assert_eq!(tables(&sqlite).await, ["notes", "tags"]);
        assert_eq!(
            recorded(&sqlite).await,
            [(1, "done".to_owned()), (2, "done".to_owned())]
        );
        assert!(free(&sqlite, &timer).await);
    }

    #[tokio::test]
    async fn a_migration_finished_by_hand_is_repaired_as_done() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1").ddl(Ddl::Kept);
        runner.run(&list(&[NOTES, BROKEN])).await.unwrap_err();
        Database::new(&sqlite)
            .change("CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL)", ())
            .await
            .unwrap();
        let mended = list(&[NOTES, TAGS]);
        assert_eq!(runner.repair(&mended, 2, Repair::Done).await, Ok(true));
        assert_eq!(runner.repair(&mended, 2, Repair::Done).await, Ok(false));
        let entries = runner.status(&mended).await.unwrap();
        assert_eq!(states(&entries), [(1, "done"), (2, "done")]);
        assert_eq!(runner.run(&mended).await.unwrap().ran, Vec::<Applied>::new());
        assert_eq!(
            runner.repair(&mended, 9, Repair::Done).await,
            Err(MigrationError::Missing { version: 9 })
        );
        assert_eq!(runner.repair(&mended, 9, Repair::Undone).await, Ok(false));
        assert!(free(&sqlite, &timer).await);
    }

    #[tokio::test]
    async fn a_row_the_record_cannot_read_is_foreign() {
        for row in [
            "INSERT INTO moth_migrations VALUES ('app', 7, 'x', 'y', 'odd', 'now')",
            "INSERT INTO moth_migrations VALUES ('app', 'seven', 'x', 'y', 'done', 'now')",
        ] {
            let (sqlite, timer) = (database().await, Passing::default());
            let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
            runner.run(&list(&[NOTES])).await.unwrap();
            Database::new(&sqlite).change(row, ()).await.unwrap();
            assert_eq!(
                runner.run(&list(&[NOTES])).await,
                Err(MigrationError::Foreign),
                "{row}"
            );
            assert_eq!(
                runner.status(&list(&[NOTES])).await,
                Err(MigrationError::Foreign),
                "{row}"
            );
        }
    }

    #[tokio::test]
    async fn the_lists_of_one_database_are_kept_apart() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        runner.run(&list(&[NOTES])).await.unwrap();
        let queue = Migrations::new(
            "queue",
            [Migration::new(1, "jobs", "CREATE TABLE jobs (id INTEGER);").unwrap()],
        )
        .unwrap();
        assert_eq!(runner.run(&queue).await.unwrap().ran, applied(&[(1, "jobs")]));
        assert_eq!(states(&runner.status(&queue).await.unwrap()), [(1, "done")]);
        assert_eq!(recorded(&sqlite).await, [(1, "done".to_owned())]);
    }

    #[tokio::test]
    async fn migrations_are_read_from_the_files_the_program_embeds() {
        let embedded = migrations!("app", "tests/migrations", ["0002_tags.sql", "0001_notes.sql",]).unwrap();
        let names: Vec<&str> = embedded.list().iter().map(Migration::name).collect();
        assert_eq!(names, ["notes", "tags"]);
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        assert_eq!(runner.run(&embedded).await.unwrap().ran.len(), 2);
        assert_eq!(tables(&sqlite).await, ["notes", "tags"]);
        let none = migrations!("app", "tests/migrations", []).unwrap();
        assert!(none.list().is_empty());
        let misnamed = Migrations::from_files("app", [("notes.sql", "")]);
        assert_eq!(
            misnamed,
            Err(SetError::File {
                file: "notes.sql".to_owned()
            })
        );
    }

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
            let fails = statements.iter().any(|statement| statement.sql.contains(self.on));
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
            ("CREATE TABLE IF NOT EXISTS moth_migrations", Ddl::Transactional, "layout"),
            ("SELECT version, name", Ddl::Transactional, "unreached"),
            ("INSERT INTO moth_migrations", Ddl::Kept, "unreached"),
            ("INSERT INTO moth_migrations", Ddl::Transactional, "failed"),
        ] {
            let (sqlite, timer) = (database().await, Passing::default());
            let failing = Failing { sqlite: &sqlite, on };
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
            on: "UPDATE moth_migrations",
        };
        let repairer = migrator(&failing, &sqlite, &timer, "web-1");
        assert_eq!(
            repairer.repair(&list(&[NOTES, TAGS]), 2, Repair::Done).await,
            Err(MigrationError::Unreached(away.clone()))
        );
        let failing = Failing {
            sqlite: &sqlite,
            on: "CREATE TABLE IF NOT EXISTS moth_migrations",
        };
        // The table is made, so the layout is not asked for again.
        let repairer = migrator(&failing, &sqlite, &timer, "web-1");
        assert_eq!(
            repairer.repair(&list(&[NOTES, TAGS]), 2, Repair::Undone).await,
            Ok(true)
        );
        let (fresh, timer) = (database().await, Passing::default());
        let failing = Failing {
            sqlite: &fresh,
            on: "CREATE TABLE IF NOT EXISTS moth_migrations",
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
            let migrates = statements
                .iter()
                .any(|statement| statement.sql.starts_with("INSERT INTO moth_migrations"));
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
            Err(MigrationError::LeaseLost)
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
        fn get(
            &self,
            key: &[String],
        ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
            async move {
                let found = self.kv.get(key).await;
                if self.race.swap(false, Ordering::SeqCst) {
                    let leases = leases(self.sqlite, self.timer);
                    let taken = leases.lease("app").take("web-1").await.unwrap();
                    assert!(matches!(taken, Taken::Held(_)), "{taken:?}");
                }
                found
            }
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
        let leases =
            Leases::new(&contested, &timer.clock, vec!["migrations".to_owned()], LIFETIME).unwrap();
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
        let leases =
            Leases::new(&contested, &timer.clock, vec!["migrations".to_owned()], LIFETIME).unwrap();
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
        let leases =
            Leases::new(&contested, &timer.clock, vec!["migrations".to_owned()], LIFETIME).unwrap();
        let runner = Migrator::new(&sqlite, leases, &timer, "web-1");
        assert_eq!(
            runner.run(&list(&[NOTES])).await,
            Err(MigrationError::Unreached(StoreError::unavailable(
                "the connection broke"
            )))
        );
        assert_eq!(tables(&sqlite).await, Vec::<String>::new());
        assert!(free(&sqlite, &timer).await, "the lease was let go");
    }

    /// A database on which another runner runs the first transaction that
    /// records a migration just before this one does.
    struct Beaten<'a> {
        sqlite: &'a Sqlite,
        beaten: AtomicBool,
    }

    impl Sql for Beaten<'_> {
        fn dialect(&self) -> Dialect {
            Dialect::Sqlite
        }

        fn transaction(
            &self,
            statements: Vec<Statement>,
        ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
            let records = statements
                .first()
                .is_some_and(|statement| statement.sql.starts_with("INSERT INTO moth_migrations"));
            async move {
                if records && !self.beaten.swap(true, Ordering::SeqCst) {
                    self.sqlite.transaction(statements.clone()).await.unwrap();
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
        });
        let done = Ok(Migrated {
            ran: applied(&[(1, "notes"), (2, "tags")]),
            lapses: 0,
        });
        // Done as it is written is done while this run holds the lease, and
        // the run goes on; begun is not known to have run, and stops it.
        let cases = [
            (Ddl::Transactional, vec![(1, "done"), (2, "done")], done, vec!["notes", "tags"]),
            (Ddl::Kept, vec![(1, "started")], unfinished, Vec::new()),
        ];
        for (ddl, states, answer, made) in cases {
            let (sqlite, timer) = (database().await, Passing::default());
            let beaten = Beaten {
                sqlite: &sqlite,
                beaten: AtomicBool::new(false),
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
            let records = statements
                .first()
                .is_some_and(|statement| statement.sql.starts_with("INSERT INTO moth_migrations"));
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
                name: "notes".to_owned()
            })
        );
        assert_eq!(recorded(&sqlite).await, [(1, "started".to_owned())]);
        assert_eq!(tables(&sqlite).await, Vec::<String>::new());
        assert!(free(&sqlite, &timer).await, "the lease was let go");
    }

    #[tokio::test]
    async fn each_future_may_move_to_another_thread() {
        let (sqlite, timer) = (database().await, Passing::default());
        let runner = migrator(&sqlite, &sqlite, &timer, "web-1");
        let all = list(&[NOTES]);
        assert!(sendable(runner.run(&all)).await.is_ok());
        assert!(sendable(runner.status(&all)).await.is_ok());
        assert_eq!(
            sendable(runner.repair(&all, 1, Repair::Undone)).await,
            Ok(false)
        );
    }

    #[test]
    fn a_runner_shows_its_settings_and_none_of_its_ports() {
        let sqlite = Sqlite::in_memory().unwrap();
        let timer = Passing::default();
        let shown = format!("{:?}", migrator(&sqlite, &sqlite, &timer, "web-1"));
        for setting in [
            "holder: \"web-1\"",
            "patience: 600s",
            "poll: 2s",
            "ddl: Transactional",
            "out_of_order: false",
        ] {
            assert!(shown.contains(setting), "{shown}");
        }
        let kept = format!(
            "{:?}",
            migrator(&sqlite, &sqlite, &timer, "web-1").ddl(Ddl::Kept)
        );
        assert!(kept.contains("ddl: Kept"), "{kept}");
        let told = format!(
            "{:?}",
            migrator(&sqlite, &sqlite, &timer, "web-1").out_of_order(true)
        );
        assert!(told.contains("out_of_order: true"), "{told}");
        assert_eq!(Ddl::default(), Ddl::Transactional);
    }
}
