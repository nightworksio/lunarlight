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
//! A job may also be woken, asked to run at an instant beside those of its own
//! trigger. The table `lunarlight_wakes` holds each job and instant until a
//! process claims it by deleting the row, which one of those that find it come
//! does.
//!
//! Whoever claims any run of a job takes away the wakes of it that have come
//! with the same claim, as that run does what they asked for: so a job woken
//! many times, or woken as its moment comes, runs once. A process that ends
//! leaves its wakes to the others, and to the next that starts.
//!
//! The table does not grow without end. A job has at most [`MOST_WAKES`], and
//! one more is refused as [`LedgerError::Full`]. Those of a job no program has,
//! as one a later version took out, are forgotten a day after they came, with
//! [`Ledger::forget`].
//!
//! A run is claimed before it begins, so it runs at most once: one that is cut
//! as its process ends is not run again for its instant or its wake. A moment
//! that run left where it was is due again, as any is.
//!
//! An instant the table holds that is after now, written by a machine whose
//! clock is ahead, is not due until now reaches it: a process whose clock
//! is behind runs nothing another already ran.
//!
//! A row the ledger does not write holds no other job back: one that names
//! no job is passed over and counted, and one that holds no instant is
//! refused for the job it names alone.
//!
//! The ledger names no request, no application and no timer: a host reads
//! it on its own trigger, a cron of its platform's or a timer it sleeps on,
//! and runs what it claims.
//!
//! With the `problem` feature, which is off by default, a [`LedgerError`]
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;

use std::error::Error;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_said::{Message, Sentence, joined};
use lunarlight_schedule::When;
use lunarlight_store::{
    Answer, MigrateError, Migration, Sql, Statement, StoreError, Value, migrate,
};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// scheduled job was not claimed or woken into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

/// The table of the instants each job's schedule was read up to: a name
/// that is part of the ledger's stored form, the same whoever runs it.
pub const TABLE: &str = "lunarlight_cron";

/// The table of the jobs that are woken, each with the instant it is to run
/// at, until a run took it.
pub const WAKES: &str = "lunarlight_wakes";

/// The most wakes the ledger holds of one job. A job is one run however many of
/// its wakes have come, so a program that keeps its work elsewhere needs the
/// soonest alone, and the run of that one wakes the next.
pub const MOST_WAKES: i64 = 1_024;

/// How long after its instant a wake is forgotten where no program has its job:
/// a day, as another version of the program, which has it, may be starting
/// beside this one, or come back.
pub const FORGOTTEN_AFTER: Duration = Duration::from_hours(24);

/// The name of the list the tables' layout is migrated by.
pub const HISTORY: &str = "lunarlight-cron";

/// The table, by the job's name, each instant in milliseconds since the
/// Unix epoch.
const LAYOUT: &str =
    "CREATE TABLE lunarlight_cron (job TEXT NOT NULL PRIMARY KEY, ran_to BIGINT NOT NULL)";

/// The table of the wakes, a row for each job and instant, in milliseconds
/// since the Unix epoch.
const WAKES_LAYOUT: &str = "CREATE TABLE lunarlight_wakes (job TEXT NOT NULL, due BIGINT NOT NULL, PRIMARY KEY (job, due))";

/// What the row of a job of a moment holds before it ran: an instant
/// before every other.
const NEVER: i64 = i64::MIN;

/// Why the ledger could not be laid out, read or written.
#[derive(Debug)]
#[non_exhaustive]
pub enum LedgerError {
    /// The tables could not be made.
    Layout(MigrateError),
    /// A table could not be read or written.
    Store(StoreError),
    /// A table held a row the ledger does not write.
    Row,
    /// The job has [`MOST_WAKES`] already, so it is not woken once more.
    Full,
}

impl LedgerError {
    /// The kind of the error, in `snake_case`: `layout`, `store`, `row` or
    /// `full`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Layout(_) => "layout",
            Self::Store(_) => "store",
            Self::Row => "row",
            Self::Full => "full",
        }
    }

    /// What went wrong, by its name alone: never the fault, which may quote
    /// what the database was reached by, for a caller that tells someone
    /// who reads no log.
    #[must_use]
    pub const fn sentence(&self) -> Sentence<'static> {
        match self {
            Self::Layout(_) => messages::error_layout(),
            Self::Store(_) => messages::error_store(),
            Self::Row => messages::error_row(),
            Self::Full => messages::error_full(),
        }
    }

    /// What went wrong, and why where there is a why: the line a host writes
    /// to its log, through a redactor. The fault is withheld from what leaves
    /// the program in another language.
    fn message(&self) -> Message<'static> {
        let sentence = self.sentence();
        match self {
            Self::Layout(fault) => joined::because_withheld(&sentence, fault).into_owned(),
            Self::Store(fault) => joined::because_withheld(&sentence, fault).into_owned(),
            Self::Row | Self::Full => sentence.into(),
        }
    }
}

