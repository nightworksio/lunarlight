//! A tick of Spin's cron trigger, made the runs of an application's
//! scheduled jobs that are due and a poll of its queues.
//!
//! Spin's cron trigger calls the component on a schedule of its own, given
//! in the manifest, and on every instance of Spin that runs it. So what a
//! tick runs is decided by the database, and not by the trigger: a table,
//! `lunarlight_cron`, holds for each job the instant its schedule was last
//! read up to. A tick reads the table, and a job whose schedule fired after
//! that instant and no later than now is due. Of the ticks that find a job
//! due at once, the one that moves its instant on from the one it read, in
//! one statement whose `WHERE` holds it to that instant, runs it, and the
//! others change nothing and run nothing.
//!
//! A job whose schedule fired more than once since it last ran, because no
//! tick came for a while, runs once, for the last of those instants: a job
//! that fell behind does not run over and over to catch up. A job the table
//! does not know yet is written in with the instant of the tick that first
//! sees it, and runs from its next instant on, so that a job added to a
//! running application does not run at once for an instant before it was
//! added.
//!
//! A job of a moment, `App::schedule_at`, is looked at by each tick: one
//! whose moment the application names as come by now is due, and runs for
//! that moment. Its row holds the tick it last ran at, and the tick that
//! moves it on to its own runs the job, so it runs once a tick at most
//! however many instances tick at once. A moment a run left where it was
//! runs again at the next tick. A job of a moment the table does not know
//! yet is written in as never run, and runs at the first tick that finds
//! its moment come.

use std::fmt;
use std::time::{Duration, SystemTime};

use lunarlight_clock::{Clock, Timestamp};
use lunarlight_moth::{App, JobError};
use lunarlight_moth_queue::AppQueues;
use lunarlight_queue::{Polled, Queues, SqlQueue};
use lunarlight_store::{
    Answer, MigrateError, Migration, Sql, Statement, StoreError, Value, migrate,
};

use crate::config::Polling;
use crate::start::Handed;

/// The name of the list the table's layout is migrated by.
const HISTORY: &str = "lunarlight-cron";

/// The table of the instants each job's schedule was read up to, by the
/// job's name, in milliseconds since the Unix epoch.
const TABLE: &str =
    "CREATE TABLE lunarlight_cron (job TEXT NOT NULL PRIMARY KEY, ran_to BIGINT NOT NULL)";

/// Makes the table `lunarlight_cron` where it is not made, through the
/// store's [`migrate`], under the history `lunarlight-cron`. Once it is
/// made, a call costs one read.
async fn lay_out(sql: &impl Sql) -> Result<usize, MigrateError> {
    let layout = Migration::new("the table of the scheduled jobs", [TABLE]);
    migrate(sql, HISTORY, &[layout]).await
}

