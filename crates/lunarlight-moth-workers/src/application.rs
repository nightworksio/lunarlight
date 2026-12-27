//! An application with its context's type forgotten, as an isolate keeps
//! the one it serves.

use std::time::SystemTime;

use http::request::Parts;
use http::{HeaderMap, Request};
use lunarlight_clock::DynTimer;
use lunarlight_moth::{
    App, BodySource, Hold, JobError, Level, Line, Refusal, Response, Runs, Taken, Then, Unread,
};
use lunarlight_moth_queue::{AppQueues, Consumers};
use lunarlight_moth_workflow::{AppWorkflows, KeptWorkflows};
use lunarlight_port::Boxed;
use lunarlight_queue::Queues;
use lunarlight_workflow::Workflows;

/// What a Worker runs of an application beside its requests: its scheduled
/// jobs by a cron trigger, the work it does once it has answered through
/// `waitUntil`, the consumers of its queues by Workers Queues, and its
/// workflows on Cloudflare's. It reads a body and sends an answer as the
/// application asks for the one and writes the other.
///
/// Cloudflare's edge packs what a Worker answers, by the client's
/// `Accept-Encoding`, so the application packs nothing.
pub(crate) fn runs() -> Runs {
    Runs::nothing()
        .jobs()
        .afterwards()
        .packs()
        .streams()
        .feature::<Consumers>()
        .feature::<KeptWorkflows>()
}

/// What lets a request open a connection the host holds, once the
/// application's admissions put who sent it beside it.
pub(crate) type Admits<'a> = &'a (dyn Fn(&Parts) -> Result<(), Refusal> + Sync);

/// What a Worker asks of its application: a request's body read and the
/// request answered, the consumers of its queues, its workflows, its jobs
/// due and fired, the work it does once it has answered, and a line of the
/// host's own through its redactor.
///
/// An isolate keeps one application for all its events, and the code that
/// takes an event is no generic of the application's context, as the
/// runtime calls it by a name of its own.
pub(crate) trait Application {
    /// The body of a request with `headers`, read as far as the
    /// application reads one.
    fn taken(&self, headers: &HeaderMap) -> Taken;

    /// A line of the host's own, `text` at `level`, through the
    /// application's redactor.
    fn host_line(&self, level: Level, text: &str) -> Line;

    /// The application's answer to `request`.
    fn answer(&self, request: Request<Vec<u8>>) -> Boxed<'_, Response>;

    /// Whether what answers the request of `head` takes its body piece by
    /// piece.
    fn reads_pieces(&self, head: &Parts) -> bool;

    /// The application's answer to `request`, whose body its handler asks the
    /// host for, within its time by `timer`, once `admits`, where there is
    /// one, let in what its admissions found.
    fn answer_pieces<'a>(
        &'a self,
        request: Request<Box<dyn BodySource>>,
        timer: Box<dyn DynTimer + Send>,
        admits: Option<Admits<'a>>,
    ) -> Boxed<'a, Response>;

    /// The application's answer to `request`, whose body the host could not
    /// read whole, as `unread` says.
    fn answer_unread(&self, request: Request<()>, unread: Unread) -> Boxed<'_, Response>;

    /// The application's answer to `request`, which opens a connection
    /// the host holds, once `admits` let in what its admissions found.
    fn answer_admitting<'a>(
        &'a self,
        request: Request<Vec<u8>>,
        admits: Admits<'a>,
    ) -> Boxed<'a, Response>;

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

    /// Each job due after `after` and no later than `until`, by its name,
    /// with the instant it is due at, in the order they are due.
    fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(String, SystemTime)>;

    /// The run of the job `name` for the instant `due`.
    fn fire(&self, name: &str, due: SystemTime) -> Boxed<'static, Result<(), JobError>>;

    /// The work it does once it has answered, `then` saying whether the
    /// isolate goes on once it is done.
    fn afterwards(&self, then: Then) -> Option<Boxed<'static, ()>>;
}

impl<C: Send + Sync + 'static, K: Hold> Application for App<C, K> {
    fn taken(&self, headers: &HeaderMap) -> Taken {
        App::taken(self, headers)
    }

    fn host_line(&self, level: Level, text: &str) -> Line {
        App::host_line(self, level, text)
    }

    fn answer(&self, request: Request<Vec<u8>>) -> Boxed<'_, Response> {
        Box::pin(App::answer(self, request))
    }

    fn reads_pieces(&self, head: &Parts) -> bool {
        App::reads_pieces(self, head)
    }

    fn answer_pieces<'a>(
        &'a self,
        request: Request<Box<dyn BodySource>>,
        timer: Box<dyn DynTimer + Send>,
        admits: Option<Admits<'a>>,
    ) -> Boxed<'a, Response> {
        Box::pin(App::answer_pieces(self, request, timer, admits))
    }

    fn answer_unread(&self, request: Request<()>, unread: Unread) -> Boxed<'_, Response> {
        Box::pin(App::answer_unread(self, request, unread))
    }

    fn answer_admitting<'a>(
        &'a self,
        request: Request<Vec<u8>>,
        admits: Admits<'a>,
    ) -> Boxed<'a, Response> {
        Box::pin(App::answer_admitting(self, request, admits))
    }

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

    fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(String, SystemTime)> {
        App::due(self, after, until)
            .into_iter()
            .map(|(name, at)| (name.to_owned(), at))
            .collect()
    }

    fn fire(&self, name: &str, due: SystemTime) -> Boxed<'static, Result<(), JobError>> {
        Box::pin(App::fire(self, name, due))
    }

    fn afterwards(&self, then: Then) -> Option<Boxed<'static, ()>> {
        App::afterwards(self, then)
    }
}

#[cfg(test)]
mod tests;
