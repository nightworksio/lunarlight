//! Bringing a database to the layout an application's migrations lead to,
//! once, however many copies of the application start together.
//!
//! The migrations that ran are recorded in the table `lunarlight_sql_migrations`,
//! one row for each, under the name of its list: its version, its name,
//! the checksum of its text, whether it finished, and when it ran by the
//! database's clock. Its layout is made through the store's own
//! [`migrate`], under the history `lunarlight-sql`, so that it can be changed
//! as any layout is.
//!
//! A runner takes the list's lease before it reads the record, and holds
//! it until the last migration is done: two copies of an application that
//! start together do not both run a migration, and the one that waits
//! finds them run when it takes the lease in turn. A migration is recorded
//! in the transaction that runs it, with its row written first, so even a
//! runner that kept on past its lease cannot run one twice: the second
//! write of the row is refused, and the runner finds it written.

use std::fmt;
use std::future::Future;
use std::time::Duration;

use lunarlight_clock::{Clock, Timer};
use lunarlight_said::Message;
use lunarlight_store::{
    Dialect, Held, Kv, Lease, Leases, MigrateError, Sql, Statement, StoreError, Taken, Value,
    migrate, scan,
};

use crate::database::{Database, SqlError};
use crate::messages;
use crate::migration::{Migration, Migrations};

/// Makes the table the migrations that ran are recorded in. Its name is
/// fixed and the list a row belongs to is a value, so no name a caller
/// gives is ever part of a statement. Both dialects read it alike, the
/// checksum is text of any length, which holds a SHA-256's 64 digits in
/// both, and the time a migration ran is the text the database writes its
/// clock as.
const LAYOUT: &str = "CREATE TABLE IF NOT EXISTS lunarlight_sql_migrations (history TEXT NOT NULL, version BIGINT NOT NULL, name TEXT NOT NULL, checksum TEXT NOT NULL, state TEXT NOT NULL, ran_at TEXT NOT NULL, PRIMARY KEY (history, version))";

/// The history the layout of `lunarlight_sql_migrations` is kept under, in the
/// store's own record.
const HISTORY: &str = "lunarlight-sql";

/// The record of the migrations of one list, in the order of their
/// versions.
const READ: &str = "SELECT version, name, checksum, state, ran_at FROM lunarlight_sql_migrations WHERE history = $1 ORDER BY version";

/// Records a migration, in the state the last parameter names.
const RECORD: &str = "INSERT INTO lunarlight_sql_migrations (history, version, name, checksum, state, ran_at) VALUES ($1, $2, $3, $4, $5, CURRENT_TIMESTAMP)";

/// Records a migration that was begun as finished, with the name and the
/// checksum it finished as.
const FINISH: &str = "UPDATE lunarlight_sql_migrations SET state = $1, name = $2, checksum = $3, ran_at = CURRENT_TIMESTAMP WHERE history = $4 AND version = $5 AND state = $6";

/// Forgets a migration that was begun and did not finish.
const FORGET: &str =
    "DELETE FROM lunarlight_sql_migrations WHERE history = $1 AND version = $2 AND state = $3";

/// The state of a migration that finished.
const DONE: &str = "done";

/// The state of a migration that was begun and has not finished.
const STARTED: &str = "started";

/// How long a runner waits for another to let the lease go, unless it is
/// told otherwise.
const PATIENCE: Duration = Duration::from_secs(600);

/// How long a runner waits between two asks for the lease, unless it is
/// told otherwise.
const POLL: Duration = Duration::from_secs(2);

/// The shortest wait between two asks, so that a runner that waits lets
/// time pass.
const LEAST_POLL: Duration = Duration::from_millis(1);

/// What a failed migration leaves of what it changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Ddl {
    /// The transaction it ran in is rolled back whole, a table it made
    /// among it, so nothing of it is kept and it is tried again from its
    /// start. Postgres and SQLite do so, and so does every backend over
    /// them that the store has.
    #[default]
    Transactional,
    /// What it changed before the statement that failed may be kept, as
    /// it is in a database that commits each change of a layout as it
    /// makes it. Its row is written before it runs, and finished after;
    /// one that fails is left begun, and no migration runs again until
    /// someone looks at what it left and [`repairs`](Migrator::repair) it.
    Kept,
}

