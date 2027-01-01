//! Scheduled jobs: work an application declares with a cron schedule or an
//! interval of `lunarlight-schedule`'s, which its host runs at each of their
//! instants, from its own trigger, or at a moment the application names
//! each time its host asks.

use std::error::Error;
use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use lunarlight_port::Boxed;
use lunarlight_schedule::When;

use crate::log::Logger;
use crate::start::Fault;
use crate::wake::Wake;

/// What a run of a job comes to, its types forgotten: the job it wakes, where
/// it wakes one.
type Came = Result<Option<Wake>, Fault>;

/// A job's work with its types forgotten, as the application holds it.
type Work<C> = Box<dyn Fn(Arc<C>, Fired) -> Boxed<'static, Came> + Send + Sync>;

/// What a job of a moment asks for the moment it is next to run at, with its
/// types forgotten.
type Asking<C> =
    Box<dyn Fn(Arc<C>) -> Boxed<'static, Result<Option<SystemTime>, Fault>> + Send + Sync>;

/// When a job fires.
enum Trigger<C> {
    /// At each instant of a schedule or an interval, which a host reads
    /// ahead of time.
    When(When),
    /// At the moment the application names, which a host asks for each time
    /// it looks, as it may be another each time: the earliest of what the
    /// application holds, say.
    Moment(Asking<C>),
}

/// A job an application declares: its name, when it fires, and its work.
pub(crate) struct Job<C> {
    /// What the application calls it, which its host addresses it by.
    pub(crate) name: String,
    /// When it fires.
    trigger: Trigger<C>,
    /// What it does.
    work: Work<C>,
}

impl<C: Send + Sync + 'static> Job<C> {
    /// The job `name`, doing `work` at each instant of `when`.
    pub(crate) fn new<J, F, R, E>(name: String, when: When, work: J) -> Self
    where
        J: Fn(Arc<C>, Fired) -> F + Send + Sync + 'static,
        F: Future<Output = Result<R, E>> + Send + 'static,
        R: Done,
        E: Error + Send + Sync + 'static,
    {
        Self {
            name,
            trigger: Trigger::When(when),
            work: forgotten(work),
        }
    }

    /// The job `name`, doing `work` at the moment `moment` names each time
    /// it is asked.
    pub(crate) fn at<M, G, D, J, F, R, E>(name: String, moment: M, work: J) -> Self
    where
        M: Fn(Arc<C>) -> G + Send + Sync + 'static,
        G: Future<Output = Result<Option<SystemTime>, D>> + Send + 'static,
        D: Error + Send + Sync + 'static,
        J: Fn(Arc<C>, Fired) -> F + Send + Sync + 'static,
        F: Future<Output = Result<R, E>> + Send + 'static,
        R: Done,
        E: Error + Send + Sync + 'static,
    {
        let asking: Asking<C> = Box::new(move |context| {
            let asked = moment(context);
            Box::pin(async move { asked.await.map_err(|fault| Box::new(fault) as Fault) })
        });
        Self {
            name,
            trigger: Trigger::Moment(asking),
            work: forgotten(work),
        }
    }

    /// When it fires, where it fires at the instants of a schedule or an
    /// interval.
    pub(crate) const fn when(&self) -> Option<&When> {
        match &self.trigger {
            Trigger::When(when) => Some(when),
            Trigger::Moment(_) => None,
        }
    }

    /// Whether it fires at a moment the application names.
    pub(crate) const fn is_moment(&self) -> bool {
        matches!(self.trigger, Trigger::Moment(_))
    }

    /// The moment it is next to run at, asked of the application, which has
    /// not begun; none where it fires at the instants of a schedule.
    pub(crate) fn moment(
        &self,
        context: Arc<C>,
    ) -> Option<Boxed<'static, Result<Option<SystemTime>, Fault>>> {
        match &self.trigger {
            Trigger::Moment(asking) => Some(asking(context)),
            Trigger::When(_) => None,
        }
    }

    /// Its work for the instant `due`, which has not begun.
    pub(crate) fn run(&self, context: Arc<C>, fired: Fired) -> Boxed<'static, Came> {
        (self.work)(context, fired)
    }
}

