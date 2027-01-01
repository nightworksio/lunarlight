//! Layer 3, edges: which run of a scheduled job is due, and which of the
//! processes that share one SQL database runs it.
//!
//! A program that runs in several processes at once, or is called on a
//! schedule on each instance of a platform, has each of them find the same
//! job due. So what runs is decided by the database, and not by the
//! process: a table, `lunarlight_cron`, holds for each job the instant its
//! schedule was last read up to.
//!
//! A job whose schedule fired after that instant and no later than now is
//! due. Of the processes that find it due at once, the one that moves its
//! instant on from the one it read, in one statement whose `WHERE` holds it
//! to that instant, runs it. The others change nothing and run nothing.
//!
//! A job that fell behind runs once, for the last instant it missed, and
//! does not run over and over to catch up. A job the table does not know
//! yet is written in at the instant it is first seen, and runs from its
//! next instant on, so a job added to a running program does not run at
//! once for an instant before it was added.
//!
//! A job may run at a moment its program names instead, such as when the
//! next post is to appear. It is due once its moment came, and the table
//! holds the instant it last ran at, claimed as the run of a schedule is.
//! A moment a run left where it was is due again once the caller's pause
//! since that run has passed, and not each time a process looks.
//!
//! An instant the table holds that is after now, written by a machine whose
//! clock is ahead, is not due until now reaches it: a process whose clock
//! is behind runs nothing another already ran.
//!
//! The ledger names no request, no application and no timer: a host reads
//! it on its own trigger, a cron of its platform's or a timer it sleeps on,
//! and runs what it claims.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

use std::error::Error;
use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_schedule::When;
use lunarlight_store::{
    Answer, MigrateError, Migration, Sql, Statement, StoreError, Value, migrate,
};

/// The table of the instants each job's schedule was read up to: a name
/// that is part of the ledger's stored form, the same whoever runs it.
pub const TABLE: &str = "lunarlight_cron";

/// The name of the list the table's layout is migrated by.
pub const HISTORY: &str = "lunarlight-cron";

/// The table, by the job's name, each instant in milliseconds since the
/// Unix epoch.
const LAYOUT: &str =
    "CREATE TABLE lunarlight_cron (job TEXT NOT NULL PRIMARY KEY, ran_to BIGINT NOT NULL)";

/// What the row of a job of a moment holds before it ran: an instant
/// before every other.
const NEVER: i64 = i64::MIN;

/// Why the ledger could not be laid out, read or written.
#[derive(Debug)]
#[non_exhaustive]
pub enum LedgerError {
    /// The table could not be made.
    Layout(MigrateError),
    /// The table could not be read or written.
    Store(StoreError),
    /// The table held a row the ledger does not write.
    Row,
}

impl LedgerError {
    /// The kind of the error, in `snake_case`: `layout`, `store` or `row`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Layout(_) => "layout",
            Self::Store(_) => "store",
            Self::Row => "row",
        }
    }

    /// What went wrong, by its name alone: never the fault, which may quote
    /// what the database was reached by, for a caller that tells someone
    /// who reads no log.
    #[must_use]
    pub const fn said(&self) -> &'static str {
        match self {
            Self::Layout(_) => "the table of the scheduled jobs could not be made",
            Self::Store(_) => "the table of the scheduled jobs could not be read or written",
            Self::Row => "the table of the scheduled jobs holds a row of no job",
        }
    }
}

/// What went wrong, and why where there is a why: the line a host writes
/// to its log, through a redactor.
impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let said = self.said();
        match self {
            Self::Layout(fault) => write!(f, "{said}: {fault}"),
            Self::Store(fault) => write!(f, "{said}: {fault}"),
            Self::Row => f.write_str(said),
        }
    }
}

impl Error for LedgerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Layout(fault) => Some(fault),
            Self::Store(fault) => Some(fault),
            Self::Row => None,
        }
    }
}

/// What a take of a job came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Taken {
    /// The ledger did not know the job: it is written in as read up to now,
    /// and runs from its next instant on.
    Met,
    /// No instant of its schedule is due, nor its moment.
    NotDue,
    /// The caller claimed the run for this instant, the last its schedule
    /// fired at since it last ran or the moment its program named: the
    /// caller runs it, and no other does.
    Run(Timestamp),
    /// Another caller claimed the run first, after this one read the
    /// ledger.
    Elsewhere,
}

