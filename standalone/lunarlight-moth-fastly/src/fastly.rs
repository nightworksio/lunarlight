//! The request a Compute service received, answered and sent back. This
//! file compiles only for a Compute service, and is proved by the example
//! service, which tests/viceroy.mjs serves in Viceroy.

use std::io::Write as _;

use lunarlight_moth::App;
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
/// or that waited, and a request that could not be read, are answered by
/// the host, each with a line on the standard error that says why, through
/// a redactor, as the crate's documentation lists.
///
/// It is called once in a run, as Fastly's library hands a run's request
/// over once.
pub fn serve<C, E>(build: impl FnOnce() -> Result<App<C>, E>)
where
    C: Send + Sync + 'static,
{
    fastly::init();
    let made = build();
    let mut request = fastly::Request::from_client();
    let body = request.take_body();
    let received = Received {
        method: request.get_method(),
        url: request.get_url_str(),
        version: request.get_version(),
        headers: request.get_headers(),
        body: Box::new(body),
    };
    let response = respond(made, SystemRandom, received).unwrap_or_else(|unanswered| {
        // Nothing is left to do where the line cannot be written.
        let _ = writeln!(std::io::stderr(), "{}", unanswered.line);
        unanswered.unserved.response()
    });
    fastly::Response::from(response.map(fastly::Body::from)).send_to_client();
}
