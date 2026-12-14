//! One request answered by an application that is built, started and run
//! for that request alone, as a Compute service is.

use std::io::Read;
use std::task::Poll;

use http::{HeaderName, HeaderValue};
use lunarlight_moth::{App, Response};
use lunarlight_port::poll_once;
use lunarlight_rand::Random;

use crate::received::Received;
use crate::unserved::Unserved;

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
) -> Result<Response, Unserved>
where
    C: Send + Sync + 'static,
    H: IntoIterator<Item = (&'h HeaderName, &'h HeaderValue)>,
    R: Read,
{
    let app = built.map_err(|_| Unserved::Unbuilt)?.random(random);
    let app = match poll_once(app.start()) {
        Poll::Ready(Ok(app)) => app,
        Poll::Ready(Err(failed)) => return Err(Unserved::Unstarted(failed)),
        Poll::Pending => return Err(Unserved::StartWaiting),
    };
    let request = received.request(app.most_body())?;
    match poll_once(app.answer(request)) {
        Poll::Ready(response) => Ok(response),
        Poll::Pending => Err(Unserved::AnswerWaiting),
    }
}

#[cfg(test)]
mod tests;
