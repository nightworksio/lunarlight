//! An application's migrations, run over SQLite in memory as it starts:
//! once, before it serves, after the steps they need, and a run that fails
//! fails the start with its error kept. Each list and each step is kept in
//! the application, for a command to run, read and repair.

#[cfg(test)]
mod app {
    use std::error::Error as _;
    use std::future::{Future, ready};
    use std::io;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use lunarlight_clock::Timer;
    use lunarlight_moth::App;
    use lunarlight_moth_sql::{
        AppSql, Database, Listed, Migrating, Migration, MigrationError, Migrations, Migrator,
        Repair, SetError, State, Step,
    };
    use lunarlight_store::{Leases, SqlKv};
    use lunarlight_store_sqlite::Sqlite;
    use lunarlight_testkit::FakeClock;

    /// The store of `lunarlight_kv` the leases are kept in.
    const LEASES: &str = "leases";

    /// A timer that waits no time at all: no other runner holds the lease.
    #[derive(Clone)]
    struct Prompt;

    impl Timer for Prompt {
        fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
            ready(())
        }
    }

    type Runner = Migrator<Arc<Sqlite>, SqlKv<Arc<Sqlite>>, FakeClock, Prompt>;

    /// A database in memory.
    fn sqlite() -> Arc<Sqlite> {
        Arc::new(Sqlite::in_memory().unwrap())
    }

    /// A runner of `sqlite`, whose leases are kept in its table
    /// `lunarlight_kv`, which nothing has laid out.
    fn runner(sqlite: &Arc<Sqlite>) -> Runner {
        let kv = SqlKv::new(Arc::clone(sqlite), LEASES);
        let leases = Leases::new(
            kv,
            FakeClock::default(),
            vec!["migrations".to_owned()],
            Duration::from_secs(300),
        );
        Migrator::new(Arc::clone(sqlite), leases.unwrap(), Prompt, "web-1")
    }

    /// The application, laying out the leases' table of `sqlite` before
    /// its migrations.
    fn laid_out(sqlite: &Arc<Sqlite>) -> App<()> {
        let kv = SqlKv::new(Arc::clone(sqlite), LEASES);
        App::new(()).before_migrations(LEASES, move || {
            let kv = kv.clone();
            async move { kv.lay_out().await }
        })
    }

    /// The list `history` of `migrations`, each a version, a name and a
    /// text.
    fn list(history: &str, migrations: &[(i64, &str, &str)]) -> Migrations {
        let migrations = migrations
            .iter()
            .map(|(version, name, text)| Migration::new(*version, *name, *text).unwrap());
        Migrations::new(history, migrations).unwrap()
    }

    /// The list `app` of `text`, its one migration.
    fn one(text: &str) -> Migrations {
        list("app", &[(1, "notes", text)])
    }

    /// The versions and the states the record holds of the list `history`.
    async fn recorded(sqlite: &Arc<Sqlite>, history: &str) -> Vec<(i64, String)> {
        Database::new(&**sqlite)
            .rows(
                "SELECT version, state FROM moth_migrations WHERE history = $1 ORDER BY version",
                (history,),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn an_application_runs_its_migrations_as_it_starts() {
        let sqlite = sqlite();
        let app = laid_out(&sqlite)
            .migrate(runner(&sqlite), one("CREATE TABLE notes (id INTEGER);"))
            .unwrap();
        let app = app.start().await.unwrap();
        assert_eq!(recorded(&sqlite, "app").await, [(1, "done".to_owned())]);
        // Started, it has no step left, and runs none again.
        assert!(app.start().await.is_ok());
    }

    #[tokio::test]
    async fn a_run_that_fails_fails_the_start_with_its_error_kept() {
        let sqlite = sqlite();
        let app = laid_out(&sqlite)
            .migrate(runner(&sqlite), one("INSERT INTO nowhere VALUES (1);"))
            .unwrap();
        let failed = app.start().await.unwrap_err();
        assert_eq!(failed.step(), "migrations of app");
        let source = failed.source().unwrap();
        let migration = source.downcast_ref::<MigrationError>().unwrap();
        assert_eq!(migration.kind(), "failed");
    }

    #[tokio::test]
    async fn a_run_whose_leases_are_not_laid_out_fails_the_start_as_unreached() {
        let sqlite = sqlite();
        let app = App::new(())
            .migrate(runner(&sqlite), one("CREATE TABLE notes (id INTEGER);"))
            .unwrap();
        let failed = app.start().await.unwrap_err();
        let source = failed.source().unwrap();
        let migration = source.downcast_ref::<MigrationError>().unwrap();
        assert_eq!(migration.kind(), "unreached");
    }

    #[tokio::test]
    async fn a_step_before_the_migrations_that_fails_fails_the_start_before_they_run() {
        let sqlite = sqlite();
        let app = App::new(())
            .before_migrations(LEASES, || async { Err::<(), _>(io::Error::other("no room")) })
            .migrate(runner(&sqlite), one("CREATE TABLE notes (id INTEGER);"))
            .unwrap();
        let failed = app.start().await.unwrap_err();
        assert_eq!(failed.step(), LEASES);
        assert_eq!(failed.source().unwrap().to_string(), "no room");
    }

    #[tokio::test]
    async fn each_list_and_each_step_is_kept_for_a_command_in_the_order_given() {
        let sqlite = sqlite();
        let made = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&made);
        let app = laid_out(&sqlite)
            .migrate(
                runner(&sqlite),
                one("CREATE TABLE notes (id INTEGER PRIMARY KEY);"),
            )
            .unwrap()
            .before_migrations("counted", move || {
                counted.fetch_add(1, Ordering::SeqCst);
                ready(Ok::<_, io::Error>(()))
            })
            .migrate(
                runner(&sqlite),
                list(
                    "queues",
                    &[(1, "jobs", "CREATE TABLE jobs (id INTEGER PRIMARY KEY);")],
                ),
            )
            .unwrap();
        // Each step made its future once, for the start.
        assert_eq!(made.load(Ordering::SeqCst), 1);
        let migrating = app.extension::<Migrating>().unwrap();
        let steps: Vec<&str> = migrating.steps().iter().map(Step::name).collect();
        assert_eq!(steps, [LEASES, "counted"]);
        let histories: Vec<&str> = migrating.lists().iter().map(Listed::history).collect();
        assert_eq!(histories, ["app", "queues"]);
        assert_eq!(migrating.lists()[1].migrations().list().len(), 1);
        assert_eq!(
            format!("{migrating:?}"),
            "Migrating { steps: [Step { name: \"leases\", .. }, Step { name: \"counted\", .. }], lists: [Listed { history: \"app\", .. }, Listed { history: \"queues\", .. }] }"
        );
        // A command runs each step again, and reads and runs each list
        // through its runner, without the application's starting.
        for step in migrating.steps() {
            step.run().await.unwrap();
        }
        assert_eq!(made.load(Ordering::SeqCst), 2);
        let queues = &migrating.lists()[1];
        let pending = queues.status().await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].state, State::Pending);
        let ran = queues.run(false).await.unwrap();
        assert_eq!(ran.ran.len(), 1);
        assert_eq!(recorded(&sqlite, "queues").await, [(1, "done".to_owned())]);
        assert_eq!(recorded(&sqlite, "app").await, Vec::new());
        assert!(!queues.repair(1, Repair::Undone).await.unwrap());
        // The start runs what was not run yet.
        let app = app.start().await.unwrap();
        assert_eq!(made.load(Ordering::SeqCst), 2);
        assert_eq!(recorded(&sqlite, "app").await, [(1, "done".to_owned())]);
        assert!(app.extension::<Migrating>().is_some());
    }

    #[tokio::test]
    async fn a_list_runs_one_out_of_order_where_it_is_told_or_its_runner_was() {
        let sqlite = sqlite();
        let first = [
            (1, "notes", "CREATE TABLE notes (id INTEGER PRIMARY KEY);"),
            (3, "links", "CREATE TABLE links (id INTEGER PRIMARY KEY);"),
        ];
        let merged = [
            (1, "notes", "CREATE TABLE notes (id INTEGER PRIMARY KEY);"),
            (2, "tags", "CREATE TABLE tags (id INTEGER PRIMARY KEY);"),
            (3, "links", "CREATE TABLE links (id INTEGER PRIMARY KEY);"),
            (4, "pins", "CREATE TABLE pins (id INTEGER PRIMARY KEY);"),
        ];
        laid_out(&sqlite)
            .migrate(runner(&sqlite), list("app", &first))
            .unwrap()
            .start()
            .await
            .unwrap();
        let app = laid_out(&sqlite)
            .migrate(runner(&sqlite), list("app", &merged[..3]))
            .unwrap();
        let listed = &app.extension::<Migrating>().unwrap().lists()[0];
        let refused = listed.run(false).await.unwrap_err();
        assert_eq!(refused.kind(), "out_of_order");
        let told = listed.run(true).await.unwrap();
        assert_eq!(told.ran.len(), 1);
        assert_eq!(told.ran[0].name, "tags");
        // A runner the application told runs one so where the command
        // leaves its flag off.
        let sqlite = self::sqlite();
        laid_out(&sqlite)
            .migrate(runner(&sqlite), list("app", &first))
            .unwrap()
            .start()
            .await
            .unwrap();
        let app = laid_out(&sqlite)
            .migrate(runner(&sqlite).out_of_order(true), list("app", &merged))
            .unwrap();
        let listed = &app.extension::<Migrating>().unwrap().lists()[0];
        let ran = listed.run(false).await.unwrap();
        let names: Vec<&str> = ran.ran.iter().map(|applied| applied.name.as_str()).collect();
        assert_eq!(names, ["tags", "pins"]);
    }

    #[test]
    fn a_list_of_a_history_given_twice_is_refused() {
        let sqlite = sqlite();
        let refused = App::new(())
            .migrate(runner(&sqlite), one("CREATE TABLE notes (id INTEGER);"))
            .unwrap()
            .migrate(runner(&sqlite), one("CREATE TABLE notes (id INTEGER);"))
            .unwrap_err();
        assert_eq!(
            refused,
            SetError::History {
                history: "app".to_owned()
            }
        );
    }

    #[test]
    fn an_application_given_no_list_keeps_none() {
        assert!(App::new(()).extension::<Migrating>().is_none());
    }
}
