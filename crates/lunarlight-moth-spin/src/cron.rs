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
//!
//! A job an answer or a job wakes is held in the ledger, and runs at the first
//! tick at or after its instant, by the one tick that takes it. A tick runs a
//! job once, for its schedule or its moment where that is due, and else for the
//! last instant it was woken for: that run does what every wake by then asked
//! for.

use std::fmt;
use std::time::{Duration, SystemTime};

use lunarlight_clock::{Clock, Timestamp};
use lunarlight_ledger::{Ledger, LedgerError, Taken, Wakes};
use lunarlight_moth::{App, JobError, Wake};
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
    /// A job was not woken, as the application has none of its name or no clock
    /// reaches the instant: the line that says so.
    Unwoken(String),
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
            Self::Ledger(broke) => broke.sentence().to_string(),
            Self::Job(failed) => failed.to_string(),
            Self::Unwoken(said) => said.clone(),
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
            Self::Job(_) | Self::Unwoken(_) | Self::Visibility => f.write_str(&self.said()),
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
    /// How many rows of the ledger were passed over, as none it writes.
    pub(crate) unreadable: usize,
    /// How many wakes of a job the application has not were let go of.
    pub(crate) forgotten: u64,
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
    /// they handled anything, how many rows of the ledger it does not write
    /// were passed over, how many wakes of no job of the application's were let
    /// go of, and each thing that broke, with its fault. A
    /// job's run is the application's to log, which it does as it fires it.
    pub(crate) fn lines(&self) -> Vec<(bool, String)> {
        let mut lines = Vec::new();
        if self.polled != Polled::default() {
            lines.push((false, self.polled.to_string()));
        }
        if self.unreadable > 0 {
            let line = format!(
                "rows of the scheduled jobs passed over, as they could not be read: {}",
                self.unreadable
            );
            lines.push((true, line));
        }
        if self.forgotten > 0 {
            let line = format!(
                "wakes let go of, as the application has no such job: {}",
                self.forgotten
            );
            lines.push((false, line));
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
    let now = clock.now();
    let read = async {
        ledger.lay_out().await?;
        let names = names(app);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        ticked.forgotten = ledger.forget(&names, now).await?;
        Ok::<_, LedgerError>((ledger.read().await?, ledger.wakes(now).await?))
    };
    let (entries, wakes) = match read.await {
        Ok(read) => read,
        Err(broke) => {
            ticked.broke.push(Broke::Ledger(broke));
            return;
        }
    };
    ticked.unreadable = entries.unreadable().saturating_add(wakes.unreadable());
    for (name, when) in app.jobs() {
        let own = claimed(ledger.take(&entries, name, when, now).await, ticked);
        let job = Job { name, own, now };
        run_job(&ledger, &wakes, job, clock, app, ticked).await;
    }
    for name in app.moments() {
        // A moment past the last instant a tick can be has not come. One a run
        // left where it was runs again at the next tick, the platform's pause
        // between two ticks the only one.
        let moment = app.moment(name).await;
        let moment = moment.and_then(|due| Timestamp::try_from(due).ok());
        let own = match moment {
            Some(moment) => {
                let taken = ledger.take_moment(&entries, name, moment, Duration::ZERO, now);
                claimed(taken.await, ticked)
            }
            None => None,
        };
        let job = Job { name, own, now };
        run_job(&ledger, &wakes, job, clock, app, ticked).await;
    }
}

/// A job at a tick.
struct Job<'a> {
    name: &'a str,
    /// The instant its schedule or its moment has it run for, where this tick
    /// claimed that.
    own: Option<SystemTime>,
    /// The tick's instant.
    now: Timestamp,
}

/// Runs `job` of `app` for its own instant, and else for the last of `wakes`
/// this tick claims of it; and keeps the job it wakes in `ledger`.
async fn run_job<S, C, X>(
    ledger: &Ledger<S>,
    wakes: &Wakes,
    job: Job<'_>,
    clock: &C,
    app: &App<X>,
    ticked: &mut Ticked,
) where
    S: Sql,
    C: Clock,
    X: Send + Sync + 'static,
{
    let Job { name, own, now } = job;
    // The claim of its own instant took the wakes that have come with it.
    let due = match (own, wakes.due(name, now)) {
        (None, Some(at)) => claimed(ledger.take_wake(name, at, now).await, ticked),
        (own, _) => own,
    };
    let Some(due) = due else {
        return;
    };
    match app.fire(name, due).await {
        Ok(Some(wake)) => {
            if let Err(broke) = woken(ledger, clock, &names(app), &wake).await {
                ticked.broke.push(broke);
            }
        }
        Ok(None) => {}
        Err(failed) => ticked.broke.push(Broke::Job(failed)),
    }
}

