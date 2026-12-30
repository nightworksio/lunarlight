//! A tick of Spin's cron trigger, made the runs of an application's
//! scheduled jobs that are due and a poll of its queues.
//!
//! Spin's cron trigger calls the component on a schedule of its own, given
//! in the manifest, and on every instance of Spin that runs it. So what a
//! tick runs is decided by the database, through the kit's `ledger`: of the
//! ticks that find a job due at once, one claims its run and runs it, once,
//! for the last instant it missed, and the others run nothing. A job the
//! ledger does not know yet runs from its next instant on.
//!
//! A job of a moment, `App::schedule_at`, is looked at by each tick: one
//! whose moment the application names as come by now is due, and runs for
//! that moment, by the one tick that claims its run in the ledger, so it
//! runs once a tick at most however many instances tick at once. A moment a
//! run left where it was runs again at the next tick. A job of a moment the
//! ledger does not know yet never ran, and runs at the first tick that finds
//! its moment come.

use std::fmt;
use std::time::{Duration, SystemTime};

use lunarlight_clock::{Clock, Timestamp};
use lunarlight_ledger::{Entries, Ledger, LedgerError, Taken};
use lunarlight_moth::{App, JobError};
use lunarlight_moth_queue::AppQueues;
use lunarlight_queue::{Polled, Queues, SqlQueue};
use lunarlight_store::{Sql, StoreError};

use crate::config::Polling;
use crate::start::Handed;

/// What went wrong in a tick, which the rest of the tick ran past.
#[derive(Debug)]
pub(crate) enum Broke {
    /// The table of the scheduled jobs could not be made, read or written,
    /// or held a row of no job.
    Ledger(LedgerError),
    /// A job failed, which the application logged as it did.
    Job(JobError),
    /// The queues' polling claims a message for no while.
    Visibility,
    /// The queues could not be polled.
    Queues(StoreError),
}

impl Broke {
    /// What broke, by its name alone, as a cron trigger is told: never the
    /// fault, which an operator reads in the component's log.
    fn said(&self) -> String {
        match self {
            Self::Ledger(broke) => broke.said().to_owned(),
            Self::Job(failed) => failed.to_string(),
            Self::Visibility => "the queues' polling claims a message for no while".to_owned(),
            Self::Queues(_) => "the queues could not be polled".to_owned(),
        }
    }
}

/// What broke, and why where there is a why: the line the host writes to
/// the component's log, through a redactor.
impl fmt::Display for Broke {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ledger(broke) => write!(f, "{broke}"),
            Self::Queues(fault) => write!(f, "{}: {fault}", self.said()),
            Self::Job(_) | Self::Visibility => f.write_str(&self.said()),
        }
    }
}

/// What a tick did.
#[derive(Debug, Default)]
pub(crate) struct Ticked {
    /// What its queues' polls came to, all of them counted together.
    pub(crate) polled: Polled,
    /// What went wrong, in the order it did.
    pub(crate) broke: Vec<Broke>,
}

impl Ticked {
    /// What the trigger is told: that the tick went as it should, or what
    /// broke, each by its name alone.
    pub(crate) fn said(&self) -> Result<(), String> {
        if self.broke.is_empty() {
            return Ok(());
        }
        let said: Vec<String> = self.broke.iter().map(Broke::said).collect();
        Err(said.join("; "))
    }

    /// The lines the host writes to the component's log, each whether it
    /// tells of a fault and its text: what the queues' polls came to where
    /// they handled anything, and each thing that broke, with its fault. A
    /// job's run is the application's to log, which it does as it fires it.
    pub(crate) fn lines(&self) -> Vec<(bool, String)> {
        let mut lines = Vec::new();
        if self.polled != Polled::default() {
            lines.push((false, self.polled.to_string()));
        }
        let broke = self
            .broke
            .iter()
            .filter(|broke| !matches!(broke, Broke::Job(_)));
        lines.extend(broke.map(|broke| (true, broke.to_string())));
        lines
    }
}

