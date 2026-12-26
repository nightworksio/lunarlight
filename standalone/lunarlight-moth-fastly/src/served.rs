//! One request answered by an application that is built, started and run
//! for that request alone, as a Compute service is.

use std::fmt;
use std::task::Poll;

use http::{HeaderName, HeaderValue, Request};
use lunarlight_clock::SystemClock;
use lunarlight_moth::{App, Level, Line, Response, Runs, Then, host_line};
use lunarlight_port::{Boxed, poll_once};
use lunarlight_rand::Random;
use lunarlight_redact::Redactor;

use crate::received::Received;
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

/// What the application answered, and the work it does once it has
/// answered, which the host does after the answer is sent.
pub(crate) struct Answered {
    /// The answer.
    pub(crate) response: Response,
    /// The work, as all that is held: a run of a Compute service ends with
    /// its request, so nothing is kept for the next.
    pub(crate) after: Option<Boxed<'static, ()>>,
    /// The line the host writes on the standard error, where the request's
    /// body broke off and the answer is the application's refusal of it.
    pub(crate) line: Option<Line>,
}

/// The answer, whether there is work after it, which is a future, and the
/// host's line.
impl fmt::Debug for Answered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answered")
            .field("response", &self.response)
            .field("after", &self.after.is_some())
            .field("line", &self.line)
            .finish()
    }
}

/// The text of the host's line that says `why`, named as this host's.
fn said(why: impl fmt::Display) -> String {
    format!("lunarlight-moth-fastly: {why}")
}

/// What the application `built` answers `received` with, drawing each
/// request's id from `random`, and the work it does once it has answered.
///
/// Its start is awaited before the request is read, so a request is never
/// read for an application that will not answer it; then the request is
/// read as far as the application reads one, and answered; one whose body
/// broke off is the application's to refuse, with a line of the host's
/// beside the answer. The start and the answer are each polled once: a
/// Compute service has no executor, and whatever its host is asked has
/// answered by the time the call returns, so what is not done then waits
/// for nothing that will come.
///
/// # Errors
///
/// Why it was not answered, with its line, as [`Unanswered`] says:
/// [`Unserved::Unbuilt`] where `built` is an error, which is not looked at:
/// its words may quote whatever a port connected to.
/// [`Unserved::Unstarted`] where a start step failed, or the application
/// keeps work of its own, as nothing here runs a job or a queue's consumer;
/// [`Unserved::StartWaiting`] where the start was not done when polled;
/// [`Unserved::Target`] where the request could not be read; and
/// [`Unserved::AnswerWaiting`] where the answer was not done when polled.
pub(crate) fn respond<'h, C, E, H>(
    built: Result<App<C>, E>,
    random: impl Random + Send + 'static,
    received: Received<'h, H>,
) -> Result<Answered, Unanswered>
where
    C: Send + Sync + 'static,
    H: IntoIterator<Item = (&'h HeaderName, &'h HeaderValue)>,
{
    let app = built
        .map_err(|_| Unanswered::shipped(Unserved::Unbuilt))?
        .random(random)
        .clock(SystemClock);
    let app = match poll_once(app.start(Runs::nothing().afterwards())) {
        Poll::Ready(Ok(app)) => app,
        Poll::Ready(Err(failed)) => return Err(Unanswered::shipped(Unserved::Unstarted(failed))),
        Poll::Pending => return Err(Unanswered::shipped(Unserved::StartWaiting)),
    };
    app.note_panics(|line| line.write_to(std::io::stderr()));
    let (head, body) = match received.request(app.most_body()) {
        Ok(request) => request.into_parts(),
        Err(unserved) => return Err(Unanswered::of(&app, unserved)),
    };
    let line = body.is_err().then(|| {
        let line = said("the request's body broke off before it was read");
        app.host_line(Level::Error, &line)
    });
    let answering = match body {
        Ok(body) => poll_once(app.answer(Request::from_parts(head, body))),
        Err(unread) => poll_once(app.answer_unread(Request::from_parts(head, ()), unread)),
    };
    match answering {
        Poll::Ready(response) => Ok(Answered {
            response,
            after: app.afterwards(Then::Stops),
            line,
        }),
        Poll::Pending => Err(Unanswered::of(&app, Unserved::AnswerWaiting)),
    }
}

#[cfg(test)]
mod tests;