/// What is done to a migration that was begun and did not finish, once
/// someone has looked at what it left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Repair {
    /// What it changed was taken back by hand: it is forgotten, and runs
    /// again from its start.
    Undone,
    /// What it was to change was finished by hand: it is recorded as done,
    /// with its text as the program has it.
    Done,
}

impl Repair {
    /// Its name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Undone => "undone",
            Self::Done => "done",
        }
    }
}

/// Where a migration stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum State {
    /// It ran, as the program has it.
    Done,
    /// It has not run, and runs next.
    Pending,
    /// It was begun and did not finish, and waits to be repaired.
    Unfinished,
    /// It ran, and its name or its text is not the program's.
    Changed,
    /// It ran, and the program does not list it: a newer program ran it.
    Unlisted,
    /// It has not run, and one after it has: it was added below the last
    /// that ran. It stands so until it runs, which it does only where its
    /// runner is told to run such a one ([`Migrator::out_of_order`]).
    OutOfOrder,
}

impl State {
    /// Its name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Pending => "pending",
            Self::Unfinished => "unfinished",
            Self::Changed => "changed",
            Self::Unlisted => "unlisted",
            Self::OutOfOrder => "out_of_order",
        }
    }
}

/// A migration of a list, or of the record, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Entry {
    /// Its version.
    pub version: i64,
    /// Its name, as the program has it where it lists it, and as it was
    /// recorded where it does not.
    pub name: String,
    /// Where it stands.
    pub state: State,
    /// When it ran, or was begun, by the database's clock, in the
    /// database's words, where it did.
    pub ran_at: Option<String>,
}

/// A migration that a run ran.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Applied {
    /// Its version.
    pub version: i64,
    /// Its name.
    pub name: String,
}

impl Applied {
    /// The migration `version`, named `name`, as a run answers that it ran
    /// it: for a caller that sets one beside what a run answered.
    #[must_use]
    pub fn new(version: i64, name: impl Into<String>) -> Self {
        Self {
            version,
            name: name.into(),
        }
    }
}

/// What a run came to.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Migrated {
    /// The migrations this run ran, in order: none where every one had
    /// run.
    pub ran: Vec<Applied>,
    /// How many runners in a row let the lease lapse before this one took
    /// it: none where the last let it go. A runner that stopped while it
    /// held the lease stopped in a migration, which was rolled back or was
    /// left begun, as [`Ddl`] says.
    pub lapses: u32,
}

impl Migrated {
    /// A run that ran `ran`, in order, after `lapses` runners in a row let
    /// the lease lapse: for a caller that sets one beside what a run
    /// answered.
    #[must_use]
    pub const fn new(ran: Vec<Applied>, lapses: u32) -> Self {
        Self { ran, lapses }
    }
}

