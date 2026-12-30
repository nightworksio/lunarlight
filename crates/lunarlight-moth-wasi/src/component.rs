//! The component's one entry, a request of `wasi:http`'s incoming handler,
//! answered by the application. This file compiles only for a component.

use std::fmt::Display;

use lunarlight_moth::App;
use lunarlight_moth::handover::TrustedHeaders;
use lunarlight_moth_wasi_http::{
    Exchange, answer, noting_panics, panicked, readied, started, write,
};
use wasip2::exports::http::incoming_handler::{IncomingRequest, ResponseOutparam};

use crate::host::Host;
use crate::runs::runs;

/// Answers `request`, which the host's incoming handler hands over, with
/// what the application `build` makes answers, and then does the work it
/// does once it has answered, before the handler returns.
///
/// A component that cannot answer is answered as `Unserved` says, and
/// writes why to its standard error: `503` where its application could not
/// be built or did not start, `400` where the request is no HTTP request,
/// and `500` where its start or its answer waited.
///
/// No header's word on the client is taken, as `wasi:http` says none beside
/// the request: the application sees no `Peer`.
pub fn serve<C, E>(
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    request: &IncomingRequest,
    out: ResponseOutparam,
) where
    C: Send + Sync + 'static,
    E: Display,
{
    // The application's own redactor takes this over once it started.
    noting_panics();
    let mut notes = Vec::new();
    let host = Host::new();
    let built = build(&host).map(readied);
    let exchange = match started(built, runs(), &mut notes, panicked) {
        Ok(app) => answer(app, request, &TrustedHeaders::none(), &mut notes),
        Err(unserved) => Exchange::unserved(unserved),
    };
    write(std::io::stderr(), &notes);
    exchange.send(out);
}