/// What went wrong in a tick, which the rest of the tick ran past.
#[derive(Debug)]
pub(crate) enum Broke {
    /// The table of the scheduled jobs could not be made.
    Layout(MigrateError),
    /// The table of the scheduled jobs could not be read or written.
    Table(StoreError),
    /// The table held a row this host did not write.
    Row,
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
            Self::Layout(_) => "the table of the scheduled jobs could not be made".to_owned(),
            Self::Table(_) => "the table of the scheduled jobs could not be read".to_owned(),
            Self::Row => "the table of the scheduled jobs holds a row of no job".to_owned(),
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
        let said = self.said();
        match self {
            Self::Layout(fault) => write!(f, "{said}: {fault}"),
            Self::Table(fault) | Self::Queues(fault) => write!(f, "{said}: {fault}"),
            Self::Row | Self::Job(_) | Self::Visibility => f.write_str(&said),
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

/// Runs each job of `app` that is due, as the module says.
async fn run_due<S, C, X>(sql: &S, clock: &C, app: &App<X>, ticked: &mut Ticked)
where
    S: Sql,
    C: Clock,
    X: Send + Sync + 'static,
{
    if let Err(fault) = lay_out(sql).await {
        ticked.broke.push(Broke::Layout(fault));
        return;
    }
    let read = Statement::query("SELECT job, ran_to FROM lunarlight_cron", Vec::new());
    let rows = match sql.transaction(vec![read]).await {
        Ok(answers) => Answer::first(answers).rows,
        Err(fault) => {
            ticked.broke.push(Broke::Table(fault));
            return;
        }
    };
    let known: Option<Vec<(&str, i64)>> = rows.iter().map(Vec::as_slice).map(row_of).collect();
    let Some(known) = known else {
        ticked.broke.push(Broke::Row);
        return;
    };
    let now = clock.now();
    let at = now.as_millisecond();
    for (name, schedule) in app.jobs() {
        let seen = known.iter().find(|(job, _)| *job == name);
        let Some(&(_, ran_to)) = seen else {
            if let Err(fault) = met(sql, name, at).await {
                ticked.broke.push(Broke::Table(fault));
            }
            continue;
        };
        // The schedule is read from the instant it was read up to, which
        // is now less what has passed since, to the last instant it fires
        // at no later than now.
        let since = behind(at, ran_to).and_then(|by| now.checked_sub(by).ok());
        let fires = since.map(|since| schedule.fires(since).take_while(|fire| *fire <= now));
        let last = fires.and_then(Iterator::last);
        let Some(due) = last.and_then(|last| SystemTime::try_from(last).ok()) else {
            continue;
        };
        match claim(sql, name, ran_to, at).await {
            Ok(true) => {
                if let Err(failed) = app.fire(name, due).await {
                    ticked.broke.push(Broke::Job(failed));
                }
            }
            Ok(false) => {}
            Err(fault) => ticked.broke.push(Broke::Table(fault)),
        }
    }
    run_moments(sql, now, app, &known, ticked).await;
}

/// What the row of a job of a moment holds where it never ran: an instant
/// before every tick's.
const NEVER: i64 = i64::MIN;

/// Runs each job of a moment of `app` whose moment has come by the tick's
/// instant, `now`, where the table, as `known` reads it, holds that no tick
/// of that instant or after it ran it.
///
/// A moment past the last instant a tick can be has not come.
async fn run_moments<S, X>(
    sql: &S,
    now: Timestamp,
    app: &App<X>,
    known: &[(&str, i64)],
    ticked: &mut Ticked,
) where
    S: Sql,
    X: Send + Sync + 'static,
{
    let at = now.as_millisecond();
    for name in app.moments() {
        let moment = app.moment(name).await;
        let come =
            |moment: &SystemTime| Timestamp::try_from(*moment).is_ok_and(|moment| moment <= now);
        let Some(due) = moment.filter(come) else {
            continue;
        };
        let ran_to = if let Some(&(_, ran_to)) = known.iter().find(|(job, _)| *job == name) {
            ran_to
        } else {
            if let Err(fault) = met(sql, name, NEVER).await {
                ticked.broke.push(Broke::Table(fault));
                continue;
            }
            NEVER
        };
        // A tick of this instant ran it, or a machine whose clock is ahead
        // did, which is not run again until now reaches it.
        if ran_to >= at {
            continue;
        }
        match claim(sql, name, ran_to, at).await {
            Ok(true) => {
                if let Err(failed) = app.fire(name, due).await {
                    ticked.broke.push(Broke::Job(failed));
                }
            }
            Ok(false) => {}
            Err(fault) => ticked.broke.push(Broke::Table(fault)),
        }
    }
}

/// A row of the table: a job's name and the instant its schedule was read
/// up to.
fn row_of(row: &[Value]) -> Option<(&str, i64)> {
    match row {
        [Value::Text(name), Value::Integer(ran_to)] => Some((name.as_str(), *ran_to)),
        _ => None,
    }
}

/// How long before `at` the instant `ran_to` is, both in milliseconds
/// since the Unix epoch; nothing where it is after `at`, written by a
/// machine whose clock is ahead, which is not due until now reaches it.
fn behind(at: i64, ran_to: i64) -> Option<Duration> {
    let behind = u64::try_from(at.checked_sub(ran_to)?).ok()?;
    Some(Duration::from_millis(behind))
}

/// Writes in `name`, a job the table does not know yet, as read up to
/// `at`. A tick that wrote it in first leaves it as it wrote it.
async fn met(sql: &impl Sql, name: &str, at: i64) -> Result<(), StoreError> {
    let dialect = sql.dialect();
    let text = format!(
        "INSERT INTO lunarlight_cron (job, ran_to) VALUES ({}, {}) ON CONFLICT (job) DO NOTHING",
        dialect.at(1),
        dialect.at(2)
    );
    let written = Statement::change(text, vec![name.into(), at.into()]);
    sql.transaction(vec![written]).await.map(|_| ())
}

/// Claims the run of `name` that is due: moves its instant from `ran_to`,
/// the one this tick read, to `at`, and answers whether this tick moved
/// it, which no other tick then can.
async fn claim(sql: &impl Sql, name: &str, ran_to: i64, at: i64) -> Result<bool, StoreError> {
    let dialect = sql.dialect();
    let text = format!(
        "UPDATE lunarlight_cron SET ran_to = {} WHERE job = {} AND ran_to = {}",
        dialect.at(1),
        dialect.at(2),
        dialect.at(3)
    );
    let moved = Statement::change(text, vec![at.into(), name.into(), ran_to.into()]);
    let answers = sql.transaction(vec![moved]).await?;
    Ok(Answer::first(answers).changed > 0)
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
