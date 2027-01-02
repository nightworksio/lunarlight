//! Why a list of migrations is not run, or stopped.

use lunarlight_said::Message;
use lunarlight_store::{MigrateError, StoreError};

use super::Applied;
use crate::messages;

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
    /// A migration was begun and is not recorded as done: the runner that
    /// began it stopped halfway, or is running it still, past a lease that
    /// lapsed meanwhile. It is repaired once no runner runs it.
    Unfinished {
        /// Its version.
        version: i64,
        /// Its name.
        name: String,
        /// The migrations the run ran before, in order: a migration found
        /// begun as a run writes it was begun by another runner meanwhile.
        ran: Box<[Applied]>,
    },
    /// A migration ran to its end, and the row that says it was begun was let
    /// go of meanwhile, as a [`repair`](super::Migrator::repair) as undone
    /// does: nothing records that it ran, and the next run runs it again over
    /// what this one changed.
    Moved {
        /// Its version.
        version: i64,
        /// Its name.
        name: String,
        /// The migrations the run ran before it, in order.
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
            Self::Moved { .. } => "moved",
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
            | Self::Moved { ran, .. }
            | Self::Failed { ran, .. } => ran,
            _ => &[],
        }
    }

    /// The error, of a run that ran `applied` before it stopped.
    pub(super) fn after(mut self, applied: Vec<Applied>) -> Self {
        match &mut self {
            Self::Unreached { ran, .. }
            | Self::Foreign { ran }
            | Self::LeaseLost { ran }
            | Self::Changed { ran, .. }
            | Self::Unfinished { ran, .. }
            | Self::Moved { ran, .. }
            | Self::Failed { ran, .. } => *ran = applied.into_boxed_slice(),
            _ => {}
        }
        self
    }
}

/// The error of a record or a lease that could not be read or written,
/// before a run ran any migration.
pub(super) fn unreached(error: StoreError) -> MigrationError {
    MigrationError::Unreached {
        error,
        ran: Box::default(),
    }
}

/// The error of a record that holds a row that records no migration,
/// before a run ran any.
pub(super) fn foreign() -> MigrationError {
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
            Self::Moved { version, name, .. } => messages::migration_moved(*version, name),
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
