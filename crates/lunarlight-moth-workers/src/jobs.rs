//! The application's scheduled jobs, fired from a Worker's cron trigger.

use std::fmt;
use std::time::{Duration, SystemTime};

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

/// Runs each job of `app` due since the trigger last fired, the trigger
/// firing every `every` and this time for `milliseconds` after the Unix
/// epoch; answers how many ran.
///
/// The jobs are the application's, each a schedule of its own read on a
/// zone's wall clock, and a cron trigger is the platform's, read in UTC.
/// So the trigger is no job's: it fires every `every`, and each firing
/// runs the jobs due after the one before it and no later than its own
/// instant, each for the instant it was due at, in the order they are due.
/// A firing that is late runs what fell due before it, and no job is run
/// by two firings.
///
/// Each job runs whether those before it failed: one job's fault is no
/// other's.
pub(crate) async fn fire(
    app: &dyn Application,
    milliseconds: f64,
    every: Duration,
) -> Result<usize, Unfired> {
    let until = instant(milliseconds).ok_or(Unfired::Untimed)?;
    // A firing's instant counts from the epoch, so the window before it is
    // read from no earlier, on a system whose clock reaches before the
    // epoch as on one whose clock does not.
    let after = until
        .checked_sub(every)
        .map_or(SystemTime::UNIX_EPOCH, |after| {
            after.max(SystemTime::UNIX_EPOCH)
        });
    let due = app.due(after, until);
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

#[cfg(test)]
mod tests;