impl Taken {
    /// The kind of the take, in `snake_case`: `met`, `not_due`, `run` or
    /// `elsewhere`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Met => "met",
            Self::NotDue => "not_due",
            Self::Run(_) => "run",
            Self::Elsewhere => "elsewhere",
        }
    }
}

/// The ledger as it was read: each job it knows and the instant its
/// schedule was read up to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entries {
    rows: Vec<(String, i64)>,
}

impl Entries {
    /// The instant `job`'s schedule was read up to, in milliseconds since
    /// the Unix epoch, or nothing where the ledger did not know it.
    #[must_use]
    pub fn ran_to(&self, job: &str) -> Option<i64> {
        let row = self.rows.iter().find(|(name, _)| name == job);
        row.map(|&(_, ran_to)| ran_to)
    }
}

/// The last instant `when` fires at after `ran_to`, in milliseconds since
/// the Unix epoch, and no later than `now`: the instant a run that is due
/// is handed. Nothing where none is, and where `ran_to` is after `now`.
#[must_use]
pub fn due(when: &When, ran_to: i64, now: Timestamp) -> Option<Timestamp> {
    let since = Timestamp::from_millisecond(ran_to).ok()?;
    when.fires(since).take_while(|fire| *fire <= now).last()
}

/// Whether a job of a moment is due at `now`, last run at `ran_to`, in
/// milliseconds since the Unix epoch, or never where there is none: its
/// `moment` came, and either no run began since it did, or the last began
/// before `now` and at least `again` ago, and left the moment where it was.
///
/// An instant it ran at that is after `now`, written by a machine whose
/// clock is ahead, leaves it not due until now reaches it.
#[must_use]
pub fn moment_due(moment: Timestamp, again: Duration, ran_to: Option<i64>, now: Timestamp) -> bool {
    if moment > now {
        return false;
    }
    let (at, ran_to) = (now.as_millisecond(), ran_to.unwrap_or(NEVER));
    let Ok(since) = u64::try_from(at.saturating_sub(ran_to)) else {
        return false;
    };
    let paused = Duration::from_millis(since) >= again;
    since > 0 && (ran_to < moment.as_millisecond() || paused)
}

/// The ledger of a program's scheduled jobs, kept in the table
/// `lunarlight_cron` of `sql`, which every process of the program shares.
#[derive(Debug, Clone)]
pub struct Ledger<S> {
    sql: S,
}

impl<S> Ledger<S> {
    /// The ledger kept in `sql`.
    #[must_use]
    pub const fn new(sql: S) -> Self {
        Self { sql }
    }
}

impl<S: Sql> Ledger<S> {
    /// Makes the table where it is not made, through the store's
    /// [`migrate`], under the history `lunarlight-cron`, and answers how
    /// many migrations ran. Once it is made, a call costs one read.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Layout`] where the table could not be made.
    pub async fn lay_out(&self) -> Result<usize, LedgerError> {
        let layout = Migration::new("the table of the scheduled jobs", [LAYOUT]);
        let ran = migrate(&self.sql, HISTORY, &[layout]).await;
        ran.map_err(LedgerError::Layout)
    }

    /// Writes in each of `jobs` the ledger does not know yet as read up to
    /// `now`, in one transaction, so that each runs from its next instant
    /// on. A job the ledger knows is left as it is.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be written.
    pub async fn meet(&self, jobs: &[&str], now: Timestamp) -> Result<(), LedgerError> {
        self.write_in(jobs, now.as_millisecond()).await
    }

    /// Writes in each of `jobs` the ledger does not know yet as read up to
    /// `at`, and leaves one it knows as it is.
    async fn write_in(&self, jobs: &[&str], at: i64) -> Result<(), LedgerError> {
        let dialect = self.sql.dialect();
        let text = format!(
            "INSERT INTO lunarlight_cron (job, ran_to) VALUES ({}, {}) ON CONFLICT (job) DO NOTHING",
            dialect.at(1),
            dialect.at(2)
        );
        let written = jobs
            .iter()
            .map(|job| Statement::change(text.clone(), vec![(*job).into(), at.into()]))
            .collect();
        let answers = self.sql.transaction(written).await;
        answers.map(|_| ()).map_err(LedgerError::Store)
    }

