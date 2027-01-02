//! The `migrate` commands over SQLite in memory, through the runners of
//! `moth-sql` that the application keeps and runs its migrations through
//! as it starts: run list by list, read without running, repaired after
//! one failed, and each refused or failed as an operator would meet it.

#![cfg(feature = "sql")]

/// The application's migrations over SQLite in memory, as `moth-sql`'s own
/// tests build them.
#[cfg(test)]
#[path = "../../lunarlight-moth-sql/tests/support/migrations.rs"]
mod support;

#[cfg(test)]
mod migrate {
    use std::io;
    use std::sync::Arc;
    use std::time::Duration;

    use lunarlight_moth::App;
    use lunarlight_moth_cli::{Cli, Outcome};
    use lunarlight_moth_sql::AppSql;
    use lunarlight_sql::{Ddl, Migrations, Migrator};
    use lunarlight_store::{Leases, Sql as _, SqlKv, Statement, Taken};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::{StoppedClock, StoppedTimer, answered};

    use super::support::{LEASES, laid_out, list, runner, sqlite};

    /// The application's own migrations.
    fn app_list() -> Migrations {
        list(
            "app",
            &[
                (1, "notes", "CREATE TABLE notes (id INTEGER PRIMARY KEY);"),
                (2, "tags", "CREATE TABLE tags (id INTEGER PRIMARY KEY);"),
            ],
        )
    }

    /// The migrations of a part of the application with a table of its own.
    fn queues_list() -> Migrations {
        list(
            "queues",
            &[(1, "jobs", "CREATE TABLE jobs (id INTEGER PRIMARY KEY);")],
        )
    }

    /// The program `notes` of `app`.
    fn program(app: App<()>) -> Cli<()> {
        Cli::new("notes", app, StoppedClock::default())
    }

    /// The program `notes` over `sqlite`, whose application lays the
    /// leases' table out and keeps each of `lists`.
    fn cli(sqlite: &Arc<SqliteSql>, lists: Vec<Migrations>) -> Cli<()> {
        let mut app = laid_out(sqlite);
        for migrations in lists {
            app = app.migrate(runner(sqlite), migrations).unwrap();
        }
        program(app)
    }

    /// What the command `args` name came to, the program's name first.
    async fn run(cli: Cli<()>, args: &[&str]) -> Outcome {
        cli.run(std::iter::once("notes").chain(args.iter().copied()))
            .await
    }

    #[tokio::test]
    async fn each_list_runs_in_the_order_it_was_given_and_once() {
        let sqlite = sqlite();
        let lists = || vec![app_list(), queues_list()];
        let ran = run(cli(&sqlite, lists()), &["migrate", "run"]).await;
        assert_eq!(ran.code(), 0, "{}", ran.err());
        assert_eq!(
            ran.out(),
            "app: ran 1 notes\napp: ran 2 tags\nqueues: ran 1 jobs\n"
        );
        assert_eq!(ran.err(), "");
        let again = run(cli(&sqlite, lists()), &["migrate", "run"]).await;
        assert_eq!(again.out(), "app: none to run\nqueues: none to run\n");
    }

