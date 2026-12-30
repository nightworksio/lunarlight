//! An application with its context's type forgotten, as a host over Fetch
//! keeps the one it serves.

use std::time::{Duration, SystemTime};

use http::request::Parts;
use http::{HeaderMap, Request};
use lunarlight_clock::DynTimer;
use lunarlight_moth::{
    App, BodySource, Hold, JobError, Level, Line, Refusal, Response, Runs, StreamBounds, Taken,
    Then, Unread,
};
use lunarlight_port::Boxed;
use lunarlight_schedule::When;

/// What a host over Fetch runs of an application beside its requests: its
/// scheduled jobs, by a call of the host's, and the work it does once it has
/// answered, through the `waitUntil` it is handed. It reads a body and sends
/// an answer as the application asks for the one and writes the other.
///
/// Where the runtime `packs` what it sends by the client's `Accept-Encoding`,
/// the application packs nothing: such a runtime rewrites that header before
/// the application reads it, so what the application read is no client's
/// word. Elsewhere the application packs its own, and a runtime that would
/// pack it again is told it did.
pub fn runs(packs: bool) -> Runs {
    let runs = Runs::nothing().jobs().afterwards().streams();
    if packs { runs.packs() } else { runs }
}

/// What lets a request open a connection the host holds, once the
/// application's admissions put who sent it beside it.
pub type Admits<'a> = &'a (dyn Fn(&Parts) -> Result<(), Refusal> + Sync);

/// A job of the application, as a host that keeps its own timer reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// Its name, which the host fires it by.
    pub name: String,
    /// How long there is between two of its instants, where it fires every
    /// so many minutes: what a host runs it by with `setInterval`. A job of
    /// a cron expression has none, as its instants are a zone's wall
    /// clock's, and is run at each instant [`Answering::next_due`] names.
    pub every: Option<Duration>,
}

/// What a host over Fetch asks of its application: a request's body read
/// and the request answered, its jobs listed, due and fired, the work it
/// does once it has answered, and a line of the host's own through its
/// redactor.
///
/// A host keeps one application for all its events, and the code that takes
/// an event is no generic of the application's context, as the runtime calls
/// it by a name of its own. A host built over this one, as a Worker's is,
/// asks this of its own application beside what it asks of its own.
pub trait Answering {
    /// The body of a request with `headers`, read as far as the
    /// application reads one.
    fn taken(&self, headers: &HeaderMap) -> Taken;

    /// The most bytes of a body it reads, where its body limit is on.
    fn most_body(&self) -> Option<usize>;

    /// What a body is held to as it is read, the time it may take among it:
    /// a client that sends its body slower is answered `408`, as on every
    /// other host, and holds no request open for as long as it likes.
    fn most_read(&self) -> StreamBounds;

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

    /// Its jobs, in the order they were added.
    fn jobs(&self) -> Vec<Job>;

    /// Each job due after `after` and no later than `until`, by its name,
    /// with the instant it is due at, in the order they are due.
    fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(String, SystemTime)>;

    /// The job due first after `after`, and its instant.
    fn next_due(&self, after: SystemTime) -> Option<(String, SystemTime)>;

    /// The run of the job `name` for the instant `due`.
    fn fire(&self, name: &str, due: SystemTime) -> Boxed<'static, Result<(), JobError>>;

    /// The work it does once it has answered, `then` saying whether the
    /// host goes on once it is done.
    fn afterwards(&self, then: Then) -> Option<Boxed<'static, ()>>;
}

impl<C: Send + Sync + 'static, K: Hold> Answering for App<C, K> {
    fn taken(&self, headers: &HeaderMap) -> Taken {
        App::taken(self, headers)
    }

    fn most_body(&self) -> Option<usize> {
        App::most_body(self)
    }

    fn most_read(&self) -> StreamBounds {
        App::most_read(self)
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

    fn jobs(&self) -> Vec<Job> {
        App::jobs(self)
            .map(|(name, when)| Job {
                name: name.to_owned(),
                every: period(when),
            })
            .collect()
    }

    fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(String, SystemTime)> {
        App::due(self, after, until)
            .into_iter()
            .map(|(name, at)| (name.to_owned(), at))
            .collect()
    }

    fn next_due(&self, after: SystemTime) -> Option<(String, SystemTime)> {
        App::next_due(self, after).map(|(name, at)| (name.to_owned(), at))
    }

    fn fire(&self, name: &str, due: SystemTime) -> Boxed<'static, Result<(), JobError>> {
        Box::pin(App::fire(self, name, due))
    }

    fn afterwards(&self, then: Then) -> Option<Boxed<'static, ()>> {
        App::afterwards(self, then)
    }
}

/// How long there is between two instants of `when`, where it fires every
/// so many minutes.
fn period(when: &When) -> Option<Duration> {
    match when {
        When::Every(interval) => Some(Duration::from_secs(
            u64::from(interval.in_minutes()).saturating_mul(60),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