/// Why migrations did not run, or were not read.
///
/// A run stops at the first migration it cannot run, and those it ran
/// before are kept: each kind that can stop a run midway carries them, as
/// `ran`, so that what a run did is known where it failed as well as where
/// it succeeded. [`ran`](Self::ran) reads them of any kind. They are a
/// boxed slice, which keeps the error small, as every call of a runner
/// answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MigrationError {
    /// The table `lunarlight_sql_migrations` could not be made.
    Layout(MigrateError),
    /// The record or the lease could not be read or written.
    Unreached {
        /// Why.
        error: StoreError,
        /// The migrations the run ran before, in order.
        ran: Box<[Applied]>,
    },
    /// The table `lunarlight_sql_migrations` holds a row that records no migration.
    Foreign {
        /// The migrations the run ran before, in order.
        ran: Box<[Applied]>,
    },
    /// Another runner held the lease past the patience given.
    Busy {
        /// The runner that held it last, where one was seen.
        holder: Option<String>,
    },
    /// The lease's key holds something other than a lease.
    LeaseForeign,
    /// The lease was taken over while the migrations ran: this runner
    /// held it past its lifetime. What ran before is recorded.
    LeaseLost {
        /// The migrations the run ran before, in order.
        ran: Box<[Applied]>,
    },
    /// A migration that ran was changed since: its name or its text is not
    /// what ran.
    Changed {
        /// Its version.
        version: i64,
        /// Its name, as the program has it.
        name: String,
        /// The migrations the run ran before, in order: a migration found
        /// changed as a run writes it was run by another runner meanwhile.
        ran: Box<[Applied]>,
    },
    /// A migration ran that the program does not list.
    Unlisted {
        /// Its version.
        version: i64,
        /// Its name, as it was recorded.
        name: String,
    },
    /// A migration has not run, and one after it has.
    OutOfOrder {
        /// Its version.
        version: i64,
        /// Its name.
        name: String,
    },
    /// A migration was begun and did not finish.
    Unfinished {
        /// Its version.
        version: i64,
        /// Its name.
        name: String,
        /// The migrations the run ran before, in order: a migration found
        /// begun as a run writes it was begun by another runner meanwhile.
        ran: Box<[Applied]>,
    },
    /// A migration begins or ends a transaction of its own.
    Control {
        /// Its version.
        version: i64,
        /// Its name.
        name: String,
    },
    /// A migration failed.
    Failed {
        /// Its version.
        version: i64,
        /// Its name.
        name: String,
        /// What of it the database kept, as far as is known.
        kept: Kept,
        /// Why it failed.
        error: Box<StoreError>,
        /// The migrations the run ran before it, in order, which are kept.
        ran: Box<[Applied]>,
    },
    /// The list has no migration of the version a repair names.
    Missing {
        /// The version.
        version: i64,
    },
}

/// What the database kept of a migration that failed.
///
/// A migration that runs in one transaction with its row of the record is
/// kept whole or not at all, and the record, read after, tells which. A
/// connection that broke as the transaction ended may break the read as
/// well, and then neither is known: saying nothing was kept would have an
/// operator run again, or mend by hand, a migration that is done.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kept {
    /// Nothing of it: the record, read after, holds nothing of it.
    Nothing,
    /// What it changed before it failed may be: it ran outside one
    /// transaction, and is recorded as begun.
    Begun,
    /// Not known: the record could not be read after it failed, for this
    /// reason of the store's. The next run reads the record again, and
    /// finds it done or runs it.
    Unknown(Box<StoreError>),
}

impl MigrationError {
    /// The kind of the error, in `snake_case`: the name a caller matches,
    /// whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Layout(_) => "layout",
            Self::Unreached { .. } => "unreached",
            Self::Foreign { .. } => "foreign",
            Self::Busy { .. } => "busy",
            Self::LeaseForeign => "lease_foreign",
            Self::LeaseLost { .. } => "lease_lost",
            Self::Changed { .. } => "changed",
            Self::Unlisted { .. } => "unlisted",
            Self::OutOfOrder { .. } => "out_of_order",
            Self::Unfinished { .. } => "unfinished",
            Self::Control { .. } => "control",
            Self::Failed { .. } => "failed",
            Self::Missing { .. } => "missing",
        }
    }

    /// The migrations the run ran before it stopped, in order, which are
    /// kept: none where it stopped before the first, and none of an error
    /// of a status or a repair, which run none.
    #[must_use]
    pub fn ran(&self) -> &[Applied] {
        match self {
            Self::Unreached { ran, .. }
            | Self::Foreign { ran }
            | Self::LeaseLost { ran }
            | Self::Changed { ran, .. }
            | Self::Unfinished { ran, .. }
            | Self::Failed { ran, .. } => ran,
            _ => &[],
        }
    }

    /// The error, of a run that ran `applied` before it stopped.
    fn after(mut self, applied: Vec<Applied>) -> Self {
        match &mut self {
            Self::Unreached { ran, .. }
            | Self::Foreign { ran }
            | Self::LeaseLost { ran }
            | Self::Changed { ran, .. }
            | Self::Unfinished { ran, .. }
            | Self::Failed { ran, .. } => *ran = applied.into_boxed_slice(),
            _ => {}
        }
        self
    }
}

/// The error of a record or a lease that could not be read or written,
/// before a run ran any migration.
fn unreached(error: StoreError) -> MigrationError {
    MigrationError::Unreached {
        error,
        ran: Box::default(),
    }
}