    #[tokio::test]
    async fn status_says_where_each_migration_stands_and_runs_none() {
        let sqlite = sqlite();
        let lists = || vec![app_list(), queues_list()];
        let pending = run(cli(&sqlite, lists()), &["migrate", "status"]).await;
        assert_eq!(pending.code(), 0, "{}", pending.err());
        assert_eq!(
            pending.out(),
            "app 1 pending notes\napp 2 pending tags\nqueues 1 pending jobs\n"
        );
        let ran = run(
            cli(&sqlite, lists()),
            &["migrate", "run", "--history", "queues"],
        )
        .await;
        assert_eq!(ran.out(), "queues: ran 1 jobs\n");
        let status = run(cli(&sqlite, lists()), &["migrate", "status"]).await;
        let lines: Vec<&str> = status.out().lines().collect();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0], "app 1 pending notes");
        assert_eq!(lines[1], "app 2 pending tags");
        // A migration that ran says when, by the database's clock.
        assert!(lines[2].starts_with("queues 1 done jobs "), "{}", lines[2]);
        let one = run(
            cli(&sqlite, lists()),
            &["migrate", "status", "--history", "app"],
        )
        .await;
        assert_eq!(one.out(), "app 1 pending notes\napp 2 pending tags\n");
    }

    #[tokio::test]
    async fn a_migration_that_fails_stops_the_run_and_is_repaired_by_its_version() {
        let sqlite = sqlite();
        let broken = || {
            list(
                "app",
                &[
                    (1, "notes", "CREATE TABLE notes (id INTEGER PRIMARY KEY);"),
                    (2, "tags", "INSERT INTO nowhere VALUES (1);"),
                ],
            )
        };
        let kept = |sqlite: &Arc<SqliteSql>| {
            let app = laid_out(sqlite).migrate(runner(sqlite).ddl(Ddl::Kept), broken());
            program(app.unwrap())
        };
        let failed = run(kept(&sqlite), &["migrate", "run"]).await;
        assert_eq!(failed.code(), 1);
        // A run that fails answers nothing; why it stopped is said after
        // what it ran of the list before it, which is kept.
        assert_eq!(failed.out(), "");
        let mut said = failed.err().lines();
        assert_eq!(said.next(), Some("info app: ran 1 notes before it stopped"));
        let stopped = said.next().unwrap();
        assert!(
            stopped.starts_with(
                "error app: migration 2, \"tags\", failed, and what it changed before may be kept"
            ),
            "{stopped}"
        );
        assert_eq!(said.next(), None);
        let status = run(kept(&sqlite), &["migrate", "status"]).await;
        let done = status.out().lines().next().unwrap();
        assert!(done.starts_with("app 1 done notes "), "{done}");
        let unfinished = status.out().lines().nth(1).unwrap();
        assert!(
            unfinished.starts_with("app 2 unfinished tags "),
            "{unfinished}"
        );
        let stopped = run(kept(&sqlite), &["migrate", "run"]).await;
        assert_eq!(stopped.code(), 1);
        assert!(
            stopped
                .err()
                .contains("was begun and is not recorded as done"),
            "{}",
            stopped.err()
        );
        let repaired = run(kept(&sqlite), &["migrate", "repair", "2", "--undone"]).await;
        assert_eq!(repaired.code(), 0, "{}", repaired.err());
        assert_eq!(repaired.out(), "app: migration 2 repaired as undone\n");
        let again = run(kept(&sqlite), &["migrate", "repair", "2", "--done"]).await;
        assert_eq!(again.code(), 1);
        assert_eq!(again.out(), "");
        assert_eq!(
            again.err(),
            "error app: no migration 2 was begun and left unfinished; nothing changed\n"
        );
    }

    #[tokio::test]
    async fn a_migration_begun_is_repaired_as_done_and_runs_no_more() {
        let sqlite = sqlite();
        let failing = list("app", &[(1, "notes", "INSERT INTO nowhere VALUES (1);")]);
        let app = laid_out(&sqlite).migrate(runner(&sqlite).ddl(Ddl::Kept), failing.clone());
        let failed = run(program(app.unwrap()), &["migrate", "run"]).await;
        assert_eq!(failed.code(), 1);
        // It stopped at its first migration, before which it ran none.
        assert_eq!(failed.err().lines().count(), 1, "{}", failed.err());
        let cli = program(laid_out(&sqlite).migrate(runner(&sqlite), failing).unwrap());
        let repaired = run(cli, &["migrate", "repair", "1", "--done"]).await;
        assert_eq!(repaired.out(), "app: migration 1 repaired as done\n");
        let status = run(
            cli_of(
                &sqlite,
                "app",
                &[(1, "notes", "INSERT INTO nowhere VALUES (1);")],
            ),
            &["migrate", "status"],
        )
        .await;
        assert!(
            status.out().starts_with("app 1 done notes "),
            "{}",
            status.out()
        );
    }

    /// The program over `sqlite` with the one list `history` of
    /// `migrations`.
    fn cli_of(sqlite: &Arc<SqliteSql>, history: &str, migrations: &[(i64, &str, &str)]) -> Cli<()> {
        cli(sqlite, vec![list(history, migrations)])
    }

    #[tokio::test]
    async fn a_repair_of_a_program_of_several_lists_names_its_history() {
        let sqlite = sqlite();
        let unnamed = run(
            cli(&sqlite, vec![app_list(), queues_list()]),
            &["migrate", "repair", "1", "--undone"],
        )
        .await;
        assert_eq!(unnamed.code(), 2);
        assert!(unnamed.err().contains("--history"), "{}", unnamed.err());
        let named = run(
            cli(&sqlite, vec![app_list(), queues_list()]),
            &["migrate", "repair", "1", "--undone", "--history", "queues"],
        )
        .await;
        assert_eq!(named.code(), 1);
        assert_eq!(
            named.err(),
            "error queues: no migration 1 was begun and left unfinished; nothing changed\n"
        );
        let neither = run(cli(&sqlite, vec![app_list()]), &["migrate", "repair", "1"]).await;
        assert_eq!(neither.code(), 2);
        let both = run(
            cli(&sqlite, vec![app_list()]),
            &["migrate", "repair", "1", "--undone", "--done"],
        )
        .await;
        assert_eq!(both.code(), 2);
    }

    #[tokio::test]
    async fn a_migration_below_the_last_that_ran_runs_where_the_operator_says_so() {
        let sqlite = sqlite();
        let first = &[
            (1, "notes", "CREATE TABLE notes (id INTEGER PRIMARY KEY);"),
            (3, "links", "CREATE TABLE links (id INTEGER PRIMARY KEY);"),
        ];
        let merged = &[
            (1, "notes", "CREATE TABLE notes (id INTEGER PRIMARY KEY);"),
            (2, "tags", "CREATE TABLE tags (id INTEGER PRIMARY KEY);"),
            (3, "links", "CREATE TABLE links (id INTEGER PRIMARY KEY);"),
        ];
        let ran = run(cli_of(&sqlite, "app", first), &["migrate", "run"]).await;
        assert_eq!(ran.out(), "app: ran 1 notes\napp: ran 3 links\n");
        let refused = run(cli_of(&sqlite, "app", merged), &["migrate", "run"]).await;
        assert_eq!(refused.code(), 1);
        assert!(
            refused.err().contains("has not run, and one after it has"),
            "{}",
            refused.err()
        );
        let told = run(
            cli_of(&sqlite, "app", merged),
            &["migrate", "run", "--out-of-order"],
        )
        .await;
        assert_eq!(told.code(), 0, "{}", told.err());
        assert_eq!(told.out(), "app: ran 2 tags\n");
    }

    #[tokio::test]
    async fn a_step_that_fails_fails_the_command_before_any_migration_is_read() {
        let sqlite = sqlite();
        let app = App::new(())
            .before_migrations(LEASES, || async {
                Err::<(), _>(io::Error::other("no room"))
            })
            .migrate(runner(&sqlite), app_list())
            .unwrap();
        let failed = run(program(app), &["migrate", "status"]).await;
        assert_eq!(failed.code(), 1);
        assert_eq!(failed.err(), "error the step `leases` failed: no room\n");
    }

    #[tokio::test]
    async fn a_command_runs_the_steps_and_the_lists_the_application_keeps_and_starts_it_not() {
        let sqlite = sqlite();
        let app = laid_out(&sqlite)
            .starting("never", async {
                Err::<(), _>(io::Error::other("the application was started"))
            })
            .migrate(runner(&sqlite), app_list())
            .unwrap();
        let ran = run(program(app), &["migrate", "run"]).await;
        assert_eq!(ran.code(), 0, "{}", ran.err());
        assert_eq!(ran.out(), "app: ran 1 notes\napp: ran 2 tags\n");
    }

    #[tokio::test]
    async fn a_list_that_stops_after_another_ran_says_what_ran_of_each() {
        let sqlite = sqlite();
        let broken = list(
            "queues",
            &[
                (1, "jobs", "CREATE TABLE jobs (id INTEGER PRIMARY KEY);"),
                (2, "runs", "INSERT INTO nowhere VALUES (1);"),
            ],
        );
        let failed = run(cli(&sqlite, vec![app_list(), broken]), &["migrate", "run"]).await;
        assert_eq!(failed.code(), 1);
        // The lists that ran whole are its answer; the one that stopped is
        // its failure, through the redactor.
        assert_eq!(failed.out(), "app: ran 1 notes\napp: ran 2 tags\n");
        let said: Vec<&str> = failed.err().lines().collect();
        assert_eq!(said.len(), 2, "{said:?}");
        assert_eq!(said[0], "info queues: ran 1 jobs before it stopped");
        assert!(
            said[1].starts_with(
                "error queues: migration 2, \"runs\", failed, and nothing of it was kept"
            ),
            "{}",
            said[1]
        );
    }

    #[tokio::test]
    async fn a_run_whose_leases_are_not_laid_out_fails_as_unreached() {
        let sqlite = sqlite();
        let cli = program(App::new(()).migrate(runner(&sqlite), app_list()).unwrap());
        let failed = run(cli, &["migrate", "run"]).await;
        assert_eq!(failed.code(), 1);
        assert!(
            failed
                .err()
                .starts_with("error app: the record of the migrations, or their lease, could not be read or written"),
            "{}",
            failed.err()
        );
    }

    #[tokio::test]
    async fn the_migrate_command_asks_for_one_of_its_own() {
        let sqlite = sqlite();
        let bare = run(cli(&sqlite, vec![app_list()]), &["migrate"]).await;
        assert_eq!(bare.code(), 2);
        for command in ["run", "status", "repair"] {
            assert!(bare.err().contains(command), "{command} in {}", bare.err());
        }
        let unknown = run(
            cli(&sqlite, vec![app_list()]),
            &["migrate", "run", "--history", "queues"],
        )
        .await;
        assert_eq!(unknown.code(), 2);
    }

    #[tokio::test]
    async fn a_run_that_takes_over_a_lease_let_lapse_says_so_before_what_it_ran() {
        let sqlite = sqlite();
        let clock = StoppedClock::default();
        let leases = || {
            let kv = SqlKv::new(Arc::clone(&sqlite), LEASES);
            let prefix = vec!["migrations".to_owned()];
            Leases::new(kv, clock.clone(), prefix, Duration::from_secs(300)).unwrap()
        };
        SqlKv::new(Arc::clone(&sqlite), LEASES)
            .lay_out()
            .await
            .unwrap();
        // web-0 stopped without letting its lease go, which lapses at its
        // time.
        let taken = leases().lease("app").take("web-0").await.unwrap();
        assert!(matches!(taken, Taken::Held(_)));
        clock.advance(Duration::from_secs(300));
        let runner = Migrator::new(
            Arc::clone(&sqlite),
            leases(),
            StoppedTimer::new(&clock),
            "web-1",
        );
        let app = laid_out(&sqlite).migrate(runner, app_list()).unwrap();
        let ran = run(program(app), &["migrate", "run"]).await;
        assert_eq!(ran.code(), 0, "{}", ran.err());
        assert_eq!(
            ran.out(),
            "app: took the lease after 1 runners in a row let it lapse\napp: ran 1 notes\napp: ran 2 tags\n"
        );
    }

    #[tokio::test]
    async fn a_record_that_cannot_be_read_fails_the_status_and_the_repair() {
        let sqlite = sqlite();
        let foreign = Statement::change(
            "CREATE TABLE lunarlight_sql_migrations (history TEXT)",
            Vec::new(),
        );
        sqlite.transaction(vec![foreign]).await.unwrap();
        let status = run(cli(&sqlite, vec![app_list()]), &["migrate", "status"]).await;
        assert_eq!(status.code(), 1);
        assert_eq!(status.out(), "");
        let unread = "error app: the record of the migrations, or their lease, could not be read or written: ";
        assert!(status.err().starts_with(unread), "{}", status.err());
        assert!(
            status.err().contains("FROM lunarlight_sql_migrations"),
            "{}",
            status.err()
        );
        let repaired = run(
            cli(&sqlite, vec![app_list()]),
            &["migrate", "repair", "1", "--undone"],
        )
        .await;
        assert_eq!(repaired.code(), 1);
        assert_eq!(repaired.out(), "");
        assert!(repaired.err().starts_with(unread), "{}", repaired.err());
        assert!(
            repaired
                .err()
                .contains("DELETE FROM lunarlight_sql_migrations"),
            "{}",
            repaired.err()
        );
    }

    #[test]
    fn a_program_whose_application_keeps_steps_and_no_list_offers_no_migrate_command() {
        let sqlite = sqlite();
        let help = answered(program(laid_out(&sqlite)).run(["notes", "--help"])).unwrap();
        assert_eq!(help.code(), 0);
        assert!(!help.out().contains("migrate"), "{}", help.out());
    }
}
