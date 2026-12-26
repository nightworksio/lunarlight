//! A Moth application's migrations: run as it starts, before it serves,
//! and kept in it, so that a command runs, reads and repairs them through
//! the same runners without their being given twice.

use std::error::Error;
use std::fmt;
use std::future::Future;
use std::sync::Arc;

use lunarlight_clock::{Clock, Timer};
use lunarlight_moth::{App, Feature, Hold};
use lunarlight_port::Boxed;
use lunarlight_store::{Kv, Sql};

use crate::migration::{Migrations, SetError};
use crate::migrator::{Entry, Migrated, MigrationError, Migrator, Repair};

/// A fault of a step, its type forgotten.
type Fault = Box<dyn Error + Send + Sync + 'static>;

/// What an application gains with this crate: its migrations, run as it
/// starts, and kept in it for a command.
///
/// `app.migrate(migrator, migrations)` names a step of the application's
/// start, `migrations of` and the list's history, which runs
/// [`Migrator::run`] over the list once the host starts the application,
/// before it hands it a request. Of the copies of an application that
/// start together one runs them, under the list's lease, and the others
/// wait for it and find them run. A run that fails fails the start, its
/// [`MigrationError`] kept as the source of the start's error, and the
/// application serves nothing.
///
/// Each list an application keeps, its own and each part's with tables of
/// its own, is a step of its own, run in the order they are added.
///
/// The step takes the lease first, so the store the leases are kept in is
/// laid out before it runs: where that is a table of the database, as an
/// `SqlKv` keeps, by a step given with
/// [`before_migrations`](Self::before_migrations) before the list. A lease
/// that cannot be taken fails the start as
/// [`MigrationError::Unreached`].
///
/// Each list, with its runner, and each step before them is kept in the
/// application as well, as its [`Migrating`], read with
/// [`migrating`](Self::migrating): what a program's `migrate` commands run,
/// read and repair, without the application's starting, so that the
/// wiring is written once.
pub trait AppSql: Sized {
    /// The application, running `migrations` through `migrator` as it
    /// starts, and keeping both for a command.
    ///
    /// The runner is kept as it is given, and the start runs a clone of
    /// it: each clone is the one runner over the one database.
    ///
    /// # Errors
    ///
    /// [`SetError::History`] where the application was given a list of the
    /// same history before: the two would be run over one record, and a
    /// command could not tell them apart.
    fn migrate<S, K, C, T>(
        self,
        migrator: Migrator<S, K, C, T>,
        migrations: Migrations,
    ) -> Result<Self, SetError>
    where
        S: Sql + Clone + Send + 'static,
        K: Kv + Clone + Send + 'static,
        C: Clock + Clone + Send + 'static,
        T: Timer + Clone + Send + 'static;

    /// The application, running `work()` as the step `name` as it starts,
    /// in the order of its other steps, and keeping `work` for a command,
    /// which runs it before it reads a migration.
    ///
    /// It is what the migrations need of their database before they run,
    /// and is not theirs: the store their leases are kept in, laid out.
    /// `work` makes the step's future each time it is run, as a start and
    /// a command each run it once; what the future answers is dropped, and
    /// its error fails the start or the command.
    ///
    /// ```text
    /// let leases = host.kv("leases");
    /// let app = App::new(context)
    ///     .before_migrations("leases", move || {
    ///         let leases = leases.clone();
    ///         async move { leases.lay_out().await }
    ///     })
    ///     .migrate(migrator, migrations)?;
    /// ```
    #[must_use]
    fn before_migrations<F, W, R, E>(self, name: impl Into<String>, work: F) -> Self
    where
        F: Fn() -> W + Send + Sync + 'static,
        W: Future<Output = Result<R, E>> + Send + 'static,
        E: Error + Send + Sync + 'static;

    /// The lists it keeps and the steps before them: what a command runs,
    /// reads and repairs. None where it was given neither.
    fn migrating(&self) -> Option<&Migrating>;
}