/// The error of a record that holds a row that records no migration,
/// before a run ran any.
fn foreign() -> MigrationError {
    MigrationError::Foreign {
        ran: Box::default(),
    }
}

impl MigrationError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Layout(error) => messages::migration_layout(error),
            Self::Unreached { error, .. } => messages::migration_unreached(error),
            Self::Foreign { .. } => messages::migration_foreign(),
            Self::Busy { holder } => match holder {
                Some(holder) => messages::migration_busy(holder),
                None => messages::migration_busy_unnamed(),
            },
            Self::LeaseForeign => messages::migration_lease_foreign(),
            Self::LeaseLost { .. } => messages::migration_lease_lost(),
            Self::Changed { version, name, .. } => messages::migration_changed(*version, name),
            Self::Unlisted { version, name } => messages::migration_unlisted(*version, name),
            Self::OutOfOrder { version, name } => messages::migration_out_of_order(*version, name),
            Self::Unfinished { version, name, .. } => {
                messages::migration_unfinished(*version, name)
            }
            Self::Control { version, name } => messages::migration_control(*version, name),
            Self::Failed {
                version,
                name,
                kept,
                error,
                ..
            } => match kept {
                Kept::Nothing => messages::migration_failed_undone(*version, name, &**error),
                Kept::Begun => messages::migration_failed_begun(*version, name, &**error),
                Kept::Unknown(read) => {
                    messages::migration_failed_unknown(*version, name, &**error, &**read)
                }
            },
            Self::Missing { version } => messages::migration_missing(*version),
        }
    }
}

lunarlight_said::says!(MigrationError);

impl std::error::Error for MigrationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Layout(layout) => Some(layout as &(dyn std::error::Error + 'static)),
            Self::Unreached { error, .. } => Some(error),
            Self::Failed { error, .. } => Some(&**error),
            _ => None,
        }
    }
}

/// A migration as the table records it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Recorded {
    version: i64,
    name: String,
    checksum: String,
    state: String,
    ran_at: String,
}

/// The statement `sql`, one of this module's own, which changes rows, with
/// its parameters named as `dialect` names them. Its text is fixed and
/// names as many parameters as it is given, so it is not checked as an
/// application's is.
fn own(dialect: Dialect, sql: &str, params: Vec<Value>) -> Statement {
    Statement::change(scan::numbered(sql, dialect).0, params)
}

/// Where each migration of `migrations` and of `recorded` stands, in the
/// order of their versions.
fn planned(migrations: &Migrations, recorded: &[Recorded]) -> Result<Vec<Entry>, MigrationError> {
    let mut entries = Vec::new();
    for row in recorded {
        let listed = migrations.get(row.version);
        let state = match (row.state.as_str(), listed) {
            (state, _) if state != DONE && state != STARTED => return Err(foreign()),
            (_, None) => State::Unlisted,
            (STARTED, Some(_)) => State::Unfinished,
            (_, Some(migration))
                if migration.name() != row.name || migration.checksum() != row.checksum =>
            {
                State::Changed
            }
            _ => State::Done,
        };
        entries.push(Entry {
            version: row.version,
            name: listed.map_or_else(|| row.name.clone(), |migration| migration.name().to_owned()),
            state,
            ran_at: Some(row.ran_at.clone()),
        });
    }
    for migration in migrations.list() {
        if recorded
            .iter()
            .all(|row| row.version != migration.version())
        {
            entries.push(Entry {
                version: migration.version(),
                name: migration.name().to_owned(),
                state: State::Pending,
                ran_at: None,
            });
        }
    }
    entries.sort_by_key(|entry| entry.version);
    // One that has not run, below one that has, was added after that one
    // ran: from the last down, each is pending until a recorded one is met.
    let mut later_ran = false;
    for entry in entries.iter_mut().rev() {
        if entry.ran_at.is_some() {
            later_ran = true;
        } else if later_ran {
            entry.state = State::OutOfOrder;
        }
    }
    Ok(entries)
}

