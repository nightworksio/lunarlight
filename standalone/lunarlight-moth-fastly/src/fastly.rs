//! The request a Compute service received, answered and sent back. This
//! file compiles only for a Compute service, and is proved by the example
//! service, which tests/viceroy.mjs serves in Viceroy.

use lunarlight_moth::{App, note_panics};
use lunarlight_port::poll_once;
use lunarlight_rand::SystemRandom;

use crate::received::Received;
use crate::served::respond;

/// Answers the request this run of the service was started for with the
/// application `build` makes, and sends the answer to the client.
///
/// The host is told which version of its calls the program makes first,
/// as the `main` attribute of Fastly's library does, and only then is the
/// application built: a build opens its stores, and so calls the host.
/// The application is started next, each request's id is drawn from
/// [`SystemRandom`], and the request is read as far as the application
/// reads one. An application that could not be built, that did not start,
/// or that waited, and a request whose URL is no URI, are answered by the
/// host, each with a line on the standard error that says why, through a
/// redactor, as the crate's documentation lists. A request whose body broke
/// off is the application's to refuse, with such a line as well.
///
/// Once the answer is sent, the work the application does once it has
/// answered is done, through `lunarlight_moth::App::afterwards`, as all
/// that is held.
///
/// It is called once in a run, as Fastly's library hands a run's request
/// over once.
pub fn serve<C, E>(build: impl FnOnce() -> Result<App<C>, E>)
where
    C: Send + Sync + 'static,
{
    fastly::init();
    // The application's own redactor takes this over once it started.
    note_panics(|line| line.write_to(std::io::stderr()));
    let made = build();
    let mut request = fastly::Request::from_client();
    let body = request.take_body();
    let received = Received {
        method: request.get_method(),
        url: request.get_url_str(),
        version: request.get_version(),
        headers: request.get_headers(),
        client: request.get_client_ip_addr(),
        body: Box::new(body),
    };
    let (response, after, line) = match respond(made, SystemRandom, received) {
        Ok(answered) => (answered.response, answered.after, answered.line),
        Err(unanswered) => (unanswered.unserved.response(), None, Some(*unanswered.line)),
    };
    if let Some(line) = line {
        line.write_to(std::io::stderr());
    }
    fastly::Response::from(response.map(fastly::Body::from)).send_to_client();
    // The answer is sent, and the run ends once this returns, so the work
    // no request waits for is done now, polled once as the answer was.
    // Work that waits for what never comes is cut as it is dropped, and
    // what it was sending is counted by what sends it: a tracer counts the
    // spans of a send it cut as failed.
    if let Some(work) = after {
        let _ = poll_once(work);
    }
}
