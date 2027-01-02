//! A job an answer, or a job that is done, leaves to be run later.

use std::time::SystemTime;

use crate::Response;
use crate::log::Logger;
use lunarlight_log::{Level, field};

/// A job of the application that an answer, a job that is done, or the work a
/// handler left asks to be run at an instant, rather than now: work a request
/// starts that is to be done once the answer is sent and some time has passed,
/// such as steps that wait for others to settle.
///
/// A handler puts one on the answer it returns with [`Wake::on`]. It rides
/// the answer's extensions, as a connection the answer opens does, so it
/// reaches [`App::answer`](crate::App::answer) whatever the pipeline adds to
/// the answer; an answer the pipeline writes in the handler's place, a
/// refusal or a problem, carries none, as the handler's work did not happen.
/// The host takes it off before the answer is sent, so it is no part of what
/// the client is sent, and fires the job by its name for its instant, as a
/// job of the schedule is fired.
///
/// A job leaves one by answering it, as [`Done`](crate::Done) says, for
/// itself or for another: one that sends the earliest of what is held back
/// wakes itself for the next. A job that fails leaves none. Work left through a
/// [`Leave`](crate::Leave) leaves one alike, where it learns the instant only
/// once the answer is sent.
///
/// The name and the instant are all of it, so a job is one run however many
/// wakes of it have come: it does what is due by then. An instant that has
/// passed is the one it is left at, as [`fires_at`](Self::fires_at) says, so
/// the job runs at once.
///
/// # At most once
///
/// It is run at most once. A run that fails, or that is cut as its process ends,
/// is not run again for it, though the process that starts next finds every wake
/// no run took. What must be done in the end is a job of
/// [`App::schedule_at`](crate::App::schedule_at), whose moment is read of what
/// the application keeps: one that stays where it was, as the work was not done,
/// has the job run again, and a wake of that job has it run on time.
///
/// A job has at most 1,024 wakes waiting, and one more is not kept, which its
/// host logs. One run does what every wake that has come asks for, so the
/// soonest is enough, and its run wakes the next.
///
/// A host that can wait past its answer runs it then, or hands it to a
/// timer of the platform's; one that cannot leaves it, logs so through
/// [`App::unwoken`](crate::App::unwoken), and its documentation says so.
///
/// ```
/// use std::time::{Duration, SystemTime};
///
/// use lunarlight_moth::{Response, Wake};
///
/// let mut answer = Response::new(b"queued".to_vec());
/// let at = SystemTime::UNIX_EPOCH + Duration::from_secs(60);
/// Wake::at("merge", at).on(&mut answer);
/// let wake = Wake::taken(&mut answer);
/// assert_eq!(wake.as_ref().map(Wake::job), Some("merge"));
/// assert_eq!(Wake::taken(&mut answer), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wake {
    job: String,
    at: SystemTime,
}

impl Wake {
    /// The job `job`, to be run at `at`.
    #[must_use]
    pub fn at(job: impl Into<String>, at: SystemTime) -> Self {
        Self {
            job: job.into(),
            at,
        }
    }

    /// The name of the job.
    #[must_use]
    pub fn job(&self) -> &str {
        &self.job
    }

    /// The instant it is to be run at.
    #[must_use]
    pub const fn instant(&self) -> SystemTime {
        self.at
    }

    /// The instant its job is fired for, where it is left at `now`: its own,
    /// or `now` where that has passed.
    #[must_use]
    pub fn fires_at(&self, now: SystemTime) -> SystemTime {
        self.at.max(now)
    }

    /// Puts it on `response`, in place of any it held, for the host to take
    /// off.
    pub fn on(self, response: &mut Response) {
        response.extensions_mut().insert(self);
    }

    /// The one `response` holds, taken off it.
    #[must_use]
    pub fn taken(response: &mut Response) -> Option<Self> {
        response.extensions_mut().remove::<Self>()
    }
}

/// What a job answers once it did its work, and what a piece of work left
/// through a [`Leave`](crate::Leave) does: nothing, `()`, or the job it leaves
/// to be run later, a [`Wake`], or an `Option` of one where there may be none.
///
/// The host takes the wake as it takes one a handler puts on its answer, and
/// does the same with it. A job that failed answers its error and wakes
/// nothing, and so does left work that was cut, panicked or was stopped.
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

/// Logs through `logger` that `wake` is not done, as its host waits for no
/// instant.
pub(crate) fn unwoken(logger: &Logger, wake: &Wake) {
    let job = wake.job();
    let text =
        format!("the job `{job}` was to be woken, and is not: its host waits for no instant");
    let named = field("moth.job.name", job).said();
    logger.write_own(Level::Warning, &text, &[named]);
}

#[cfg(test)]
mod tests;
