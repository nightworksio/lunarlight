//! One request answered by an application that is built, started and run
//! for that request alone, as a Compute service is.

use std::fmt;

use http::{HeaderName, HeaderValue};
use lunarlight_clock::SystemClock;
use lunarlight_log::{Level, Line};
use lunarlight_moth::{
    App, Pieces, PolledTimer, Response, Runs, Then, Unread, Wake, host_line, run,
};
use lunarlight_moth_queue::{AppQueues as _, Consumers};
use lunarlight_queue::Queues;
use lunarlight_rand::Random;
use lunarlight_redact::Redactor;

use crate::body;
use crate::received::Received;
use crate::service::{Kept, Service, polled};
use crate::unserved::Unserved;

/// Why the host answered in the application's place, and the line it
/// writes of it on the standard error.
#[derive(Debug)]
pub(crate) struct Unanswered {
    /// Why, which says what it is answered with.
    pub(crate) unserved: Unserved,
    /// The line, through the application's redactor where it was built and
    /// started, and through one of every rule that ships where it was not:
    /// the line names no value of the request, and passes through one all
    /// the same, as the application's own lines do.
    pub(crate) line: Box<Line>,
}

impl Unanswered {
    /// `unserved`, its line through `app`'s redactor.
    fn of<C: Send + Sync + 'static>(app: &App<C>, unserved: Unserved) -> Self {
        let line = Box::new(app.host_line(Level::Error, &said(&unserved)));
        Self { unserved, line }
    }

    /// `unserved`, where there is no application whose redactor its line
    /// passes through: one of the rules that ship is built for it, as
    /// building one compiles its rules.
    fn shipped(unserved: Unserved) -> Self {
        let redactor = Redactor::builder().build().ok();
        let line = host_line(redactor.as_ref(), Level::Error, &said(&unserved));
        let line = Box::new(line);
        Self { unserved, line }
    }
}

/// What the application answered, and the application itself, whose work after
/// an answer the host does once it is sent.
pub(crate) struct Answered<C> {
    /// The answer.
    pub(crate) response: Response,
    /// The rest of the answer, where its handler writes it piece by piece.
    pub(crate) pieces: Option<Pieces>,
    /// The application, which is asked for its work once the answer is sent.
    app: App<C>,
    /// The queue the service keeps and its consumers, where it keeps one and
    /// the application consumes any.
    pub(crate) queue: Option<(Kept, Queues)>,
    /// The line the host writes on the standard error, where the request's
    /// body broke off and the answer is the application's refusal of it.
    pub(crate) line: Option<Line>,
}

impl<C: Send + Sync + 'static> Answered<C> {
    /// Does the work the application does once it has answered, all that is
    /// held: a run of a Compute service ends with its request, so nothing is
    /// kept for the next.
    ///
    /// Work that waits for what never comes is cut as it is dropped, and the
    /// line to write of it is answered. What it was sending is counted by what
    /// sends it: a tracer counts the spans of a send it cut as failed.
    pub(crate) fn worked(&self) -> Option<Line> {
        let stalled = run(self.app.afterwards(Then::Stops)?).err()?;
        let line = said(format_args!("the work after an answer was cut: {stalled}"));
        Some(self.app.host_line(Level::Error, &line))
    }

    /// Names each piece of work a handler left that the run's end leaves
    /// undone, as the work after its answer was cut where it waited, and
    /// tells each so, now, as the run ends with its request: the lines that
    /// say so, none where every piece was done.
    pub(crate) fn unfinished(&self) -> Vec<Line> {
        let unfinished = self.app.undone();
        let mut lines: Vec<Line> = unfinished
            .names()
            .iter()
            .map(|name| {
                let line = said(format_args!(
                    "the work `{name}` a handler left was not done"
                ));
                self.app.host_line(Level::Warning, &line)
            })
            .collect();
        if let Some(Err(stalled)) = unfinished.telling().map(run) {
            let line = said(format_args!(
                "telling the work handlers left that it was not done was cut: {stalled}"
            ));
            lines.push(self.app.host_line(Level::Error, &line));
        }
        lines
    }

    /// Hands over a batch of the queue the service keeps, once the answer is
    /// sent, and answers the line to write of it.
    pub(crate) fn polled(&self) -> Option<Line> {
        let (queue, queues) = self.queue.as_ref()?;
        polled(&self.app, queue, queues)
    }
}

