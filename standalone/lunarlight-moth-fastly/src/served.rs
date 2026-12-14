//! One request answered by an application that is built, started and run
//! for that request alone, as a Compute service is.

use std::io::Read;
use std::task::Poll;

use http::{HeaderName, HeaderValue};
use lunarlight_moth::{App, Level, Line, Response, host_line};
use lunarlight_port::poll_once;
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
    pub(crate) line: Line,
}

impl Unanswered {
    /// `unserved`, its line through `app`'s redactor.
    fn of<C: Send + Sync + 'static>(app: &App<C>, unserved: Unserved) -> Self {
        let line = app.host_line(Level::Error, &said(&unserved));
        Self { unserved, line }
    }

    /// `unserved`, where there is no application whose redactor its line
    /// passes through: one of the rules that ship is built for it, as
    /// building one compiles its rules.
    fn shipped(unserved: Unserved) -> Self {
        let redactor = Redactor::builder().build().ok();
        let line = host_line(redactor.as_ref(), Level::Error, &said(&unserved));
        Self { unserved, line }
    }
}

/// The text of the host's line of `unserved`, named as this host's.
fn said(unserved: &Unserved) -> String {
    format!("lunarlight-moth-fastly: {unserved}")
}

/// What the application `built` answers `received` with, drawing each
/// request's id from `random`.
///
/// Its start is awaited before the request is read, so a request is never
/// read for an application that will not answer it; then the request is
/// read as far as the application reads one, and answered. The start and
/// the answer are each polled once: a Compute service has no executor, and
/// whatever its host is asked has answered by the time the call returns,
/// so what is not done then waits for nothing that will come.
///
/// # Errors
///
/// Why it was not answered, with its line, as [`Unanswered`] says:
/// [`Unserved::Unbuilt`] where `built` is an error, which is not looked at:
/// its words may quote whatever a port connected to.
/// [`Unserved::Unstarted`] where a start step failed and
/// [`Unserved::StartWaiting`] where the start was not done when polled;
/// [`Unserved::Target`] and [`Unserved::Body`] where the request could not
/// be read; and [`Unserved::AnswerWaiting`] where the answer was not done
/// when polled.
pub(crate) fn respond<'h, C, E, H, R>(
    built: Result<App<C>, E>,
    random: impl Random + Send + 'static,
    received: Received<'h, H, R>,
) -> Result<Response, Unanswered>
where
    C: Send + Sync + 'static,
    H: IntoIterator<Item = (&'h HeaderName, &'h HeaderValue)>,
    R: Read,
{
    let app = built
        .map_err(|_| Unanswered::shipped(Unserved::Unbuilt))?
        .random(random);
    let app = match poll_once(app.start()) {
        Poll::Ready(Ok(app)) => app,
        Poll::Ready(Err(failed)) => return Err(Unanswered::shipped(Unserved::Unstarted(failed))),
        Poll::Pending => return Err(Unanswered::shipped(Unserved::StartWaiting)),
    };
    let request = match received.request(app.most_body()) {
        Ok(request) => request,
        Err(unserved) => return Err(Unanswered::of(&app, unserved)),
    };
    let answering = poll_once(app.answer(request));
    match answering {
        Poll::Ready(response) => Ok(response),
        Poll::Pending => Err(Unanswered::of(&app, Unserved::AnswerWaiting)),
    }
}

#[cfg(test)]
mod tests;