lunarlight_said::says!(LedgerError);

impl Error for LedgerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Layout(fault) => Some(fault),
            Self::Store(fault) => Some(fault),
            Self::Row | Self::Full => None,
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
    /// No instant of its schedule is due, nor its moment, nor a wake of it.
    NotDue,
    /// The caller claimed the run for this instant, the last its schedule
    /// fired at since it last ran, the moment its program named, or the
    /// instant it was woken for: the caller runs it, and no other does.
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
///
/// A row whose instant is no whole number is that job's alone to be refused
/// for, and one that names no job is passed over and counted: neither
/// holds another job back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entries {
    /// Each job and its instant, or none where the row holds no instant.
    rows: Vec<(String, Option<i64>)>,
    unreadable: usize,
}

impl Entries {
    /// The instant `job`'s schedule was read up to, in milliseconds since
    /// the Unix epoch, or nothing where the ledger did not know it or its row
    /// held no instant.
    #[must_use]
    pub fn ran_to(&self, job: &str) -> Option<i64> {
        self.known(job).ok().flatten()
    }

    /// The same, told apart.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Row`] where the row of `job` holds no instant: a job
    /// taken for one the ledger does not know would be met at each take and
    /// never run.
    fn known(&self, job: &str) -> Result<Option<i64>, LedgerError> {
        match self.rows.iter().find(|(name, _)| name == job) {
            Some((_, None)) => Err(LedgerError::Row),
            Some(&(_, ran_to)) => Ok(ran_to),
            None => Ok(None),
        }
    }

    /// How many rows named no job, which the ledger does not write.
    #[must_use]
    pub const fn unreadable(&self) -> usize {
        self.unreadable
    }
}

/// The wakes the ledger holds that are due by an instant: each job and an
/// instant it is woken for, the soonest first. A row the ledger does not write
/// is passed over and counted, and holds back no other.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wakes {
    rows: Vec<(String, Timestamp)>,
    unreadable: usize,
}

impl Wakes {
    /// Each job and an instant it is woken for, the soonest first.
    pub fn all(&self) -> impl Iterator<Item = (&str, Timestamp)> {
        self.rows.iter().map(|(job, at)| (job.as_str(), *at))
    }

    /// The last instant `job` is woken for that has come by `now`: the one a
    /// run that does what every wake by then asked for is handed.
    #[must_use]
    pub fn due(&self, job: &str, now: Timestamp) -> Option<Timestamp> {
        let of = |(name, at): &(&str, Timestamp)| *name == job && *at <= now;
        self.all().filter(of).map(|(_, at)| at).last()
    }

    /// How many rows were read that hold no job and instant.
    #[must_use]
    pub const fn unreadable(&self) -> usize {
        self.unreadable
    }
}

/// The last instant `when` fires at after `ran_to`, in milliseconds since
/// the Unix epoch, and no later than `now`: the instant a run that is due
/// is handed. Nothing where none is, and where `ran_to` is after `now`. It is
/// found by halves, so a job read up to long ago costs little more than one
/// read up to now.
#[must_use]
pub fn due(when: &When, ran_to: i64, now: Timestamp) -> Option<Timestamp> {
    let since = Timestamp::from_millisecond(ran_to).ok()?;
    let fired = |after, until| when.next_after(after).filter(|fire| *fire <= until);
    let mut last = fired(since, now)?;
    // No instant is after this one and no later than now.
    let mut end = now;
    // Each turn steps to the next instant, and then halves what is left, so a
    // job read up to centuries ago is looked at some fifty times.
    while let Some(next) = fired(last, end) {
        last = next;
        let left = end.as_millisecond().saturating_sub(last.as_millisecond());
        let middle = last.as_millisecond().saturating_add(left / 2);
        let middle = Timestamp::from_millisecond(middle).unwrap_or(end);
        match fired(middle, end) {
            Some(later) => last = later,
            None => end = middle.max(last),
        }
    }
    Some(last)
}

