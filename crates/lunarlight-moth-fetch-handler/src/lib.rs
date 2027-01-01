//! What every host of Moth over Fetch does alike, whatever else its runtime
//! gives: a `Request` of Fetch read into the application, its answer written
//! back as a `Response`, and the application started once for an isolate or
//! a process.
//!
//! A host of Moth over Fetch is this and what its runtime gives beside it.
//! `lunarlight-moth-fetch` gives every port from JavaScript, and serves one
//! module on Workers, Deno, Node and Bun; `lunarlight-moth-workers` gives a
//! Worker's bindings, its cron trigger, its queues, its workflows and its
//! Durable Objects. Both stand on this crate, and neither names the other.
//!
//! It reaches no runtime. What it reads of the application and of a request's
//! head is written on every target; what reaches the runtime's `Request`,
//! `Response`, streams and console is built for `wasm32-unknown-unknown`
//! alone, through `web-sys`. Its row in the architecture table lists the
//! crates it reaches the runtime with.
//!
//! # A host of one's own
//!
//! An application served on a runtime of Fetch with no host crate for it
//! is served with this crate, as each host here is:
//!
//! - its context's type is forgotten as an [`Answering`], which the code
//!   that takes an event asks, as the runtime calls that code by a name of
//!   its own;
//! - a [`Build`] is the function it is built with, one that answers at once
//!   or one whose answer waits, which a host's `serve!` takes alike;
//! - a [`Told`] is why a build failed in words of the application's source,
//!   which a host writes on its console where it writes no other error of a
//!   build;
//! - a [`Gate`] starts it once for the isolate or the process, the events
//!   that come while it starts waiting for that start;
//! - `head_of` reads a request's head, with the client the runtime names or
//!   the one a header the host trusts names, and `answered` reads its body
//!   as far as the application reads one and writes its answer whole, as a
//!   stream of events or piece by piece, through the pipe the host's `Over`
//!   makes;
//! - `respond` writes the host's own answer of an [`Unserved`], and `Voice`
//!   says why on the console, through the application's redactor;
//! - `woke` runs a job an answer woke, a `lunarlight_moth::Wake`, at its
//!   instant, where the host has nothing to leave it to.
//!
//! # Requests
//!
//! A request is read into an `http` crate request, its body as far as the
//! application reads one, as `App::taken` reads it: none where its
//! `Content-Length` announces more than the application's body limit, and
//! otherwise one byte past it at most. So the application refuses it `413`
//! as it refuses every body too long. A body still coming once the time of
//! `Limits::reading` is over is refused `408`, and its reader cancelled.
//!
//! A body its handler takes as a `BodyStream` is asked of the runtime as the
//! handler asks, and an answer of an `AnswerStream` is written into a stream
//! the runtime sends, which ends in an error where the answer broke off. A
//! stream of events is written into one as it is published.
//!
//! A header's value is read a byte for each of its characters, as Fetch
//! holds one, and written back so. A status Fetch sends no response with,
//! outside 200 to 599, is answered `500`. A body the application packed is
//! marked so, which a Worker's runtime reads as told it is packed, and packs
//! no more.
//!
//! A runtime that packs what it sends by the client's `Accept-Encoding` says
//! so by the port `packs`, and the application packs nothing, as `runs`
//! says. One that sends a stream of no length of its own in chunks hands in
//! `pipe(length)`, a pipe that sends the length an answer announces, which
//! `Ports` makes the pipe of such an answer with.
//!
//! A WebSocket the application accepts comes back as `Carried::Socket`, for
//! a host that can hold one to upgrade to; one that cannot answers it
//! [`Unserved::Unheld`].
//!
//! # The ports
//!
//! `Ports` is an object of ports the JavaScript hands in, each found by a
//! member of it, and nothing by a name of the runtime's own:
//!
//! - **Egress**: `fetch`, which `Ports::http` makes a client of
//!   `lunarlight-egress-fetch` of, and `connect`, a socket opener of the
//!   shape `cloudflare:sockets`' `connect` has, which `Ports::sockets` makes
//!   one of `lunarlight-egress-workers` of. Each is held to an egress policy.
//!   `Ports::http_named` and `Ports::sockets_named` take one handed in under
//!   another name, for an application that has two of a kind.
//! - **Configuration**: `vars`, read by `Ports::var`, and `secret(name)`, by
//!   `Ports::secret`, which waits where it answers a promise, kept where it
//!   cannot be printed.
//! - **Stores**: `sql(kind)` and `kv(kind)`, the binding of the kind, which
//!   the application makes the adapter of that kind of.
//! - **The rest**: `ai` and `streams`, and any other member by
//!   `Ports::port`.
//!
//! With the `problem` feature, which is off by default, a port that was not
//! handed in, a client that was not made of one and a `Told` explain themselves
//! as a `lunarlight_problem::Problem`.
//!
//! `Given` is what is handed in with each event: `waitUntil(promise)`,
//! which the work after an answer goes to, `wake(job, at)`, which a job an
//! answer woke goes to, and `client`, who sent the request. `Given::lasting`
//! is what a request is handed over with, so that work that goes on without
//! its client is waited for from before it begins.
//!
//! # One request among others
//!
//! An isolate of Workers takes many requests at once, and one may wait for
//! another: for the start of the application, for a turn at a lock or a gate
//! the whole application shares, for a token another is asking for. The runtime
//! cancels one that has nothing of its own under way, lets none use what
//! belongs to another, and never drops what a request it cut still held.
//!
//! `apart`, which is `lunarlight-apart`'s, runs a future of an event so that none
//! of that is felt: in the turn of its own request, with a beat of its own, and
//! dropped by another's beat where its request is gone. The hosts over this crate
//! run everything through it, and a Durable Object's calls through
//! `apart_in_object`. A Worker that serves no application of Moth takes that crate
//! alone.
//!
//! It needs a compatibility date of 2024-10-14 or later. A text, a token, a key
//! or a row one request fetched may be kept for the others; a body, a socket, a
//! stream or a response may not, as the runtime holds each to its request.
//!
//! # Its lines
//!
//! `Console` writes the application's lines to the runtime's console, each
//! an object, with its level, its message, its trace and its fields. A
//! host's own lines are a `Voice`'s, each begun with the host's crate's
//! name, and pass through the application's redactor, or through one of the
//! rules that ship where there is no application.
//!
//! A request's body and a response's are the application's, and may hold a
//! credential, so nothing here prints one.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod answering;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod asked;
mod build;
mod gate;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod given;
mod incoming;
mod outgoing;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod ports;
#[cfg(feature = "problem")]
mod problem;
mod time;
mod told;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod unbound;
mod unserved;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod voice;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod written;

pub use crate::answering::{Admits, Answering, DynHostBody, Job, runs};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::asked::Asked;
pub use crate::build::{Build, Building, Erased, Now, Waits};
pub use crate::gate::Gate;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::given::Given;
pub use crate::incoming::{address, head};
pub use crate::outgoing::{fetched, is_packed};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::ports::Ports;
pub use crate::time::{instant, millis, span_millis};
pub use crate::told::{Told, told};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::unbound::{Unbound, Unported};
pub use crate::unserved::Unserved;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::voice::{Console, Voice};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::written::{
    Answered, Carried, Over, Pipe, Piping, answered, head_of, init, respond, transform, woke,
};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use lunarlight_apart::{apart, apart_in_object};
