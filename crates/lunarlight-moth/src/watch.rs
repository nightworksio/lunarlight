//! What a part of an application that the core does not know is told of
//! each request and each job: as it begins, and how it ended.

use std::error::Error;
use std::fmt;
use std::time::SystemTime;

use http::StatusCode;
use http::request::Parts;
use lunarlight_http::PathTemplate;
use lunarlight_trace::SpanContext;

use crate::ids::RequestId;

/// What is told of each request an application answers and of each job it
/// runs, as each begins and as it ends: a feature crate's tracing, or its
/// metrics.
///
/// The core names no feature crate, so it reaches none of them and none
/// reaches into it: an application hands each watch it takes to
/// [`App::watch`](crate::App::watch), and the pipeline tells it of each
/// request before it is routed, and of how it was answered once its
/// response is written, and of each job a host fires. A watch is told and
/// returns, as an extractor reads and returns: what has to wait, such as
/// what it keeps being sent elsewhere, is done from what it kept by an
/// [`After`](crate::After), once the application has answered.
pub trait Watch: Send + Sync {
    /// The request of `request` begun, before it is routed or held to the
    /// body limit, with its id where it has one; and what is told how it
    /// ended, or `None` where the watch follows it no further.
    ///
    /// `request` is its method, its target, its headers and what the host
    /// put beside it. What the watch puts beside it, in its extensions, its
    /// handler reads through an extractor of the watch's crate: the context
    /// of the trace the request is a part of, say.
    fn request(&self, request: &mut Parts, id: Option<&RequestId>) -> Option<Box<dyn Watching>>;

    /// The job `name` begun, run for the instant `due`; and what is told
    /// how it ended, or `None` where the watch follows it no further, as
    /// it follows none unless it says otherwise.
    fn job(&self, _name: &str, _due: SystemTime) -> Option<Box<dyn Watching>> {
        None
    }
}

/// What a [`Watch`] follows one request or one job with, which is told how
/// it ended, once.
///
/// One that is dropped untold followed a request whose answer was dropped
/// before it was written, as a host drops one whose client went away.
pub trait Watching: Send {
    /// The span it follows the request or the job with, which each line
    /// that is logged of it says it belongs to: that of a watch that
    /// traces, and none of any other.
    fn context(&self) -> Option<SpanContext> {
        None
    }

    /// What it followed ended as `ended` says.
    fn ended(self: Box<Self>, ended: &Ended<'_>);
}

/// How a request or a job ended.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum Ended<'e> {
    /// The request was answered with `status`, by the route of the
    /// template `route` where one answered it.
    Answered {
        /// The status of its response.
        status: StatusCode,
        /// The template of the route that answered it, where a route did:
        /// none for a request [`App::fallback`](crate::App::fallback)
        /// answered, so that no path a client wrote names a metric.
        route: Option<&'e PathTemplate>,
    },
    /// The job ran.
    Ran,
    /// The job failed with `fault`, whose words name the job and not what
    /// broke, as its log line does.
    Failed {
        /// Why it failed.
        fault: &'e (dyn Error + 'static),
    },
}

/// Its kind, and a request's status and route: a job's fault is its own to
/// show.
impl fmt::Debug for Ended<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Answered { status, route } => f
                .debug_struct("Answered")
                .field("status", status)
                .field("route", &route.map(PathTemplate::as_str))
                .finish(),
            Self::Ran => f.write_str("Ran"),
            Self::Failed { .. } => f.debug_struct("Failed").finish_non_exhaustive(),
        }
    }
}

/// The span the lines of what `watching` follows belong to: that of the
/// first that traces it.
pub(crate) fn trace(watching: &[Box<dyn Watching>]) -> Option<SpanContext> {
    watching.iter().find_map(|each| each.context())
}

/// Tells each of `watching` that what it followed ended as `ended` says.
pub(crate) fn ended(watching: Vec<Box<dyn Watching>>, ended: &Ended<'_>) {
    for each in watching {
        each.ended(ended);
    }
}

#[cfg(test)]
mod tests;
