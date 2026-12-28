//! The application's scheduled jobs, fired from a Worker's cron trigger.

use std::fmt;
use std::time::{Duration, SystemTime};

use lunarlight_moth::JobError;

use crate::application::Application;

/// How often the cron trigger fires unless the Worker says otherwise: each
/// minute, `* * * * *`, the finest a cron trigger fires.
pub(crate) const MINUTE: Duration = Duration::from_secs(60);

/// The time `milliseconds` after the Unix epoch, where it is a time: a
/// whole number of milliseconds, none before the epoch.
///
/// The runtime hands a firing's time over as JavaScript's number of
/// milliseconds, which is read back through its decimal writing: one that
/// is not a whole number, or is negative, infinite or not a number, is
/// written as no `u64` is.
pub(crate) fn instant(milliseconds: f64) -> Option<SystemTime> {
    let milliseconds = milliseconds.to_string().parse::<u64>().ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(milliseconds))
}

/// Why the jobs of a firing were not all run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unfired {
    /// The time the trigger was set to fire at is no time.
    Untimed,
    /// These jobs failed, by their names, each logged by the application
    /// as it failed.
    Failed(Vec<String>),
}

/// The jobs by their names alone, as the application's own errors name
/// them: a fault's words may quote what it connected to.
impl fmt::Display for Unfired {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Untimed => f.write_str("the cron trigger fired with no time it was set for"),
            Self::Failed(names) => {
                let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
                write!(f, "the jobs {} failed", names.join(", "))
            }
        }
    }
}

/// The jobs of an application that a cron trigger of their own fires, each
/// with the expression the trigger is written with.
///
/// An application's job has a schedule in its code, and a cron trigger is
/// written where the Worker is deployed, often by somebody who writes no code.
/// A job named here is fired when that trigger says and at no other time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Crons(Vec<(String, String)>);

impl Crons {
    /// The same, with `job`, one of `jobs`, fired by the trigger `cron`.
    ///
    /// # Errors
    ///
    /// [`JobError::Unknown`] where it is none of `jobs`, and
    /// [`JobError::Repeated`] where a trigger fires it already.
    pub(crate) fn firing<'j>(
        mut self,
        cron: String,
        job: &str,
        mut jobs: impl Iterator<Item = &'j str>,
    ) -> Result<Self, JobError> {
        let name = job.to_owned();
        if !jobs.any(|known| known == job) {
            return Err(JobError::Unknown { name });
        }
        if self.fires(job) {
            return Err(JobError::Repeated { name });
        }
        self.0.push((cron, name));
        Ok(self)
    }

    /// Whether a trigger of its own fires `job`.
    fn fires(&self, job: &str) -> bool {
        self.0.iter().any(|(_, named)| named == job)
    }

    /// The jobs the trigger `cron` fires, in the order they were named.
    fn of(&self, cron: &str) -> Vec<&str> {
        let own = self.0.iter().filter(|(written, _)| written == cron);
        own.map(|(_, job)| job.as_str()).collect()
    }
}

/// A firing of a cron trigger, as the runtime hands it over.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Firing<'f> {
    /// The expression of the trigger that fired, as the deployment writes it.
    pub(crate) cron: &'f str,
    /// The instant it was set to fire at, in milliseconds after the Unix
    /// epoch.
    pub(crate) milliseconds: f64,
}

/// Runs the jobs of `app` that `firing` is of; answers how many ran.
///
/// The jobs `crons` names its trigger for run for the firing's instant.
/// Where it names none, the trigger is the one of every other job, as
/// [`swept`] says.
///
/// Each job runs whether those before it failed: one job's fault is no
/// other's.
pub(crate) async fn fire(
    app: &dyn Application,
    firing: Firing<'_>,
    crons: &Crons,
    every: Duration,
) -> Result<usize, Unfired> {
    let until = instant(firing.milliseconds).ok_or(Unfired::Untimed)?;
    let named = crons.of(firing.cron);
    let due = if named.is_empty() {
        let mut due = swept(app, until, every);
        due.retain(|(name, _)| !crons.fires(name));
        due
    } else {
        let named = named.into_iter();
        named.map(|name| (name.to_owned(), until)).collect()
    };
    let mut failed = Vec::new();
    for (name, at) in &due {
        if app.fire(name, *at).await.is_err() {
            failed.push(name.clone());
        }
    }
    if failed.is_empty() {
        Ok(due.len())
    } else {
        Err(Unfired::Failed(failed))
    }
}

/// Each job of `app` due since the trigger of every `every` last fired, this
/// time for `until`, with the instant it is due at.
///
/// The jobs are the application's, each a schedule of its own read on a
/// zone's wall clock, and a cron trigger is the platform's, read in UTC.
/// So the trigger is no job's: it fires every `every`, and each firing
/// runs the jobs due after the one before it and no later than its own
/// instant, each for the instant it was due at, in the order they are due.
/// A firing that is late runs what fell due before it, and no job is run
/// by two firings.
fn swept(app: &dyn Application, until: SystemTime, every: Duration) -> Vec<(String, SystemTime)> {
    // A firing's instant counts from the epoch, so the window before it is
    // read from no earlier, on a system whose clock reaches before the
    // epoch as on one whose clock does not.
    let after = until
        .checked_sub(every)
        .map_or(SystemTime::UNIX_EPOCH, |after| {
            after.max(SystemTime::UNIX_EPOCH)
        });
    app.due(after, until)
}

#[cfg(test)]
mod tests;