/// The instant `taken` has this tick run a job for, where it claimed a run: an
/// instant the machine's clock cannot hold is none. What broke is added to
/// `ticked`.
fn claimed(taken: Result<Taken, LedgerError>, ticked: &mut Ticked) -> Option<SystemTime> {
    match taken {
        Ok(Taken::Run(due)) => SystemTime::try_from(due).ok(),
        Ok(_) => None,
        Err(broke) => {
            ticked.broke.push(Broke::Ledger(broke));
            None
        }
    }
}

/// Keeps `wake`, which an answer of `app` carries, in the ledger over `sql`,
/// laid out where it is not, for the first tick at or after its instant.
///
/// # Errors
///
/// What broke: the job is not woken.
pub(crate) async fn keep<S, C, X>(
    sql: &S,
    clock: &C,
    app: &App<X>,
    wake: &Wake,
) -> Result<(), Broke>
where
    S: Sql,
    C: Clock,
    X: Send + Sync + 'static,
{
    keep_of(sql, clock, &names(app), wake).await
}

/// The same of `wake`, which the work a handler left answers, `names` the jobs
/// of the application.
///
/// # Errors
///
/// What broke: the job is not woken.
pub(crate) async fn keep_of<S: Sql, C: Clock>(
    sql: &S,
    clock: &C,
    names: &[String],
    wake: &Wake,
) -> Result<(), Broke> {
    let ledger = Ledger::new(sql);
    ledger.lay_out().await.map_err(Broke::Ledger)?;
    woken(&ledger, clock, names, wake).await
}

/// The name of each job of `app`.
pub(crate) fn names<X: Send + Sync + 'static>(app: &App<X>) -> Vec<String> {
    let jobs = app.jobs().map(|(job, _)| job).chain(app.moments());
    jobs.map(str::to_owned).collect()
}

/// Holds `wake` of a job of `names` in `ledger`: at its instant, or at `clock`'s
/// now where that has passed.
async fn woken<S: Sql, C: Clock>(
    ledger: &Ledger<S>,
    clock: &C,
    names: &[String],
    wake: &Wake,
) -> Result<(), Broke> {
    let name = wake.job();
    if !names.iter().any(|job| job == name) {
        let said = format!("the job `{name}` was to be woken, and the application has none");
        return Err(Broke::Unwoken(said));
    }
    let now = SystemTime::try_from(clock.now()).unwrap_or(SystemTime::UNIX_EPOCH);
    let Ok(at) = Timestamp::try_from(wake.fires_at(now)) else {
        let said = format!("the job `{name}` was to be woken at an instant past the last there is");
        return Err(Broke::Unwoken(said));
    };
    ledger.wake(name, at).await.map_err(|broke| match broke {
        LedgerError::Full => Broke::Unwoken(format!("the job `{name}` is not woken: {broke}")),
        broke => Broke::Ledger(broke),
    })
}

/// Polls `queues` through the table of `sql`, as `polling` says.
async fn poll<S, C>(sql: &S, clock: &C, queues: &Queues, polling: Polling, ticked: &mut Ticked)
where
    S: Sql,
    C: Clock,
{
    let claims = polling.claims;
    let Ok(queue) = SqlQueue::new(sql, clock, claims.visibility) else {
        ticked.broke.push(Broke::Visibility);
        return;
    };
    let queue = queue.batch(claims.batch).remembering(claims.remembered);
    if let Err(fault) = ticked.polled.rounds(&queue, queues, polling.rounds).await {
        ticked.broke.push(Broke::Queues(fault));
    }
}

// The tests run over SQLite, which is not built for a component.
#[cfg(test)]
#[cfg(not(target_family = "wasm"))]
mod tests;