/// Runs a tick of `app` at `clock`'s now over `sql`: every job that is
/// due, then a poll of its queues as `polling` says, in each place they are
/// kept, `handed`.
///
/// What breaks is kept and the tick goes on: a job that fails keeps no
/// other from running, and the queues are polled whatever the jobs did.
pub(crate) async fn tick<S, C, X>(
    sql: &S,
    clock: &C,
    app: &App<X>,
    polling: Polling,
    handed: &Handed,
) -> Ticked
where
    S: Sql,
    C: Clock,
    X: Send + Sync + 'static,
{
    let mut ticked = Ticked::default();
    if app.jobs().next().is_some() || app.moments().next().is_some() {
        run_due(sql, clock, app, &mut ticked).await;
    }
    if let Some(queues) = app.queues() {
        if handed.is_table(true) {
            poll(sql, clock, queues, polling, &mut ticked).await;
        }
        for queue in &handed.others {
            if let Err(fault) = ticked.polled.rounds(queue, queues, polling.rounds).await {
                ticked.broke.push(Broke::Queues(fault));
            }
        }
    }
    ticked
}

/// Runs each job of `app` that is due, as the module says: the ledger is
/// laid out where it is not, read once, and each job taken by what was
/// read, its run claimed before it is fired.
async fn run_due<S, C, X>(sql: &S, clock: &C, app: &App<X>, ticked: &mut Ticked)
where
    S: Sql,
    C: Clock,
    X: Send + Sync + 'static,
{
    let ledger = Ledger::new(sql);
    let read = match ledger.lay_out().await {
        Ok(_) => ledger.read().await,
        Err(broke) => Err(broke),
    };
    let entries = match read {
        Ok(entries) => entries,
        Err(broke) => {
            ticked.broke.push(Broke::Ledger(broke));
            return;
        }
    };
    let now = clock.now();
    for (name, when) in app.jobs() {
        match ledger.take(&entries, name, when, now).await {
            Ok(Taken::Run(due)) => {
                // An instant the machine's clock cannot hold is no instant
                // to run at.
                if let Ok(due) = SystemTime::try_from(due)
                    && let Err(failed) = app.fire(name, due).await
                {
                    ticked.broke.push(Broke::Job(failed));
                }
            }
            Ok(_) => {}
            Err(broke) => ticked.broke.push(Broke::Ledger(broke)),
        }
    }
    run_moments(&ledger, &entries, now, app, ticked).await;
}

/// Runs each job of a moment of `app` whose moment has come by the tick's
/// instant, `now`, where the ledger, as `entries` has it, holds that no tick
/// of that instant or after it ran it.
///
/// A moment past the last instant a tick can be has not come.
async fn run_moments<S, X>(
    ledger: &Ledger<S>,
    entries: &Entries,
    now: Timestamp,
    app: &App<X>,
    ticked: &mut Ticked,
) where
    S: Sql,
    X: Send + Sync + 'static,
{
    for name in app.moments() {
        let Some(due) = app.moment(name).await else {
            continue;
        };
        let Ok(moment) = Timestamp::try_from(due) else {
            continue;
        };
        // A moment a run left where it was runs again at the next tick, the
        // platform's pause between two ticks the only one.
        let taken = ledger.take_moment(entries, name, moment, Duration::ZERO, now);
        match taken.await {
            Ok(Taken::Run(_)) => {
                if let Err(failed) = app.fire(name, due).await {
                    ticked.broke.push(Broke::Job(failed));
                }
            }
            Ok(_) => {}
            Err(broke) => ticked.broke.push(Broke::Ledger(broke)),
        }
    }
}

/// Polls `queues` through the table of `sql`, as `polling` says.
async fn poll<S, C>(sql: &S, clock: &C, queues: &Queues, polling: Polling, ticked: &mut Ticked)
where
    S: Sql,
    C: Clock,
{
    let Ok(queue) = SqlQueue::new(sql, clock, polling.visibility) else {
        ticked.broke.push(Broke::Visibility);
        return;
    };
    let queue = queue.batch(polling.batch).remembering(polling.remembered);
    if let Err(fault) = ticked.polled.rounds(&queue, queues, polling.rounds).await {
        ticked.broke.push(Broke::Queues(fault));
    }
}

// The tests run over SQLite, which is not built for a component.
#[cfg(test)]
#[cfg(not(target_family = "wasm"))]
mod tests;
