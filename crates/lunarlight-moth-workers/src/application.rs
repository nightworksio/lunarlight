//! An application with its context's type forgotten, as an isolate keeps
//! the one it serves.

use std::time::SystemTime;

use http::Request;
use lunarlight_moth::{App, JobError, Response};
use lunarlight_moth_queue::{AppQueues, Queues};
use lunarlight_port::Boxed;

/// What a Worker asks of its application: a request answered, the
/// consumers of its queues, and its jobs due and fired.
///
/// An isolate keeps one application for all its events, and the code that
/// takes an event is no generic of the application's context, as the
/// runtime calls it by a name of its own.
pub(crate) trait Application {
    /// The most of a body the application reads, where it names a limit.
    fn most_body(&self) -> Option<usize>;

    /// The application's answer to `request`.
    fn answer(&self, request: Request<Vec<u8>>) -> Boxed<'_, Response>;

    /// The consumers of its queues, where it consumes any.
    fn queues(&self) -> Option<&Queues>;

    /// Each job due after `after` and no later than `until`, by its name,
    /// with the instant it is due at, in the order they are due.
    fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(String, SystemTime)>;

    /// The run of the job `name` for the instant `due`.
    fn fire(&self, name: &str, due: SystemTime) -> Boxed<'static, Result<(), JobError>>;
}

impl<C: Send + Sync + 'static> Application for App<C> {
    fn most_body(&self) -> Option<usize> {
        App::most_body(self)
    }

    fn answer(&self, request: Request<Vec<u8>>) -> Boxed<'_, Response> {
        Box::pin(App::answer(self, request))
    }

    fn queues(&self) -> Option<&Queues> {
        AppQueues::queues(self)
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
}

#[cfg(test)]
mod tests;
