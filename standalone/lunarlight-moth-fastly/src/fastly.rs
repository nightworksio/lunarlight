//! The request a Compute service received, answered and sent back. This
//! file compiles only for a Compute service, and is proved by the example
//! service, which tests/viceroy.mjs serves in Viceroy.

use fastly::http::FramingHeadersMode;
use http::header::CONTENT_LENGTH;
use lunarlight_moth::note_panics;
use lunarlight_port::poll_once;
use lunarlight_rand::SystemRandom;

use crate::body::wrote;
use crate::received::Received;
use crate::served::respond;
use crate::service::Service;

/// Answers the request this run of the service was started for with the
/// application `build` makes, and sends the answer to the client.
///
/// The host is told which version of its calls the program makes first,
/// as the `main` attribute of Fastly's library does, and only then is the
/// application built: a build opens its stores, and so calls the host.
/// The application is started next, each request's id is drawn from
/// [`SystemRandom`], and the request is read as far as the application
/// reads one, or as its handler asks where it takes a body piece by piece. An
/// answer written so is streamed, and abandoned where it broke off. An
/// application that could not be built, that did not start,
/// or that waited, and a request whose URL is no URI, are answered by the
/// host, each with a line on the standard error that says why, through a
/// redactor, as the crate's documentation lists. A request whose body broke
/// off is the application's to refuse, with such a line as well.
///
/// Once the answer is sent, the work the application does once it has
/// answered is done, through `lunarlight_moth::App::afterwards`, as all
/// that is held, and then a batch of the queue the service keeps itself is
/// handed to its consumers, where `build` made a [`Service`] that has one.
///
/// It is called once in a run, as Fastly's library hands a run's request
/// over once.
pub fn serve<S, C, E>(build: impl FnOnce() -> Result<S, E>)
where
    S: Into<Service<C>>,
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
    let mut answered = match respond(made, SystemRandom, received) {
        Ok(answered) => answered,
        Err(unanswered) => {
            unanswered.line.write_to(std::io::stderr());
            let response = unanswered.unserved.response();
            fastly::Response::from(response.map(fastly::Body::from)).send_to_client();
            return;
        }
    };
    if let Some(line) = &answered.line {
        line.write_to(std::io::stderr());
    }
    let response = std::mem::take(&mut answered.response);
    let mut response = fastly::Response::from(response.map(fastly::Body::from));
    if let Some(pieces) = answered.pieces.take() {
        if response.contains_header(CONTENT_LENGTH) {
            // Fastly drops the length of an answer it streams, and sends it in
            // chunks, unless it is told to keep what the headers say.
            response.set_framing_headers_mode(FramingHeadersMode::ManuallyFromHeaders);
        }
        let mut client = response.stream_to_client();
        if wrote(pieces, &mut client) {
            // Nothing is left to do for a client that went at the very end.
            client.finish().ok();
        }
        // Let go of unfinished, the answer is one that broke off.
    } else {
        response.send_to_client();
    }
    // The answer is sent, and the run ends once this returns, so the work
    // no request waits for is done now, polled once as the answer was.
    // Work that waits for what never comes is cut as it is dropped, and
    // what it was sending is counted by what sends it: a tracer counts the
    // spans of a send it cut as failed.
    if let Some(work) = answered.after() {
        let _ = poll_once(work);
    }
    if let Some(line) = answered.polled() {
        line.write_to(std::io::stderr());
    }
}
