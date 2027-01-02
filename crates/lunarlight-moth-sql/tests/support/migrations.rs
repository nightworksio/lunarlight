//! An application's migrations over SQLite in memory, as the tests of the
//! crate and of the program's `migrate` commands both build them: one file,
//! which the program's tests reach by its path, so neither writes it again.

use std::sync::Arc;
use std::time::Duration;

use lunarlight_moth::App;
use lunarlight_moth_sql::AppSql;
use lunarlight_sql::{Migration, Migrations, Migrator};
use lunarlight_store::{Leases, SqlKv};
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::{StoppedClock, StoppedTimer};

/// The store of `lunarlight_kv` the leases are kept in.
pub const LEASES: &str = "leases";

/// A runner over SQLite in memory, whose leases are kept in its table.
pub type Runner = Migrator<Arc<SqliteSql>, SqlKv<Arc<SqliteSql>>, StoppedClock, StoppedTimer>;

/// A database in memory.
pub fn sqlite() -> Arc<SqliteSql> {
    Arc::new(SqliteSql::in_memory().unwrap())
}

/// A runner of `sqlite`, whose leases are kept in its table
/// `lunarlight_kv`, which the application lays out before its
/// migrations, and which nothing else does.
pub fn runner(sqlite: &Arc<SqliteSql>) -> Runner {
    let clock = StoppedClock::default();
    let kv = SqlKv::new(Arc::clone(sqlite), LEASES);
    let leases = Leases::new(
        kv,
        clock.clone(),
        vec!["migrations".to_owned()],
        Duration::from_secs(300),
    )
    .unwrap();
    Migrator::new(
        Arc::clone(sqlite),
        leases,
        StoppedTimer::new(&clock),
        "web-1",
    )
}

/// The application, laying out the leases' table of `sqlite` before its
/// migrations, as it starts and before each command.
pub fn laid_out(sqlite: &Arc<SqliteSql>) -> App<()> {
    let kv = SqlKv::new(Arc::clone(sqlite), LEASES);
    App::new(()).before_migrations(LEASES, move || {
        let kv = kv.clone();
        async move { kv.lay_out().await }
    })
}

/// The list `history` of `migrations`, each a version, a name and a
/// text.
pub fn list(history: &str, migrations: &[(i64, &str, &str)]) -> Migrations {
    let migrations = migrations
        .iter()
        .map(|(version, name, text)| Migration::new(*version, *name, *text).unwrap());
    Migrations::new(history, migrations).unwrap()
}
