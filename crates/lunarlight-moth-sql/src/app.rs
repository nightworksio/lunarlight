//! A Moth application's migrations, run as it starts, before it serves.

use lunarlight_clock::{Clock, Timer};
use lunarlight_moth::App;
use lunarlight_store::{Kv, Sql};

use crate::migration::Migrations;
use crate::migrator::Migrator;

/// What an application gains with this crate: its migrations, run as it
/// starts.
///
/// `app.migrate(migrator, migrations)` names a step of the application's
/// start, `migrations of` and the list's history, which runs
/// [`Migrator::run`] over the list once the host starts the application,
/// before it hands it a request. Of the copies of an application that
/// start together one runs them, under the list's lease, and the others
/// wait for it and find them run. A run that fails fails the start, its
/// [`MigrationError`](crate::MigrationError) kept as the source of the
/// start's error, and the application serves nothing.
///
/// Each list an application keeps, its own and each part's with tables of
/// its own, is a step of its own, run in the order they are added.
///
/// The step takes the lease first, so the store the leases are kept in is
/// laid out before it runs: where that is a table of the database, as an
/// `SqlKv` keeps, by a step added before this one that calls its
/// `lay_out`. A lease that cannot be taken fails the start as
/// [`MigrationError::Unreached`](crate::MigrationError::Unreached).
pub trait AppSql: Sized {
    /// The application, running `migrations` through `migrator` as it
    /// starts.
    #[must_use]
    fn migrate<S, K, C, T>(self, migrator: Migrator<S, K, C, T>, migrations: Migrations) -> Self
    where
        S: Sql + Send + 'static,
        K: Kv + Send + 'static,
        C: Clock + Send + 'static,
        T: Timer + Send + 'static;
}

impl<A: Send + Sync + 'static> AppSql for App<A> {
    fn migrate<S, K, C, T>(self, migrator: Migrator<S, K, C, T>, migrations: Migrations) -> Self
    where
        S: Sql + Send + 'static,
        K: Kv + Send + 'static,
        C: Clock + Send + 'static,
        T: Timer + Send + 'static,
    {
        let step = format!("migrations of {}", migrations.history());
        self.starting(step, async move { migrator.run(&migrations).await })
    }
}