/// What comes of `migration` where writing it failed and `row` is what the
/// record holds of it, read after: `Ok(ours)` where it is done as it is
/// written, which is whether this runner counts it as its own.
///
/// A row begun is a migration whose statements are not known to have run,
/// whoever began it: another runner whose lease outlived this one's may be
/// running it, or this runner's own row was kept and its answer lost. The
/// run stops there, as it would at the next start, until it is repaired. A
/// row done as other text is a migration changed since it ran.
fn settled(row: &Recorded, migration: &Migration, ours: bool) -> Result<bool, MigrationError> {
    let (version, name, ran) = (
        migration.version(),
        migration.name().to_owned(),
        Box::default(),
    );
    match row.state.as_str() {
        STARTED => Err(MigrationError::Unfinished { version, name, ran }),
        DONE if row.name == name && row.checksum == migration.checksum() => Ok(ours),
        DONE => Err(MigrationError::Changed { version, name, ran }),
        _ => Err(foreign()),
    }
}

/// Why no migration runs while `entry` stands as it does, or `None` where
/// it is done or runs next: one out of order runs next where
/// `out_of_order` lets it.
fn refusal(entry: &Entry, out_of_order: bool) -> Option<MigrationError> {
    let (version, name, ran) = (entry.version, entry.name.clone(), Box::default());
    match entry.state {
        State::Done | State::Pending => None,
        State::OutOfOrder if out_of_order => None,
        State::Unfinished => Some(MigrationError::Unfinished { version, name, ran }),
        State::Changed => Some(MigrationError::Changed { version, name, ran }),
        State::Unlisted => Some(MigrationError::Unlisted { version, name }),
        State::OutOfOrder => Some(MigrationError::OutOfOrder { version, name }),
    }
}

/// What runs an application's migrations: over its database, under a lease
/// of its key-value store, waiting through its timer while another runner
/// holds the lease.
///
/// The lease is the one [`Leases`] keeps under the name of each list, so
/// that the lists of one database are run each by one runner and side by
/// side. The lifetime the leases are made with is longer than the longest
/// migration, since a runner renews its lease only between two; and the
/// time a runner waits, its patience, is longer than that lifetime, so a
/// runner that stopped while it held the lease is waited out, and its
/// lease taken over.
///
/// Both what a program runs as it starts and a command an operator types
/// call [`run`](Self::run); [`status`](Self::status) and
/// [`repair`](Self::repair) are a command's.
///
/// The runner lays out its own record, the table `lunarlight_sql_migrations`, and
/// not the store its leases are kept in, which is another's to lay out:
/// where that is a table of the database, as an `SqlKv` keeps, its
/// `lay_out` runs before the first run, or the lease cannot be taken and
/// the run fails as [`MigrationError::Unreached`].
///
/// It clones where its database, its store, its clock and its timer do,
/// so that an application keeps one runner for its start and for a
/// command alike: a clone is the one runner, told the same, over the one
/// database.
#[derive(Clone)]
pub struct Migrator<S, K, C, T> {
    database: Database<S>,
    leases: Leases<K, C>,
    timer: T,
    holder: String,
    patience: Duration,
    poll: Duration,
    ddl: Ddl,
    out_of_order: bool,
}

/// Neither the database, the store nor the timer is shown.
impl<S, K, C, T> fmt::Debug for Migrator<S, K, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Migrator")
            .field("leases", &self.leases)
            .field("holder", &self.holder)
            .field("patience", &self.patience)
            .field("poll", &self.poll)
            .field("ddl", &self.ddl)
            .field("out_of_order", &self.out_of_order)
            .finish_non_exhaustive()
    }
}

impl<S: Sql, K: Kv, C: Clock, T: Timer> Migrator<S, K, C, T> {
    /// The runner `holder`, which migrates `sql` under the leases of
    /// `leases`, and waits through `timer`. It waits ten minutes for the
    /// lease at most, asking every two seconds, takes the database's DDL to
    /// be [`Ddl::Transactional`], and runs no migration out of order.
    ///
    /// `holder` names this runner to the others, so it is one name for
    /// each copy of the program: a host's name, or the instance's.
    #[must_use]
    pub fn new(sql: S, leases: Leases<K, C>, timer: T, holder: impl Into<String>) -> Self {
        Self {
            database: Database::new(sql),
            leases,
            timer,
            holder: holder.into(),
            patience: PATIENCE,
            poll: POLL,
            ddl: Ddl::Transactional,
            out_of_order: false,
        }
    }

