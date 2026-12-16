//! The application every host is held to by the shared suite of
//! `vectors/moth/hosts/`.
//!
//! An application that runs on every host is a thing tested, not hoped
//! for: each host serves this one application, in the test's process
//! through [`TestHost`](crate::TestHost), natively, in `workerd`, in Spin,
//! in Viceroy and in Lambda's runtime interface emulator, and the suite asks
//! each the same requests and holds each to the same answers. The
//! application is written once, here, so that no host serves a copy of its
//! own that drifts from the others'.
//!
//! What it answers:
//!
//! - `GET /hello`, `hello`; a `HEAD` of it answered by its `GET`, and
//!   any other method `405`.
//! - `GET /items/{id}`, the `id` the path names.
//! - `POST /echo`, the body it was sent, of at most [`MOST_BODY`] bytes.
//! - `GET /peer`, `known` where its host put the client beside the
//!   request, and `unknown` where it did not.
//! - `GET /limited`, `counted`, to [`BURST`] requests of one client a
//!   minute, and `429` past them: the limit holds the client by the
//!   [`Peer`] its host names, and holds no other route.
//!
//! Its guards: it listens at port 80 on this machine alone, so a request
//! whose `Host` is `localhost` is let in and one that names another host is
//! `misdirected`; and its CORS lets in a page of every origin, which may
//! send a `PUT` and the header `x-note` besides what every page may, and
//! read the answer's `x-request-id`.

use std::time::Duration;

use http::request::Parts;
use http::{HeaderName, Method};
use lunarlight_clock::Clock;
use lunarlight_http::Listening;
use lunarlight_store::{Kv, Limit, Limiter, Rate};

use crate::{App, Body, Cors, Fails, Limits, Path, Peer, RateLimits, RouteError};

/// The most bytes of a body it reads.
pub const MOST_BODY: usize = 16;

/// How many requests to `GET /limited` one client may send a minute.
pub const BURST: u32 = 2;

/// The port it listens at, which a `Host` with no port names.
const PORT: u16 = 80;

/// The application, its rate limit kept through `limiter`.
///
/// A host whose store must be laid out before it is used adds that as a
/// start step of the application this answers.
///
/// # Errors
///
/// [`RouteError`] where a route cannot be added, which none of its routes
/// is.
pub fn application<K, C>(limiter: Limiter<K, C>) -> Result<App<()>, RouteError>
where
    K: Kv + Send + 'static,
    C: Clock + Send + 'static,
{
    let per_client = Limit::new(
        "per-client",
        Rate::every(Duration::from_secs(60)).burst(BURST),
    );
    let limits = RateLimits::new(limiter).limit(per_client, Fails::Closed, limited);
    let cors = Cors::any()
        .methods([Method::PUT])
        .headers([HeaderName::from_static("x-note")])
        .exposed([HeaderName::from_static("x-request-id")]);
    App::new(())
        .listening(Listening::here(PORT))
        .cors(cors)
        .rate_limits(limits)
        .limits(Limits::new().body(MOST_BODY))
        .get("/hello", hello)?
        .get("/items/{id}", item)?
        .post("/echo", echo)?
        .get("/peer", peer)?
        .get("/limited", counted)
}

/// The subject `GET /limited` is held to, the client's, and none of any
/// other route.
fn limited(request: &Parts) -> Option<String> {
    if request.uri.path() == "/limited" {
        Peer::subject_of(request)
    } else {
        None
    }
}

async fn hello() -> &'static str {
    "hello"
}

async fn item(path: Path) -> String {
    path.get("id").unwrap_or_default().to_owned()
}

async fn echo(Body(body): Body) -> Vec<u8> {
    body
}

async fn peer(peer: Option<Peer>) -> &'static str {
    if peer.is_some() { "known" } else { "unknown" }
}

async fn counted() -> &'static str {
    "counted"
}

#[cfg(test)]
mod tests;