/// The answer, whether more of it is written, whether there is a queue to poll,
/// and the host's line.
impl<C> fmt::Debug for Answered<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answered")
            .field("response", &self.response)
            .field("pieces", &self.pieces)
            .field("queue", &self.queue.is_some())
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}

/// The text of the host's line that says `why`, named as this host's.
fn said(why: impl fmt::Display) -> String {
    format!("lunarlight-moth-fastly: {why}")
}

/// What this host does beside answering: the work after an answer, streams,
/// and a queue's consumers where the service keeps a `queue`.
fn runs(queue: Option<&Kept>) -> Runs {
    let runs = Runs::nothing().afterwards().streams();
    if queue.is_some() {
        runs.feature::<Consumers>()
    } else {
        runs
    }
}

/// What the application `built` answers `received` with, drawing each
/// request's id from `random`, and the work it does once it has answered.
///
/// Its start is awaited before the request is read, so a request is never
/// read for an application that will not answer it; then the request is
/// read as far as the application reads one, or handed over unread where its
/// handler takes it piece by piece, and answered; one whose body broke off, or
/// did not arrive in the time Compute gives it, is the application's to
/// refuse, with a line of the host's beside the answer. A job the answer wakes
/// is not run, and the application logs so.
///
/// The start and the answer are each run as `lunarlight_moth::run` runs a
/// future: a Compute service has no executor, and whatever its host is asked
/// has answered by the time the call returns. So one that wakes itself goes
/// on, and one that waits unwoken waits for nothing that will come.
///
/// # Errors
///
/// Why it was not answered, with its line, as [`Unanswered`] says:
/// [`Unserved::Unbuilt`] where `built` is an error, which is not looked at:
/// its words may quote whatever a port connected to.
/// [`Unserved::Unstarted`] where a start step failed, or the application
/// keeps work of its own, as nothing here runs a job, nor a queue's consumer
/// where the service keeps no queue;
/// [`Unserved::StartWaiting`] where the start waits so;
/// [`Unserved::Target`] where the request could not be read; and
/// [`Unserved::AnswerWaiting`] where the answer does.
pub(crate) fn respond<'h, S, C, E, H>(
    built: Result<S, E>,
    random: impl Random + Send + 'static,
    received: Received<'h, H>,
) -> Result<Answered<C>, Unanswered>
where
    S: Into<Service<C>>,
    C: Send + Sync + 'static,
    H: IntoIterator<Item = (&'h HeaderName, &'h HeaderValue)>,
{
    let built = built.map_err(|_| Unanswered::shipped(Unserved::Unbuilt))?;
    let Service { app, queue } = built.into();
    let app = app.random(random).clock(SystemClock);
    let mut app = match run(app.start(runs(queue.as_ref()))) {
        Ok(Ok(app)) => app,
        Ok(Err(failed)) => return Err(Unanswered::shipped(Unserved::Unstarted(failed))),
        Err(_) => return Err(Unanswered::shipped(Unserved::StartWaiting)),
    };
    app.note_panics(|line| line.write_to(std::io::stderr()));
    let (head, body) = match received.request() {
        Ok(request) => request.into_parts(),
        Err(unserved) => return Err(Unanswered::of(&app, unserved)),
    };
    let body = body::Given(body);
    match run(app.answer_from(head, body, PolledTimer(SystemClock), None)) {
        Ok(handed) => {
            let line = handed.unread.map(|unread| {
                let why = match unread {
                    Unread::Late => "did not arrive in time",
                    _ => "broke off before it was read",
                };
                app.host_line(
                    Level::Error,
                    &said(format_args!("the request's body {why}")),
                )
            });
            let mut response = handed.response;
            if let Some(wake) = Wake::taken(&mut response) {
                app.unwoken(&wake);
            }
            let pieces = Pieces::held_by(&response);
            let queue = queue.zip(app.take_queues());
            Ok(Answered {
                response,
                pieces,
                app,
                queue,
                line,
            })
        }
        Err(_) => Err(Unanswered::of(&app, Unserved::AnswerWaiting)),
    }
}

#[cfg(test)]
mod tests;