    /// The runner, which waits `patience` for the lease at most: no time
    /// at all, where it does not wait.
    #[must_use]
    pub fn patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// The runner, which waits `poll` between two asks for the lease, and
    /// a millisecond at least.
    #[must_use]
    pub fn poll(mut self, poll: Duration) -> Self {
        self.poll = poll.max(LEAST_POLL);
        self
    }

    /// The runner, which takes the database's DDL to be as `ddl` says.
    #[must_use]
    pub fn ddl(mut self, ddl: Ddl) -> Self {
        self.ddl = ddl;
        self
    }

    /// The runner, which runs a migration that has not run below one that
    /// has where `run` is `true`, in the order of the versions with the
    /// others that have not run, and refuses to run any while one stands
    /// so where it is `false`, as it does unless it is told.
    ///
    /// A migration below the last that ran was most often written beside
    /// it, on a branch that was merged after: run as it is, it changes a
    /// layout that later migrations have changed already, so whether it
    /// may is the application's to say, as one that checked it does. Where
    /// it is told, [`status`](Self::status) still names such a migration
    /// [`State::OutOfOrder`] until it runs.
    #[must_use]
    pub fn out_of_order(mut self, run: bool) -> Self {
        self.out_of_order = run;
        self
    }

    /// Where each migration of `migrations`, and each that the record holds
    /// under its history, stands, in the order of their versions. Nothing
    /// runs, and no lease is taken.
    ///
    /// # Errors
    ///
    /// [`MigrationError::Layout`] where the table could not be made,
    /// [`MigrationError::Unreached`] where it could not be read, and
    /// [`MigrationError::Foreign`] where it holds a row that records no
    /// migration.
    pub async fn status(&self, migrations: &Migrations) -> Result<Vec<Entry>, MigrationError> {
        self.laid_out().await?;
        let recorded = self.recorded(migrations.history()).await?;
        planned(migrations, &recorded)
    }

    /// Runs each migration of `migrations` that has not run, in the order
    /// of their versions, under the lease of its list, and answers which
    /// it ran. Where it stops, its error names those it ran before, which
    /// are kept ([`MigrationError::ran`]).
    ///
    /// Nothing runs where a migration that ran was changed, where one ran
    /// that the program does not list, where one that has not run is below
    /// one that has, unless the runner is told to run it
    /// ([`out_of_order`](Self::out_of_order)), where one was begun and did
    /// not finish, or where one begins or ends a transaction of its own. Each runs in a transaction
    /// of its own, with its row: one that fails stops the run, and those
    /// before it are kept.
    ///
    /// # Errors
    ///
    /// As [`MigrationError`] says.
    pub async fn run(&self, migrations: &Migrations) -> Result<Migrated, MigrationError> {
        let lease = self.leases.lease(migrations.history());
        let held = self.taken(&lease).await?;
        let lapses = held.lapses();
        let (held, ran) = self.migrating(&lease, held, migrations).await;
        if let Some(held) = held {
            // A lease that is not let go lapses at its time all the same,
            // and what the migrations did is recorded either way, so a
            // release that fails fails nothing they did.
            drop(lease.release(held).await);
        }
        Ok(Migrated { ran: ran?, lapses })
    }

    /// Repairs the migration `version` of `migrations`, which was begun and
    /// did not finish, as `repair` says, under the lease of its list, and
    /// answers whether it was one: `false` where the record holds no such
    /// migration, and nothing changed.
    ///
    /// # Errors
    ///
    /// [`MigrationError::Missing`] where a migration is repaired as done
    /// that the list does not have, and as [`run`](Self::run) for the
    /// lease and the record.
    pub fn repair(
        &self,
        migrations: &Migrations,
        version: i64,
        repair: Repair,
    ) -> impl Future<Output = Result<bool, MigrationError>> + Send {
        let dialect = self.database.dialect();
        let history = migrations.history();
        let statement = match repair {
            Repair::Undone => Ok(own(
                dialect,
                FORGET,
                vec![history.into(), version.into(), STARTED.into()],
            )),
            Repair::Done => migrations
                .get(version)
                .map(|migration| {
                    own(
                        dialect,
                        FINISH,
                        vec![
                            DONE.into(),
                            migration.name().into(),
                            migration.checksum().into(),
                            history.into(),
                            version.into(),
                            STARTED.into(),
                        ],
                    )
                })
                .ok_or(MigrationError::Missing { version }),
        };
        async move {
            let statement = statement?;
            let lease = self.leases.lease(history);
            let held = self.taken(&lease).await?;
            let repaired = match self.laid_out().await {
                Ok(()) => self
                    .database
                    .sql()
                    .transaction(vec![statement])
                    .await
                    .map(|answers| answers.iter().any(|answer| answer.changed > 0))
                    .map_err(unreached),
                Err(error) => Err(error),
            };
            // As a run's: a lease that is not let go lapses all the same.
            drop(lease.release(held).await);
            repaired
        }
    }

