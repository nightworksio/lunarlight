//! An application with its context's type forgotten, as an isolate keeps
//! the one it serves.

use http::HeaderMap;
use http::request::Parts;
use lunarlight_moth::{App, Hold, Refusal, Response, Runs};
use lunarlight_moth_fetch_handler::Answering;
use lunarlight_moth_queue::{AppQueues, Consumers};
use lunarlight_moth_workflow::{AppWorkflows, KeptWorkflows};
use lunarlight_port::Boxed;
use lunarlight_queue::Queues;
use lunarlight_workflow::Workflows;

/// What a Worker runs of an application beside its requests: what any host
/// over Fetch runs, its scheduled jobs here by a cron trigger and the work
/// it does once it has answered through `waitUntil`; the consumers of its
/// queues by Workers Queues; and its workflows on Cloudflare's.
///
/// Cloudflare's edge packs what a Worker answers, by the client's
/// `Accept-Encoding`, so the application packs nothing.
pub(crate) fn runs() -> Runs {
    lunarlight_moth_fetch_handler::runs(true)
        .feature::<Consumers>()
        .feature::<KeptWorkflows>()
}

/// What a Worker asks of its application beyond what any host over Fetch
/// asks, [`Answering`]: a request handed past the router to a connection
/// the host holds admitted or refused, the consumers of its queues and its
/// workflows.
///
/// An isolate keeps one application for all its events, and the code that
/// takes an event is no generic of the application's context, as the
/// runtime calls it by a name of its own.
pub(crate) trait Application: Answering {
    /// What its guards make of the request of `head`, which the host
    /// hands to a connection it holds past the router, with what its
    /// admissions found put beside it: the headers that carry on, or the
    /// answer in the connection's place.
    fn admit<'a>(&'a self, head: &'a mut Parts) -> Boxed<'a, Result<HeaderMap, Response>>;

    /// The answer to the request of `head`, admitted, that the connection
    /// it opens refused.
    fn refuse(&self, head: &Parts, refusal: Refusal) -> Response;

    /// The consumers of its queues, where it consumes any.
    fn queues(&self) -> Option<&Queues>;

    /// Its workflows: none where it keeps none, so that an instance another
    /// version started waits for that version, as one of any workflow it has
    /// not does.
    fn workflows(&self) -> Workflows;
}

impl<C: Send + Sync + 'static, K: Hold> Application for App<C, K> {
    fn admit<'a>(&'a self, head: &'a mut Parts) -> Boxed<'a, Result<HeaderMap, Response>> {
        Box::pin(App::admit(self, head))
    }

    fn refuse(&self, head: &Parts, refusal: Refusal) -> Response {
        App::refuse(self, head, refusal)
    }

    fn queues(&self) -> Option<&Queues> {
        AppQueues::queues(self)
    }

    fn workflows(&self) -> Workflows {
        AppWorkflows::workflows(self).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