/// Whether a job of a moment is due at `now`, last run at `ran_to`, in
/// milliseconds since the Unix epoch, or never where there is none: its
/// `moment` came, and either no run began since it did, or the last began
/// before `now` and at least `again` ago, and left the moment where it was.
///
/// A moment comes at a whole millisecond, rounded up, as a wake does: a job
/// woken for its moment is then due both ways at one instant, and runs once.
///
/// An instant it ran at that is after `now`, written by a machine whose
/// clock is ahead, leaves it not due until now reaches it. One that no
/// [`Timestamp`] holds is no instant a job ran at, and now would never reach
/// it, so the job counts as one that never ran.
#[must_use]
pub fn moment_due(moment: Timestamp, again: Duration, ran_to: Option<i64>, now: Timestamp) -> bool {
    if rounded_up(moment) > now.as_millisecond() {
        return false;
    }
    let ran_to = ran_to.filter(|ran_to| holds(*ran_to)).unwrap_or(NEVER);
    let at = now.as_millisecond();
    let Ok(since) = u64::try_from(at.saturating_sub(ran_to)) else {
        return false;
    };
    let paused = Duration::from_millis(since) >= again;
    since > 0 && (ran_to < moment.as_millisecond() || paused)
}

/// The ledger of a program's scheduled jobs, kept in the tables
/// `lunarlight_cron` and `lunarlight_wakes` of `sql`, which every process of
/// the program shares.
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
    /// Makes the tables where they are not made, through the store's
    /// [`migrate`], under the history `lunarlight-cron`, and answers how
    /// many migrations ran. Once they are made, a call costs one read.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Layout`] where a table could not be made.
    pub async fn lay_out(&self) -> Result<usize, LedgerError> {
        let layout = Migration::new("the table of the scheduled jobs", [LAYOUT]);
        let wakes = Migration::new("the table of the wakes", [WAKES_LAYOUT]);
        let ran = migrate(&self.sql, HISTORY, &[layout, wakes]).await;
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
    /// [`LedgerError::Store`] where the table could not be read.
    pub async fn read(&self) -> Result<Entries, LedgerError> {
        let read = Statement::query(
            "SELECT job, CAST(ran_to AS TEXT) FROM lunarlight_cron",
            Vec::new(),
        );
        let answers = self.sql.transaction(vec![read]).await;
        let rows = Answer::first(answers.map_err(LedgerError::Store)?).rows;
        let mut entries = Entries::default();
        for row in rows {
            match row_of(row) {
                Some(row) => entries.rows.push(row),
                None => entries.unreadable = entries.unreadable.saturating_add(1),
            }
        }
        Ok(entries)
    }

    /// Takes `job`, which runs at the instants of `when`, at `now`, by
    /// `entries`, the ledger as this caller read it: writes it in where the
    /// ledger did not know it, and where an instant of it is due, claims
    /// its run by moving its instant on to `now`, which no other caller
    /// that read the same instant then can.
    ///
    /// A job whose row holds an instant no [`Timestamp`] holds, as that of a
    /// job of a moment that never ran does, is met too: its schedule is read
    /// from no instant, so the row is moved on to now, and the job runs from
    /// its next instant on.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be written: the
    /// job's run is not claimed, and is due again at the next take. And
    /// [`LedgerError::Row`] where the job's row holds no instant at all.
    pub async fn take(
        &self,
        entries: &Entries,
        job: &str,
        when: &When,
        now: Timestamp,
    ) -> Result<Taken, LedgerError> {
        let Some(ran_to) = entries.known(job)? else {
            self.meet(&[job], now).await?;
            return Ok(Taken::Met);
        };
        if !holds(ran_to) {
            // No run begins, so the wakes that have come are left.
            let moved = self.moving(job, ran_to, now.as_millisecond());
            let met = self.first_changed(vec![moved]).await?;
            return Ok(if met { Taken::Met } else { Taken::Elsewhere });
        }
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
    /// job's run is not claimed, and is due again at the next take. And
    /// [`LedgerError::Row`] where the job's row holds no instant at all.
    pub async fn take_moment(
        &self,
        entries: &Entries,
        job: &str,
        moment: Timestamp,
        again: Duration,
        now: Timestamp,
    ) -> Result<Taken, LedgerError> {
        let ran_to = entries.known(job)?;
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

    /// Holds that `job` is woken at `at`, in whole milliseconds, rounded up, so
    /// that no run is before it. A job woken twice for one instant is woken
    /// once. The last part of a millisecond a [`Timestamp`] holds has no whole
    /// one after it, and is held as the last whole one there is, so that every
    /// instant the ledger writes is one it reads back.
    ///
    /// An instant that has passed is due at once. What a caller wakes a job
    /// for is done, or written, before it is asked, as a run another process
    /// begins meanwhile takes the wake.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be written, and
    /// [`LedgerError::Full`] where the job has [`MOST_WAKES`] others, those that
    /// have come and no run took among them: the job is not woken. Two callers
    /// at once may each add the last, so a job may have a few more.
    pub async fn wake(&self, job: &str, at: Timestamp) -> Result<(), LedgerError> {
        let dialect = self.sql.dialect();
        let text = format!(
            "INSERT INTO lunarlight_wakes (job, due) SELECT CAST({} AS TEXT), CAST({} AS BIGINT) WHERE (SELECT COUNT(*) FROM lunarlight_wakes WHERE job = {}) < {} ON CONFLICT (job, due) DO NOTHING",
            dialect.at(1),
            dialect.at(2),
            dialect.at(3),
            dialect.at(4)
        );
        let due = rounded_up(at);
        let most = MOST_WAKES.into();
        let held = Statement::change(text, vec![job.into(), due.into(), job.into(), most]);
        let text = format!(
            "SELECT job, due FROM lunarlight_wakes WHERE job = {} AND due = {}",
            dialect.at(1),
            dialect.at(2)
        );
        // One that was there already changes nothing, and is held all the same.
        let there = Statement::query(text, vec![job.into(), due.into()]);
        let answers = self.sql.transaction(vec![held, there]).await;
        let answers = answers.map_err(LedgerError::Store)?;
        if answers.last().is_some_and(|there| there.rows.is_empty()) {
            return Err(LedgerError::Full);
        }
        Ok(())
    }

    /// Takes away the wakes of every job that is none of `jobs`, those of the
    /// program, which came [`FORGOTTEN_AFTER`] before `now` or longer ago, and
    /// answers how many: what a host asks as often as it reads the wakes, so
    /// that those of a job no program has do not gather.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be written: they are
    /// still there.
    pub async fn forget(&self, jobs: &[&str], now: Timestamp) -> Result<u64, LedgerError> {
        let dialect = self.sql.dialect();
        let ago = i64::try_from(FORGOTTEN_AFTER.as_millis()).unwrap_or(i64::MAX);
        let before = now.as_millisecond().saturating_sub(ago);
        let values: Vec<Value> = std::iter::once(before.into())
            .chain(jobs.iter().map(|job| (*job).into()))
            .collect();
        let kept = (2..=values.len()).map(|at| format!(" AND job <> {}", dialect.at(at)));
        let text = format!(
            "DELETE FROM lunarlight_wakes WHERE due <= {}{}",
            dialect.at(1),
            kept.collect::<Vec<_>>().concat()
        );
        let forgotten = self.sql.transaction(vec![Statement::change(text, values)]);
        let answers = forgotten.await.map_err(LedgerError::Store)?;
        Ok(Answer::first(answers).changed)
    }

    /// Reads the wakes that are due by `by`, and none that is further off,
    /// which [`take_wake`](Self::take_wake) then claims each run by. A caller
    /// that reads them each minute asks for those of the minute to come.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be read.
    pub async fn wakes(&self, by: Timestamp) -> Result<Wakes, LedgerError> {
        let text = format!(
            "SELECT job, CAST(due AS TEXT) FROM lunarlight_wakes WHERE due <= {} ORDER BY due, job",
            self.sql.dialect().at(1)
        );
        let by = vec![by.as_millisecond().into()];
        let answers = self.sql.transaction(vec![Statement::query(text, by)]).await;
        let rows = Answer::first(answers.map_err(LedgerError::Store)?).rows;
        let mut wakes = Wakes::default();
        for row in rows {
            match wake_of(row) {
                Some(wake) => wakes.rows.push(wake),
                None => wakes.unreadable = wakes.unreadable.saturating_add(1),
            }
        }
        Ok(wakes)
    }

    /// Takes `job`, woken at `at`, at `now`: where that has come, claims the
    /// run by taking away every wake of the job that has come by now, which
    /// the run does what they asked for of. The run is handed `at`.
    ///
    /// A job whose own trigger is due as well is taken by that first, with
    /// [`take`](Self::take) or [`take_moment`](Self::take_moment), whose claim
    /// takes the wakes that have come away with it: this then answers
    /// [`Taken::Elsewhere`], and the job ran once.
    ///
    /// # Errors
    ///
    /// [`LedgerError::Store`] where the table could not be written: the run is
    /// not claimed, and is due again at the next take.
    pub async fn take_wake(
        &self,
        job: &str,
        at: Timestamp,
        now: Timestamp,
    ) -> Result<Taken, LedgerError> {
        if at > now {
            return Ok(Taken::NotDue);
        }
        let dialect = self.sql.dialect();
        let text = format!(
            "DELETE FROM lunarlight_wakes WHERE job = {} AND due <= {}",
            dialect.at(1),
            dialect.at(2)
        );
        let taken = Statement::change(text, vec![job.into(), now.as_millisecond().into()]);
        Ok(if self.first_changed(vec![taken]).await? {
            Taken::Run(at)
        } else {
            Taken::Elsewhere
        })
    }

    /// Moves the instant of `job` from `ran_to`, the one its caller read,
    /// to `at`, and answers whether it moved it, which no other caller
    /// then can. The wakes of the job that have come by `at` are taken away in
    /// the same transaction where it moved it, and left where it did not.
    async fn claim(&self, job: &str, ran_to: i64, at: i64) -> Result<bool, LedgerError> {
        let dialect = self.sql.dialect();
        let text = format!(
            "DELETE FROM lunarlight_wakes WHERE job = {} AND due <= {} AND EXISTS (SELECT 1 FROM lunarlight_cron WHERE job = {} AND ran_to = {})",
            dialect.at(1),
            dialect.at(2),
            dialect.at(3),
            dialect.at(4)
        );
        let of = || -> [Value; 2] { [job.into(), at.into()] };
        let served = Statement::change(text, of().into_iter().chain(of()).collect());
        self.first_changed(vec![self.moving(job, ran_to, at), served])
            .await
    }

    /// What moves the instant of `job` from `ran_to` to `at`, and changes
    /// nothing where another caller moved it first.
    fn moving(&self, job: &str, ran_to: i64, at: i64) -> Statement {
        let dialect = self.sql.dialect();
        let text = format!(
            "UPDATE lunarlight_cron SET ran_to = {} WHERE job = {} AND ran_to = {}",
            dialect.at(1),
            dialect.at(2),
            dialect.at(3)
        );
        Statement::change(text, vec![at.into(), job.into(), ran_to.into()])
    }

    /// Runs `statements` in one transaction, and answers whether the first
    /// changed a row.
    async fn first_changed(&self, statements: Vec<Statement>) -> Result<bool, LedgerError> {
        let answers = self.sql.transaction(statements).await;
        Ok(Answer::first(answers.map_err(LedgerError::Store)?).changed > 0)
    }
}

/// A row of the table: a job's name and the instant its schedule was read
/// up to, or none where it holds no whole number; nothing where it names no
/// job.
///
/// The instant is read as text, as a database writes it: SQLite keeps a
/// fraction in a column of whole numbers, and a store refuses an answer that
/// holds one whole, so one row no ledger wrote would hold back every job.
fn row_of(row: Vec<Value>) -> Option<(String, Option<i64>)> {
    match <[Value; 2]>::try_from(row).ok()? {
        [Value::Text(name), Value::Text(at)] => Some((name, at.parse().ok())),
        [Value::Text(name), _] => Some((name, None)),
        _ => None,
    }
}

/// A row of the wakes: a job's name and the instant it is woken for, and
/// nothing where it holds no such two.
fn wake_of(row: Vec<Value>) -> Option<(String, Timestamp)> {
    let (job, due) = row_of(row)?;
    Some((job, Timestamp::from_millisecond(due?).ok()?))
}

/// Whether a [`Timestamp`] holds the millisecond `at` since the Unix epoch.
fn holds(at: i64) -> bool {
    Timestamp::from_millisecond(at).is_ok()
}

/// The millisecond since the Unix epoch `at` is, rounded up, and the last a
/// [`Timestamp`] holds where there is none after it: one that always reads
/// back.
fn rounded_up(at: Timestamp) -> i64 {
    let whole = at.as_millisecond();
    let next = whole.saturating_add(1);
    match Timestamp::from_millisecond(whole) {
        Ok(before) if before < at && holds(next) => next,
        _ => whole,
    }
}

#[cfg(test)]
mod tests;