    /// The lease, once it is held, waiting while another holds it.
    async fn taken(&self, lease: &Lease<&K, &C>) -> Result<Held, MigrationError> {
        let mut waited = Duration::ZERO;
        let mut holder = None;
        loop {
            match lease.take(&self.holder).await.map_err(unreached)? {
                Taken::Held(held) => return Ok(held),
                Taken::Foreign => return Err(MigrationError::LeaseForeign),
                Taken::Busy { holder: other, .. } => holder = Some(other),
                Taken::Lost => {}
            }
            let left = self.patience.saturating_sub(waited);
            if left.is_zero() {
                return Err(MigrationError::Busy { holder });
            }
            let wait = self.poll.min(left);
            self.timer.sleep(wait).await;
            waited = waited.saturating_add(wait);
        }
    }

    /// Runs each pending migration of `migrations` while `held` is held,
    /// renewing it before each, and answers the lease where it is still
    /// held, with the migrations that ran.
    async fn migrating(
        &self,
        lease: &Lease<&K, &C>,
        held: Held,
        migrations: &Migrations,
    ) -> (Option<Held>, Result<Vec<Applied>, MigrationError>) {
        let pending = match self.pending(migrations).await {
            Ok(pending) => pending,
            Err(error) => return (Some(held), Err(error)),
        };
        let mut held = held;
        let mut ran = Vec::new();
        for migration in pending {
            held = match lease.renew(&held).await {
                Ok(Some(renewed)) => renewed,
                Ok(None) => {
                    let ran = ran.into_boxed_slice();
                    return (None, Err(MigrationError::LeaseLost { ran }));
                }
                Err(error) => return (Some(held), Err(unreached(error).after(ran))),
            };
            match self.applied(migrations.history(), migration).await {
                Ok(true) => ran.push(Applied {
                    version: migration.version(),
                    name: migration.name().to_owned(),
                }),
                Ok(false) => {}
                Err(error) => return (Some(held), Err(error.after(ran))),
            }
        }
        (Some(held), Ok(ran))
    }