    /// Reads the ledger whole, which [`take`](Self::take) then decides each
    /// job by.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be read, and
    /// [`LedgerError::Row`] where it holds a row the ledger does not write.
    pub async fn read(&self) -> Result<Entries, LedgerError> {
        let read = Statement::query(
            "SELECT job, CAST(ran_to AS TEXT) FROM lunarlight_cron",
            Vec::new(),
        );
        let answers = self.sql.transaction(vec![read]).await;
        let rows = Answer::first(answers.map_err(LedgerError::Store)?).rows;
        let rows: Option<Vec<(String, i64)>> = rows.into_iter().map(row_of).collect();
        rows.map(|rows| Entries { rows }).ok_or(LedgerError::Row)
    }

    /// Takes `job`, which runs at the instants of `when`, at `now`, by
    /// `entries`, the ledger as this caller read it: writes it in where the
    /// ledger did not know it, and where an instant of it is due, claims
    /// its run by moving its instant on to `now`, which no other caller
    /// that read the same instant then can.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be written: the
    /// job's run is not claimed, and is due again at the next take.
    pub async fn take(
        &self,
        entries: &Entries,
        job: &str,
        when: &When,
        now: Timestamp,
    ) -> Result<Taken, LedgerError> {
        let Some(ran_to) = entries.ran_to(job) else {
            self.meet(&[job], now).await?;
            return Ok(Taken::Met);
        };
        let Some(instant) = due(when, ran_to, now) else {
            return Ok(Taken::NotDue);
        };
        let claimed = self.claim(job, ran_to, now.as_millisecond()).await?;
        Ok(if claimed {
            Taken::Run(instant)
        } else {
            Taken::Elsewhere
        })
    }

    /// Takes `job`, which runs at the `moment` its program names, at `now`,
    /// by `entries`, the ledger as this caller read it: where it is due, as
    /// [`moment_due`] says with `again`, claims its run by moving its
    /// instant on to `now`, which no other caller that read the same
    /// instant then can. The run is handed the moment.
    ///
    /// A job of a moment the ledger does not know never ran, so it is due
    /// at the first take that finds its moment come, and no take answers
    /// [`Taken::Met`].
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be written: the
    /// job's run is not claimed, and is due again at the next take.
    pub async fn take_moment(
        &self,
        entries: &Entries,
        job: &str,
        moment: Timestamp,
        again: Duration,
        now: Timestamp,
    ) -> Result<Taken, LedgerError> {
        let ran_to = entries.ran_to(job);
        if !moment_due(moment, again, ran_to, now) {
            return Ok(Taken::NotDue);
        }
        if ran_to.is_none() {
            self.write_in(&[job], NEVER).await?;
        }
        let ran_to = ran_to.unwrap_or(NEVER);
        let claimed = self.claim(job, ran_to, now.as_millisecond()).await?;
        Ok(if claimed {
            Taken::Run(moment)
        } else {
            Taken::Elsewhere
        })
    }

    /// Moves the instant of `job` from `ran_to`, the one its caller read,
    /// to `at`, and answers whether it moved it, which no other caller
    /// then can.
    async fn claim(&self, job: &str, ran_to: i64, at: i64) -> Result<bool, LedgerError> {
        let dialect = self.sql.dialect();
        let text = format!(
            "UPDATE lunarlight_cron SET ran_to = {} WHERE job = {} AND ran_to = {}",
            dialect.at(1),
            dialect.at(2),
            dialect.at(3)
        );
        let moved = Statement::change(text, vec![at.into(), job.into(), ran_to.into()]);
        let answers = self.sql.transaction(vec![moved]).await;
        Ok(Answer::first(answers.map_err(LedgerError::Store)?).changed > 0)
    }
}

/// A row of the table: a job's name and the instant its schedule was read
/// up to.
fn row_of(row: Vec<Value>) -> Option<(String, i64)> {
    match <[Value; 2]>::try_from(row).ok()? {
        [Value::Text(name), Value::Integer(ran_to)] => Some((name, ran_to)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
