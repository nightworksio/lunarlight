//! Scheduled jobs: work an application declares with a `lunarlight-schedule`
//! schedule, which its host runs when the schedule fires, from its own
//! trigger.

use std::error::Error;
use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::time::SystemTime;

use lunarlight_port::Boxed;
use lunarlight_schedule::Schedule;

use crate::log::{Logger, Logs};
use crate::start::Fault;

/// A job's work with its types forgotten, as the application holds it.
type Work<C> = Box<dyn Fn(Arc<C>, Fired) -> Boxed<'static, Result<(), Fault>> + Send + Sync>;

/// A job an application declares: its name, when it fires, and its work.
pub(crate) struct Job<C> {
    /// What the application calls it, which its host addresses it by.
    pub(crate) name: String,
    /// When it fires.
    pub(crate) schedule: Schedule,
    /// What it does.
    work: Work<C>,
}

impl<C: Send + Sync + 'static> Job<C> {
    /// The job `name`, doing `work` each time `schedule` fires.
    pub(crate) fn new<J, F, E>(name: String, schedule: Schedule, work: J) -> Self
    where
        J: Fn(Arc<C>, Fired) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(), E>> + Send + 'static,
        E: Error + Send + Sync + 'static,
    {
        let work: Work<C> = Box::new(move |context, fired| {
            let running = work(context, fired);
            Box::pin(async move { running.await.map_err(|fault| Box::new(fault) as Fault) })
        });
        Self {
            name,
            schedule,
            work,
        }
    }

    /// Its work for the instant `due`, which has not begun.
    pub(crate) fn run(&self, context: Arc<C>, fired: Fired) -> Boxed<'static, Result<(), Fault>> {
        (self.work)(context, fired)
    }
}

/// The instants `schedule` fires at after `after` and no later than
/// `until`, in order: none where either is outside the range a schedule
/// reads.
pub(crate) fn fires(
    schedule: &Schedule,
    after: SystemTime,
    until: SystemTime,
) -> impl Iterator<Item = SystemTime> + '_ {
    let after = after.try_into().ok();
    after
        .into_iter()
        .flat_map(|after| schedule.fires(after))
        .map_while(|at| SystemTime::try_from(at).ok())
        .take_while(move |at| *at <= until)
}

/// The first instant `schedule` fires at after `after`, where there is one
/// a host's clock can hold.
pub(crate) fn next(schedule: &Schedule, after: SystemTime) -> Option<SystemTime> {
    let at = schedule.next_after(after.try_into().ok()?)?;
    SystemTime::try_from(at).ok()
}

/// What a job is handed as it runs: which job, the instant it was due at,
/// and a logger whose lines pass through the application's redactor.
///
/// A host that runs a job late, or once for several instants it missed,
/// hands each the instant it was due at, so that the job does the work of
/// that instant and not of the one it runs at.
#[derive(Debug, Clone)]
pub struct Fired {
    name: String,
    due: SystemTime,
    logger: Logger,
}

impl Fired {
    /// The job `name`, due at `due`, logging to `logs`.
    pub(crate) fn new(name: &str, due: SystemTime, logs: &Arc<Logs>) -> Self {
        Self {
            name: name.to_owned(),
            due,
            logger: Logger::new(Arc::clone(logs), None),
        }
    }

    /// What the application calls the job.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The instant it was due at.
    #[must_use]
    pub const fn due(&self) -> SystemTime {
        self.due
    }

    /// What it logs through.
    #[must_use]
    pub const fn logger(&self) -> &Logger {
        &self.logger
    }
}

/// Why a job was not added, or did not run.
#[non_exhaustive]
pub enum JobError {
    /// The application already has a job of the name, which a host could
    /// not tell from it.
    Repeated {
        /// The name.
        name: String,
    },
    /// The application has no job of the name the host fired.
    Unknown {
        /// The name.
        name: String,
    },
    /// The job's work failed. Its own error is the source.
    Failed {
        /// What the application calls the job.
        name: String,
        /// The job's own error.
        fault: Fault,
    },
}

impl JobError {
    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Repeated { .. } => "repeated",
            Self::Unknown { .. } => "unknown",
            Self::Failed { .. } => "failed",
        }
    }

    /// The name of the job.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Repeated { name } | Self::Unknown { name } | Self::Failed { name, .. } => name,
        }
    }
}

/// The job's name alone: a fault's own words may quote whatever it
/// connects to, and are read through [`Error::source`] by a caller that
/// chooses to.
impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Repeated { name } => write!(f, "the application has a job `{name}` already"),
            Self::Unknown { name } => write!(f, "the application has no job `{name}`"),
            Self::Failed { name, .. } => write!(f, "the job `{name}` failed"),
        }
    }
}

/// Its kind and its job, and not its fault, as its `Display`.
impl fmt::Debug for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JobError")
            .field("kind", &self.kind())
            .field("name", &self.name())
            .finish_non_exhaustive()
    }
}

impl Error for JobError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Failed { fault, .. } => Some(&**fault),
            Self::Repeated { .. } | Self::Unknown { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests;