    /// The migrations of `migrations` that run next, in order, or why none
    /// runs.
    async fn pending<'a>(
        &self,
        migrations: &'a Migrations,
    ) -> Result<Vec<&'a Migration>, MigrationError> {
        self.laid_out().await?;
        let recorded = self.recorded(migrations.history()).await?;
        let entries = planned(migrations, &recorded)?;
        let out_of_order = self.out_of_order;
        if let Some(refused) = entries
            .iter()
            .find_map(|entry| refusal(entry, out_of_order))
        {
            return Err(refused);
        }
        let dialect = self.database.dialect();
        let pending: Vec<&Migration> = migrations
            .list()
            .iter()
            .filter(|migration| {
                recorded
                    .iter()
                    .all(|row| row.version != migration.version())
            })
            .collect();
        let controlling = pending.iter().find(|migration| {
            let statements = migration.statements(dialect);
            statements
                .iter()
                .any(|statement| scan::controls(statement, dialect))
        });
        if let Some(migration) = controlling {
            return Err(MigrationError::Control {
                version: migration.version(),
                name: migration.name().to_owned(),
            });
        }
        Ok(pending)
    }

    /// Runs `migration` of the list `history`, and answers whether it ran
    /// here: `false` where another runner ran it first, as far as the
    /// record tells.
    async fn applied(&self, history: &str, migration: &Migration) -> Result<bool, MigrationError> {
        let sql = self.database.sql();
        let dialect = sql.dialect();
        let statements: Vec<Statement> = migration
            .statements(dialect)
            .into_iter()
            .map(|statement| Statement::change(statement, Vec::new()))
            .collect();
        let row = |state: &str| {
            own(
                dialect,
                RECORD,
                vec![
                    history.into(),
                    migration.version().into(),
                    migration.name().into(),
                    migration.checksum().into(),
                    state.into(),
                ],
            )
        };
        let failed = |error: StoreError, kept| MigrationError::Failed {
            version: migration.version(),
            name: migration.name().to_owned(),
            kept,
            error: Box::new(error),
            ran: Box::default(),
        };
        match self.ddl {
            Ddl::Transactional => {
                // Writing the row comes first: a second runner waits there,
                // and has changed no table when it is refused.
                let mut all = vec![row(DONE)];
                all.extend(statements);
                let Err(error) = sql.transaction(all).await else {
                    return Ok(true);
                };
                // A connection may have broken after the database kept
                // it, and another runner whose lease outlived this one's
                // may have run it first; the two cannot be told apart, and
                // in each it is done while this run holds the lease. What
                // is recorded tells both from a migration that failed, and
                // a record that cannot be read tells neither. A record
                // that holds a row of no migration is that error, which
                // the next run meets as well.
                match self.record_of(history, migration.version()).await {
                    Ok(Some(row)) => settled(&row, migration, true),
                    Ok(None) => Err(failed(error, Kept::Nothing)),
                    Err(MigrationError::Unreached { error: read, .. }) => {
                        Err(failed(error, Kept::Unknown(Box::new(read))))
                    }
                    Err(other) => Err(other),
                }
            }
            Ddl::Kept => {
                if let Err(error) = sql.transaction(vec![row(STARTED)]).await {
                    // Another runner may have run it first, which is done,
                    // or begun it, which is not known to be; and this
                    // runner's own row may have been kept with its answer
                    // lost, which is begun as well. A record that cannot
                    // be read tells none of them, and the write's error is
                    // the one told.
                    return match self.record_of(history, migration.version()).await {
                        Ok(Some(row)) => settled(&row, migration, false),
                        Ok(None) | Err(_) => Err(unreached(error)),
                    };
                }
                let finish = own(
                    dialect,
                    FINISH,
                    vec![
                        DONE.into(),
                        migration.name().into(),
                        migration.checksum().into(),
                        history.into(),
                        migration.version().into(),
                        STARTED.into(),
                    ],
                );
                let mut all = statements;
                all.push(finish);
                match sql.transaction(all).await {
                    Ok(_) => Ok(true),
                    Err(error) => Err(failed(error, Kept::Begun)),
                }
            }
        }
    }

    /// What the record holds of the migration `version` of `history`, or
    /// `None` where it holds nothing of it, and the error of a record that
    /// cannot be read, which is not the same as one that holds nothing.
    async fn record_of(
        &self,
        history: &str,
        version: i64,
    ) -> Result<Option<Recorded>, MigrationError> {
        let recorded = self.recorded(history).await?;
        Ok(recorded.into_iter().find(|row| row.version == version))
    }

    /// Makes the table `lunarlight_sql_migrations` where it is not made.
    async fn laid_out(&self) -> Result<(), MigrationError> {
        let layout = [lunarlight_store::Migration::new(
            "the record of the migrations that ran",
            [LAYOUT],
        )];
        migrate(self.database.sql(), HISTORY, &layout)
            .await
            .map(|_ran| ())
            .map_err(MigrationError::Layout)
    }

    /// The migrations of `history` that the table records, in the order of
    /// their versions.
    async fn recorded(&self, history: &str) -> Result<Vec<Recorded>, MigrationError> {
        let rows: Vec<(i64, String, String, String, String)> = self
            .database
            .rows(READ, (history,))
            .await
            .map_err(|error| match error {
                SqlError::Store(error) => unreached(error),
                _ => foreign(),
            })?;
        Ok(rows
            .into_iter()
            .map(|(version, name, checksum, state, ran_at)| Recorded {
                version,
                name,
                checksum,
                state,
                ran_at,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests;