impl<A: Send + Sync + 'static, Holding: Hold> AppSql for App<A, Holding> {
    fn migrate<S, K, C, T>(
        mut self,
        migrator: Migrator<S, K, C, T>,
        migrations: Migrations,
    ) -> Result<Self, SetError>
    where
        S: Sql + Clone + Send + 'static,
        K: Kv + Clone + Send + 'static,
        C: Clock + Clone + Send + 'static,
        T: Timer + Clone + Send + 'static,
    {
        let mut migrating = self.take_feature::<Migrating>().unwrap_or_default();
        let history = migrations.history();
        if migrating.lists.iter().any(|list| list.history() == history) {
            return Err(SetError::History {
                history: history.to_owned(),
            });
        }
        let listed = Listed {
            migrations: Arc::new(migrations),
            runner: Box::new(migrator),
        };
        let step = format!("migrations of {}", listed.history());
        let work = listed.run(false);
        migrating.lists.push(listed);
        Ok(self.keep(migrating).starting(step, work))
    }

    fn before_migrations<F, W, R, E>(mut self, name: impl Into<String>, work: F) -> Self
    where
        F: Fn() -> W + Send + Sync + 'static,
        W: Future<Output = Result<R, E>> + Send + 'static,
        E: Error + Send + Sync + 'static,
    {
        let name = name.into();
        // The start's future is made here, of the application's own error,
        // which the start keeps as its source as it is.
        let first = work();
        let step = Step::new(name.clone(), work);
        let mut migrating = self.take_feature::<Migrating>().unwrap_or_default();
        migrating.steps.push(step);
        self.keep(migrating).starting(name, first)
    }

    fn migrating(&self) -> Option<&Migrating> {
        self.feature::<Migrating>()
    }
}

/// The migrations an application runs as it starts: each step that runs
/// before them, and each list with the runner it runs through, in the
/// order they were given.
///
/// [`AppSql`] keeps it in the application, where a program's commands read
/// it with [`AppSql::migrating`]; an application given no list and no step
/// keeps none.
#[derive(Default)]
pub struct Migrating {
    steps: Vec<Step>,
    lists: Vec<Listed>,
}

/// It leaves its host nothing to run: the application's start runs each
/// step and each list.
impl Feature for Migrating {
    fn work(&self) -> Option<&'static str> {
        None
    }
}

/// The names of its steps and the histories of its lists: the runners are
/// theirs to show.
impl fmt::Debug for Migrating {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Migrating")
            .field("steps", &self.steps)
            .field("lists", &self.lists)
            .finish()
    }
}

impl Migrating {
    /// The steps that run before the migrations, in the order they were
    /// given.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The lists, in the order they were given, which is the order a start
    /// runs them in.
    #[must_use]
    pub fn lists(&self) -> &[Listed] {
        &self.lists
    }
}

/// A step that runs before the migrations, under its name: a start runs it
/// once, and so does a command.
pub struct Step {
    name: String,
    work: Box<dyn Fn() -> Boxed<'static, Result<(), Fault>> + Send + Sync>,
}

/// Its name alone: its work is the application's.
impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Step")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Step {
    /// The step `name`, whose future `work` makes, its answer dropped where
    /// it succeeds and its error kept where it fails.
    fn new<F, W, R, E>(name: String, work: F) -> Self
    where
        F: Fn() -> W + Send + Sync + 'static,
        W: Future<Output = Result<R, E>> + Send + 'static,
        E: Error + Send + Sync + 'static,
    {
        Self {
            name,
            work: Box::new(move || {
                let work = work();
                Box::pin(async move {
                    match work.await {
                        Ok(_) => Ok(()),
                        Err(fault) => Err(Box::new(fault) as Fault),
                    }
                })
            }),
        }
    }

    /// What the application calls it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The step run, once more: its own error where it fails.
    pub fn run(
        &self,
    ) -> impl Future<Output = Result<(), Box<dyn Error + Send + Sync + 'static>>> + Send + 'static
    {
        (self.work)()
    }
}

