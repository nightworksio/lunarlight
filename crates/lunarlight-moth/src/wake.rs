//! A job an answer leaves to be run later, beside the answer.

use std::time::SystemTime;

use crate::Response;

/// A job of the application an answer asks to be run at an instant, rather
/// than now: work a request starts that is to be done once the answer is
/// sent and some time has passed, such as steps that wait for others to
/// settle.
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
/// A host that can wait past its answer runs it then, or hands it to a
/// timer of the platform's; one that cannot leaves it, and its documentation
/// says so.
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

    /// The instant it is to be run at, which it is fired for.
    #[must_use]
    pub const fn instant(&self) -> SystemTime {
        self.at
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

#[cfg(test)]
mod tests;
