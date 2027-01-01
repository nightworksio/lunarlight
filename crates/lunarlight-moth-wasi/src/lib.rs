//! Moth on any host of `wasi:http` components: an application answers the
//! requests of the incoming handler, through what the `wasi:http` proxy
//! world gives and nothing of a platform's own, as `wasmtime serve` runs
//! one.
//!
//! A host crate turns its own request into an `http` crate `Request`, and a
//! `Response` back into its own, and gives the application what its host
//! has. This one is built for `wasm32-wasip2`, over `wasi:http` through
//! `wasip2`. Its row in the architecture table lists `http` and `wasip2`.
//!
//! # A component
//!
//! A component is a function that builds the application over its `Host`,
//! and `export!` of it, which exports the incoming handler:
//!
//! ```ignore
//! use lunarlight_moth::{App, RouteError};
//! use lunarlight_moth_wasi::Host;
//!
//! fn app(host: &Host) -> Result<App<()>, RouteError> {
//!     App::new(()).log(host.log()).get("/hello", || async { "hello" })
//! }
//!
//! lunarlight_moth_wasi::export!(app);
//! ```
//!
//! It is served so, its environment handed over by `-S cli` and `--env`:
//!
//! ```text
//! wasmtime serve -S cli --env NOTES_BUCKET=notes app.wasm
//! ```
//!
//! # What it imports
//!
//! The incoming handler it exports, the outgoing handler where the
//! application sends a request, `wasi:cli`'s environment, and what the
//! standard library takes beside them: the clocks, randomness, the standard
//! streams and `wasi:filesystem`'s preopened directories.
//!
//! Nothing of a platform's own is imported: no database, no key-value store,
//! no cron trigger. So an application with a scheduled job, a queue's
//! consumer or a workflow does not start, as no entry of the component runs
//! one, and the request is answered `503`.
//!
//! A configuration and the files it names are read where the host preopened
//! them, through the standard library: `wasmtime serve --dir` hands one over.
//!
//! # One instance, one request
//!
//! A host of `wasi:http` makes a new instance of a component for each
//! request, so the function runs, and the application starts, each time: a
//! start step is cheap once it has run.
//!
//! The host draws request ids from the machine's randomness.
//!
//! A component whose application could not be built or started answers
//! `503`, as `lunarlight_moth::Unserved` says, and writes why to its
//! standard error, which the host keeps in its log; each line passes through
//! the application's redactor first, or one of the rules that ship where
//! there is no application. Its lines are JSON lines, an object each.
//!
//! # A request and its answer
//!
//! A request with no `Host` gains one of the authority it was sent to. No
//! header's word on its client is taken, as `wasi:http` names none beside
//! the request, so the application sees no `Peer`: a rate limit by the
//! client holds nobody, and an `Idempotency-Key` kept by the client is
//! refused.
//!
//! A request's body is read as `lunarlight_moth::App::taken` reads one:
//! no further than one byte past the application's body limit, and not at
//! all where its `Content-Length` announces more, so that the application
//! refuses it `413` without the host holding it whole. One that cannot be
//! read is answered `400`.
//!
//! One that has not arrived in the time of `Limits::reading`, five minutes
//! unless you say, is refused as late, whether its client sends nothing more
//! or a byte at a time.
//!
//! A body its handler takes as a `BodyStream` is asked of the host a piece
//! at a time, and an answer of an `AnswerStream` is written to it so. Each
//! call waits in the host, and no longer than the time of `Limits::reading`
//! or of `Limits::writing` leaves it. An answer held whole is given up on by
//! the second as well, so a client that reads nothing holds no instance.
//!
//! # After the answer
//!
//! The answer is sent and its body finished first. Then, before the handler
//! returns, the component does the work the application does once it has
//! answered, through `lunarlight_moth::App::afterwards`, as all that is
//! held: the instance ends with the handler, so nothing is kept for the
//! next. Work that waits for what never comes is cut, and a line says so.
//!
//! A job an answer wakes, a `lunarlight_moth::Wake`, is not run: the component
//! waits for no instant past its answer, and no entry of it runs a job. The
//! application logs a warning that names the job.
//!
//! A panic traps, as WebAssembly unwinds nothing: the instance ends, the
//! application answers nothing, and the host answers the request `500` with
//! a body of its own. What the panic said is a line on the standard error
//! first, through the application's redactor, unless it is
//! `App::keeping_panic_hook`.
//!
//! As an instance ends with its request, it holds no connection, so the
//! function `export!` is handed answers an `App<C>`, and an application with
//! a route of `App::events` or `App::socket` fails to build as a component.
//!
//! # What the host hands the application
//!
//! `Host`, which exists only on `wasm32-wasip2`, hands over:
//!
//! - `environment`, the component's environment as secrets, and `var`, one
//!   variable of it;
//! - `egress`, outbound HTTP through `lunarlight-egress-wasi`, which sends
//!   through `wasi:http`'s outgoing handler on any host of components;
//! - `files`, the kit's files port in a bucket of S3's or of a service
//!   that speaks its API, through `lunarlight-files-s3` over a client of
//!   `egress`;
//! - `clock`, `random` and `log`.
//!
//! # A host of one's own over `wasi:http`
//!
//! What this host does with a request is `lunarlight-moth-wasi-http`'s,
//! which every host of Moth over `wasi:http` stands on. A host whose
//! platform gives more beside it, as Spin does, answers its requests
//! through that crate, and gives the rest itself, as `lunarlight-moth-spin`
//! does.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

// What the host runs of an application, which compiles for a component
// and for its tests, which run it off it.
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod runs;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod host;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use component::serve;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use host::Host;

/// What [`export!`] names, which is no part of the crate's API.
#[cfg(all(target_os = "wasi", target_env = "p2"))]
#[doc(hidden)]
pub mod __private {
    pub use wasip2;
}

/// Exports a component of `wasi:http` whose application `build` makes over
/// its `Host`: its incoming handler, which `serve`s each request.
///
/// `build` is a function of a `&Host` that answers the application, or an
/// error whose `Display` says why there is none. Off `wasm32-wasip2` it is
/// nothing, so a crate that is a component also builds, and is tested,
/// natively.
#[macro_export]
macro_rules! export {
    ($build:path) => {
        #[cfg(all(target_os = "wasi", target_env = "p2"))]
        const _: () = {
            use $crate::__private::wasip2::exports::http::incoming_handler::{
                Guest, IncomingRequest, ResponseOutparam,
            };

            struct Component;

            impl Guest for Component {
                fn handle(request: IncomingRequest, out: ResponseOutparam) {
                    $crate::serve($build, &request, out);
                }
            }

            $crate::__private::wasip2::http::proxy::export!(Component);
        };
    };
}