/// A list of migrations and the runner it runs through, the runner's types
/// forgotten.
///
/// Each of its futures runs a clone of the runner over the list, and owns
/// both: it borrows nothing, so a command runs it after the application is
/// gone, and it is `Send`, as the start step of [`AppSql::migrate`] is.
pub struct Listed {
    migrations: Arc<Migrations>,
    runner: Box<dyn Runner>,
}

/// Its history: the runner and the migrations' texts are not shown.
impl fmt::Debug for Listed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Listed")
            .field("history", &self.history())
            .finish_non_exhaustive()
    }
}

impl Listed {
    /// The list's history: its name.
    #[must_use]
    pub fn history(&self) -> &str {
        self.migrations.history()
    }

    /// The list's migrations.
    #[must_use]
    pub fn migrations(&self) -> &Migrations {
        &self.migrations
    }

    /// Runs each migration of the list that has not run, as
    /// [`Migrator::run`] does, and one out of order too where
    /// `out_of_order` is `true`. Where it is `false`, the runner runs one
    /// out of order as the application told it, as a flag left off turns
    /// nothing off.
    pub fn run(
        &self,
        out_of_order: bool,
    ) -> impl Future<Output = Result<Migrated, MigrationError>> + Send + 'static {
        self.runner
            .running(Arc::clone(&self.migrations), out_of_order)
    }

    /// Where each migration of the list stands, as [`Migrator::status`]
    /// says.
    pub fn status(
        &self,
    ) -> impl Future<Output = Result<Vec<Entry>, MigrationError>> + Send + 'static {
        self.runner.standing(Arc::clone(&self.migrations))
    }

    /// Repairs the migration `version` of the list as `repair` says, as
    /// [`Migrator::repair`] does.
    pub fn repair(
        &self,
        version: i64,
        repair: Repair,
    ) -> impl Future<Output = Result<bool, MigrationError>> + Send + 'static {
        self.runner
            .repairing(Arc::clone(&self.migrations), version, repair)
    }
}

/// A runner, its types forgotten: each call clones it into the future it
/// answers, which owns the clone and the list.
trait Runner: Send + Sync {
    /// Runs each migration of `migrations` that has not run, out of order
    /// too where `out_of_order` says so.
    fn running(
        &self,
        migrations: Arc<Migrations>,
        out_of_order: bool,
    ) -> Boxed<'static, Result<Migrated, MigrationError>>;

    /// Where each migration of `migrations` stands.
    fn standing(
        &self,
        migrations: Arc<Migrations>,
    ) -> Boxed<'static, Result<Vec<Entry>, MigrationError>>;

    /// Repairs the migration `version` of `migrations` as `repair` says.
    fn repairing(
        &self,
        migrations: Arc<Migrations>,
        version: i64,
        repair: Repair,
    ) -> Boxed<'static, Result<bool, MigrationError>>;
}

impl<S, K, C, T> Runner for Migrator<S, K, C, T>
where
    S: Sql + Clone + Send + 'static,
    K: Kv + Clone + Send + 'static,
    C: Clock + Clone + Send + 'static,
    T: Timer + Clone + Send + 'static,
{
    fn running(
        &self,
        migrations: Arc<Migrations>,
        out_of_order: bool,
    ) -> Boxed<'static, Result<Migrated, MigrationError>> {
        let migrator = if out_of_order {
            self.clone().out_of_order(true)
        } else {
            self.clone()
        };
        Box::pin(async move { migrator.run(&migrations).await })
    }

    fn standing(
        &self,
        migrations: Arc<Migrations>,
    ) -> Boxed<'static, Result<Vec<Entry>, MigrationError>> {
        let migrator = self.clone();
        Box::pin(async move { migrator.status(&migrations).await })
    }

    fn repairing(
        &self,
        migrations: Arc<Migrations>,
        version: i64,
        repair: Repair,
    ) -> Boxed<'static, Result<bool, MigrationError>> {
        let migrator = self.clone();
        Box::pin(async move { migrator.repair(&migrations, version, repair).await })
    }
}