/// `work` with its types forgotten.
fn forgotten<C, J, F, R, E>(work: J) -> Work<C>
where
    J: Fn(Arc<C>, Fired) -> F + Send + Sync + 'static,
    F: Future<Output = Result<R, E>> + Send + 'static,
    R: Done,
    E: Error + Send + Sync + 'static,
{
    Box::new(move |context, fired| {
        let running = work(context, fired);
        Box::pin(async move {
            let came = running.await;
            came.map(Done::wake)
                .map_err(|fault| Box::new(fault) as Fault)
        })
    })
}

/// What a job answers once it did its work: nothing, `()`, or the job it
/// leaves to be run later, a [`Wake`], or an `Option` of one where there may be
/// none.
///
/// The host takes the wake as it takes one a handler puts on its answer, and
/// does the same with it. A job that failed answers its error and wakes
/// nothing.
///
/// ```
/// use std::sync::Arc;
/// use std::time::SystemTime;
///
/// use lunarlight_moth::{App, Fired, Wake};
/// use lunarlight_schedule::Interval;
///
/// /// Sends the posts that are due, and wakes itself for the next.
/// async fn post(next: Arc<Option<SystemTime>>, _: Fired) -> Result<Option<Wake>, std::io::Error> {
///     Ok(next.map(|at| Wake::at("post", at)))
/// }
///
/// let app = App::new(None).schedule("post", Interval::minutes(60)?, post)?;
/// # drop(app);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait Done: Send + 'static {
    /// The job it leaves to be run later, where it leaves one.
    fn wake(self) -> Option<Wake>;
}

impl Done for () {
    fn wake(self) -> Option<Wake> {
        None
    }
}

impl Done for Wake {
    fn wake(self) -> Option<Wake> {
        Some(self)
    }
}

impl Done for Option<Wake> {
    fn wake(self) -> Option<Wake> {
        self
    }
}

/// The instants of `when` after `after` and no later than
/// `until`, in order: none where either is outside the range a schedule
/// reads.
pub(crate) fn fires(
    when: &When,
    after: SystemTime,
    until: SystemTime,
) -> impl Iterator<Item = SystemTime> + '_ {
    let after = after.try_into().ok();
    after
        .into_iter()
        .flat_map(|after| when.fires(after))
        .map_while(|at| SystemTime::try_from(at).ok())
        .take_while(move |at| *at <= until)
}

/// The first instant of `when` after `after`, where there is one
/// a host's clock can hold.
pub(crate) fn next(when: &When, after: SystemTime) -> Option<SystemTime> {
    let at = when.next_after(after.try_into().ok()?)?;
    SystemTime::try_from(at).ok()
}

/// How long a host that keeps a timer of its own waits at most before it
/// looks at a job of a moment again: a moment the application names sooner
/// meanwhile is run within a minute of it.
pub const LOOK_EVERY: Duration = Duration::from_secs(60);

/// When a host that keeps a timer of its own next looks at a job of a
/// moment, at `now`, where the application names `moment` and the host last
/// ran the job for `ran`.
///
/// It is the moment, where that is after the last run or there was none,
/// but no later than [`LOOK_EVERY`] from now, so a moment named sooner
/// meanwhile is seen. Otherwise it is [`LOOK_EVERY`] from now: a moment a
/// run left where it was, as one that failed leaves it, runs again a minute
/// later, and not over and over.
///
/// ```
/// use std::time::{Duration, SystemTime};
///
/// use lunarlight_moth::{LOOK_EVERY, next_look};
///
/// let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
/// let soon = now + Duration::from_secs(5);
/// assert_eq!(next_look(Some(soon), None, now), soon);
/// assert_eq!(next_look(Some(soon), Some(soon), now), now + LOOK_EVERY);
/// assert_eq!(next_look(None, None, now), now + LOOK_EVERY);
/// ```
#[must_use]
pub fn next_look(
    moment: Option<SystemTime>,
    ran: Option<SystemTime>,
    now: SystemTime,
) -> SystemTime {
    let again = now.checked_add(LOOK_EVERY).unwrap_or(now);
    match moment {
        Some(moment) if ran.is_none_or(|ran| moment > ran) => moment.min(again),
        _ => again,
    }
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
    /// The job `name`, due at `due`, logging through `logger`.
    pub(crate) fn new(name: &str, due: SystemTime, logger: Logger) -> Self {
        Self {
            name: name.to_owned(),
            due,
            logger,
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
