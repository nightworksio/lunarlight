//! An application's migrations, run over SQLite in memory as it starts:
//! once and before it serves, and a run that fails fails the start with
//! its error kept.

#[cfg(test)]
mod app {
    use std::error::Error as _;
    use std::future::{Future, ready};
    use std::sync::Arc;
    use std::time::Duration;

    use lunarlight_clock::Timer;
    use lunarlight_moth::App;
    use lunarlight_moth_sql::{AppSql, Database, Migration, MigrationError, Migrations, Migrator};
    use lunarlight_store::{Leases, SqlKv};
    use lunarlight_store_sqlite::Sqlite;
    use lunarlight_testkit::FakeClock;

    /// The store of `lunarlight_kv` the leases are kept in.
    const LEASES: &str = "leases";

    /// A timer that waits no time at all: no other runner holds the lease.
    struct Prompt;

    impl Timer for Prompt {
        fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
            ready(())
        }
    }

    type Runner = Migrator<Arc<Sqlite>, SqlKv<Arc<Sqlite>>, FakeClock, Prompt>;

    /// A database in memory, with the table its leases are kept in, and a
    /// runner of it.
    async fn database() -> (Arc<Sqlite>, Runner) {
        let sqlite = Arc::new(Sqlite::in_memory().unwrap());
        let kv = SqlKv::new(Arc::clone(&sqlite), LEASES);
        kv.lay_out().await.unwrap();
        let lifetime = Duration::from_secs(300);
        let leases = Leases::new(
            kv,
            FakeClock::default(),
            vec!["migrations".to_owned()],
            lifetime,
        );
        let runner = Migrator::new(Arc::clone(&sqlite), leases.unwrap(), Prompt, "web-1");
        (sqlite, runner)
    }

    /// The list `app` of `text`, its one migration.
    fn list(text: &str) -> Migrations {
        Migrations::new("app", [Migration::new(1, "notes", text).unwrap()]).unwrap()
    }

    #[tokio::test]
    async fn an_application_runs_its_migrations_as_it_starts() {
        let (sqlite, runner) = database().await;
        let app = App::new(()).migrate(runner, list("CREATE TABLE notes (id INTEGER);"));
        let app = app.start().await.unwrap();
        let rows: Vec<(i64, String)> = Database::new(&*sqlite)
            .rows(
                "SELECT version, state FROM moth_migrations WHERE history = $1",
                ("app",),
            )
            .await
            .unwrap();
        assert_eq!(rows, [(1, "done".to_owned())]);
        // Started, it has no step left, and runs none again.
        assert!(app.start().await.is_ok());
    }

    #[tokio::test]
    async fn a_run_that_fails_fails_the_start_with_its_error_kept() {
        let (_, runner) = database().await;
        let app = App::new(()).migrate(runner, list("INSERT INTO nowhere VALUES (1);"));
        let failed = app.start().await.unwrap_err();
        assert_eq!(failed.step(), "migrations of app");
        let source = failed.source().unwrap();
        let migration = source.downcast_ref::<MigrationError>().unwrap();
        assert_eq!(migration.kind(), "failed");
    }
}
