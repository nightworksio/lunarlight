//! Moth over Fetch: one wasm module that serves an application on
//! Cloudflare Workers, Deno, Node and Bun, each request a `Request` of Fetch
//! answered with a `Response`, and every port the application uses handed in
//! from JavaScript.
//!
//! The module imports nothing of any runtime's: no `cloudflare:sockets`, no
//! `Deno` and no `node:` module. What differs between them is the few lines
//! of JavaScript in front of it, which hand each request over with what the
//! runtime has beside it.
//!
//! An application's crate builds as a `cdylib` for `wasm32-unknown-unknown`
//! and hands [`serve!`] the function that builds it. This crate's [`ENTRY`]
//! module, `fetch.js`, is imported by the runtime's own main module, and
//! [`NODE`], `node.js`, serves it in Node.
//!
//! ```ignore
//! use std::error::Error;
//!
//! use lunarlight_moth::App;
//! use lunarlight_moth_fetch::{Console, Fetch, Ports, serve};
//!
//! /// What the application's handlers use, as this host gives it.
//! struct Context {
//!     region: String,
//! }
//!
//! async fn home() -> &'static str {
//!     "hello"
//! }
//!
//! fn build(ports: &Ports) -> Result<Fetch<Context>, Box<dyn Error>> {
//!     let context = Context { region: ports.var("REGION")? };
//!     let app = App::new(context).log(Console).get("/", home)?;
//!     Ok(Fetch::new(app))
//! }
//!
//! serve!(build);
//! ```
//!
//! The crate is built and bound to its glue as any module of
//! `wasm-bindgen`'s is:
//!
//! ```text
//! cargo build --release --target wasm32-unknown-unknown
//! wasm-bindgen --target web --out-dir build --out-name app target/wasm32-unknown-unknown/release/notes.wasm
//! ```
//!
//! and `build/` holds `fetch.js`, written from [`ENTRY`], beside the
//! `app.js` and the `app_bg.wasm` that `wasm-bindgen` wrote.
//!
//! # Serving it
//!
//! `host(app, ports)` of `fetch.js` is the application, once the glue is
//! instantiated: its `fetch(request, given)` answers a request, and `given`
//! is what the runtime has beside it.
//!
//! ```text
//! // Deno
//! const served = host(app, ports);
//! Deno.serve((request, info) => served.fetch(request, { client: info.remoteAddr.hostname }));
//!
//! // Bun
//! Bun.serve({ fetch: (request, server) => served.fetch(request, { client: server.requestIP(request)?.address }) });
//!
//! // Node, through node.js
//! await listen(served, { port: 8080 });
//!
//! // A Worker, which packs what it sends and wants a body's length of its own stream
//! const served = (env) => host(app, { ...portsOf(env), packs: true, pipe: (length) => new FixedLengthStream(length) });
//! export default {
//!   fetch: (request, env, ctx) => served(env).fetch(request, { waitUntil: (work) => ctx.waitUntil(work) }),
//! };
//! ```
//!
//! An edge that does more than Fetch asks says so by two more members of
//! `ports`:
//!
//! - `packs: true`, where it packs what it sends by the client's
//!   `Accept-Encoding` and rewrites that header before the application reads
//!   it, as workerd does. The application then packs nothing.
//! - `pipe(length)`, where it sends a stream of no length of its own in
//!   chunks: a pipe of `{ writable, readable }` that sends a body of `length`
//!   bytes with that `Content-Length`, as workerd's `FixedLengthStream` is.
//!   An answer that announces its length is written into it, and any other
//!   into Fetch's own `TransformStream`.
//!
//! Deno, Node and Bun hand in neither.
//!
//! On a Worker the application is told who sent a request by
//! `CF-Connecting-IP`, which the Worker names with [`Fetch::trusting`].
//!
//! # A build that waits
//!
//! A build may have to ask before the application can be built, as one
//! that reads its sign-in provider's metadata first. Such a build is an
//! `async fn`, and `serve!` takes it as it takes
//! one that answers at once:
//!
//! ```ignore
//! async fn build(ports: &Ports) -> Result<Fetch<Context>, Box<dyn Error>> {
//!     let provider = discovered(ports).await?;
//!     let app = App::new(Context { provider }).log(Console).get("/", home)?;
//!     Ok(Fetch::new(app))
//! }
//!
//! serve!(build);
//! ```
//!
//! The events that arrive while it waits wait with it, as they wait for a
//! start.
//!
//! A build that fails is written on the console, and why it failed only
//! where its error is a [`Told`], as it is or boxed: its words are written
//! in the application's source, so they hold no secret. Any other error
//! may quote what was answered, a key among them, and is not written.
//!
//! # One application for each isolate or process
//!
//! A runtime takes one event after another, and several at once while one
//! waits. The first event builds the application, with the ports it hands
//! in, and starts it, its start steps run; those that arrive while it starts
//! wait for that start, and every later one finds it started. A build or a
//! start that fails leaves nothing started, so the next event tries again.
//!
//! # The ports
//!
//! `Ports` is the object of ports the JavaScript hands in. Each is found
//! by a member of it, and nothing by a name of the runtime's own:
//!
//! - **Egress**: `fetch`, which `Ports::http` makes a client of
//!   `lunarlight-egress-fetch` of, and `connect`, a socket opener of the shape
//!   `cloudflare:sockets`' `connect` has, which `Ports::sockets` makes one
//!   of `lunarlight-egress-workers` of. Each is held to an egress policy.
//! - **Configuration**: `vars`, read by `Ports::var`, and `secret(name)`,
//!   by `Ports::secret`, which waits where it answers a promise, as a store
//!   of secrets does, kept where it cannot be printed.
//! - **Stores**: `sql(kind)` and `kv(kind)`, the binding of the kind, which
//!   the application makes the adapter of that kind of.
//! - **The rest**: `ai` and `streams`, and any other member by
//!   `Ports::port`.
//! - **The time and random bytes**: [`SystemClock`] and [`SystemRandom`],
//!   which `Fetch::new` draws each request's id from as well.
//!
//! The application's lines are written where it names a sink with
//! [`App::log`](lunarlight_moth::App::log); `Console` writes them to the
//! runtime's console, each an object, with its level, its message, its trace
//! and its fields.
//!
//! # Requests
//!
//! A request is read into an `http` crate request, its body as far as the
//! application reads one, as [`App::taken`](lunarlight_moth::App::taken)
//! reads it: none where its `Content-Length` announces more than the
//! application's body limit, and otherwise one byte past it at most. So the
//! application refuses it `413` as it refuses every body too long.
//!
//! A body its handler takes as a `BodyStream` is asked of the runtime as the
//! handler asks, and an answer of an `AnswerStream` is written into a stream
//! the runtime sends, which ends in an error where the answer broke off. A
//! stream of events is written into one as it is published.
//!
//! `given.client` names who sent the request, where the runtime says so:
//! Node's socket's address, Deno's `remoteAddr`, Bun's `requestIP`.
//!
//! A header's value is read a byte for each of its characters, as Fetch
//! holds one, and written back so.
//!
//! Each is answered by the host, with no body and a line on the console
//! that names no value of the request, where the application cannot answer
//! it, as `lunarlight_moth::Unserved` says:
//!
//! - `503` where it did not build or start;
//! - `400` where the request cannot be held as an `http` request;
//! - `500` where it answered with a WebSocket, which Fetch has no way to
//!   hold.
//!
//! A status Fetch sends no response with, outside 200 to 599, is answered
//! `500`. Where the runtime says nothing of `packs`, the application packs
//! what it answers, and a runtime that would pack it again is told it is
//! packed and packs it no more.
//!
//! # What the host keeps to
//!
//! [`HostLimits`], which `limits()` of `fetch.js` reads: the most bytes of a
//! body the application reads, how many connections are served at once, how
//! long a request has to arrive, and how long a connection is held. The
//! JavaScript may cap a body by them before it hands it over, as the
//! application reads no more of one than its limit and a byte, and
//! `node.js` times its requests and its connections by them.
//!
//! A request has thirty seconds to arrive unless the host says otherwise,
//! as a native process gives its head and its body: the application's
//! default body limit of a mebibyte then asks for 35 kilobytes a second.
//!
//! A connection is held five minutes at most, a stream of events among them,
//! as long as `StreamBounds::usual` gives a body that goes by in pieces and
//! a native process holds a connection, so that no client holds one for
//! ever.
//!
//! # Work after an answer
//!
//! Once a request is answered, or a job has run, the work the application
//! does once it has answered, `lunarlight_moth::App::afterwards`, is handed
//! to `given.waitUntil`: the event's `ctx.waitUntil` on a Worker, and
//! elsewhere one that waits for nothing and writes what the work threw.
//!
//! The work a handler leaves through a `Leave` is among it, cut at its
//! deadline, which is below the thirty seconds a Worker is let run once it
//! answered. A Worker is told of no stop, so the deadline is what ends it.
//!
//! # A job an answer wakes
//!
//! A handler that leaves a job to be run later puts a
//! [`Wake`](lunarlight_moth::Wake) on its
//! answer, and a job answers one: the name of a job of the application's and the
//! instant it is to run at. The host hands it to `given.wake(job, at)`, a Durable
//! Object's alarm on a Worker say, and where none is handed in waits until that
//! instant within `given.waitUntil`, and then fires the job, and so the one that
//! wakes in its turn.
//!
//! One whose instant has passed is fired at once. Each wake is a run of its own,
//! one that fails is not run again, and a runtime that ends before the instant
//! loses it with no word. What keeps wakes longer is the `wake` you hand in.
//!
//! # Scheduled jobs
//!
//! The runtime has no cron of the application's own, so the JavaScript runs
//! each job: `jobs()` names each, with the milliseconds between two of its
//! instants where it has a period, `next()` the one due first and when, and
//! `run(job, at)` runs it for that instant, and then the work after it.
//!
//! `every()` of `fetch.js` runs them all, each at its instant, by
//! `setTimeout`; Deno and Node keep it running, and a Worker's `scheduled`
//! calls `run` itself.
//!
//! A job of a moment, `App::schedule_at`, is looked at: `next()` names it
//! at its moment, or a minute from now where that is sooner, and `run` fires
//! it where its moment has come and does nothing otherwise. So `every()`
//! runs it within a minute of a moment the application names meanwhile.
//!
//! A run that fails throws, naming the job; the application logged the
//! failure as it happened.
//!
//! # A panic
//!
//! A panic traps, as WebAssembly unwinds nothing: the application answers
//! nothing, and the runtime throws. What the panic said is a line on the
//! console first, through the application's redactor. An isolate or a
//! process that goes on holds what the panic left in its memory, so a
//! handler that can fail answers a `Result`, and does not panic.
//!
//! A request's body and a response's are the application's, and may hold a
//! credential, so nothing here prints one: the host's own lines name none.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod entry;
mod host;

pub use crate::host::{Fetch, Host, HostLimits};
pub use lunarlight_clock::SystemClock;
pub use lunarlight_moth_fetch_handler::Told;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use lunarlight_moth_fetch_handler::{Console, Ports, Unbound, Unported};
pub use lunarlight_rand::SystemRandom;

/// The module the runtime's own main module imports: `host(app, ports)`,
/// the application served, and `every(served)`, its jobs run each at its
/// instant.
///
/// It imports nothing, and is handed the application's glue as
/// `wasm-bindgen --target web --out-name app` writes it, once that is
/// instantiated, so it is written beside it.
pub const ENTRY: &str = include_str!("../fetch.js");

/// The module that serves the application in Node: `listen(served,
/// options)`, an HTTP server of `node:http` that hands each request to it as
/// a `Request` of Fetch, its time and its connections bounded by the limits
/// the application is served within.
///
/// It imports `node:http` and `node:stream`, so it is written beside
/// [`ENTRY`] for Node alone.
pub const NODE: &str = include_str!("../node.js");

/// What [`serve!`] writes into the application's crate names, and nothing
/// an application calls itself.
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
#[doc(hidden)]
pub mod __private {
    pub use crate::entry::{fetch, jobs, limits, next_due, run};
    pub use {wasm_bindgen, wasm_bindgen_futures, web_sys};
}

/// Serves the application that `build` makes: writes into the calling
/// crate the functions that [`ENTRY`] hands the runtime's events to.
///
/// `build` is a function of the `Ports` handed in that answers a
/// [`Fetch`], or an error, which is not looked at: its words may quote
/// whatever a port answered. It is a function that answers at once or an
/// `async` one, which may ask before it answers, as
/// `lunarlight_moth_fetch_handler::Build` says. It is called by the first
/// event a runtime takes, and again by the next where it failed.
///
/// It is written once in a `cdylib` crate, and writes nothing anywhere but
/// on `wasm32-unknown-unknown`.
///
/// ```ignore
/// fn build(ports: &Ports) -> Result<Fetch<Context>, Box<dyn Error>> {
///     // The application, as the crate documentation shows.
/// }
///
/// lunarlight_moth_fetch::serve!(build);
/// ```
#[macro_export]
macro_rules! serve {
    ($build:expr) => {
        /// A request, answered by the application.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = mothFetch,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_fetch_fetch(
            request: $crate::__private::web_sys::Request,
            ports: $crate::__private::wasm_bindgen::JsValue,
            given: $crate::__private::wasm_bindgen::JsValue,
        ) -> ::core::result::Result<
            $crate::__private::web_sys::Response,
            $crate::__private::wasm_bindgen::JsValue,
        > {
            $crate::__private::fetch($build, &request, ports, given).await
        }

        /// A job of the application, run for an instant.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = mothRun,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_fetch_run(
            ports: $crate::__private::wasm_bindgen::JsValue,
            job: ::std::string::String,
            due: $crate::__private::wasm_bindgen::JsValue,
            given: $crate::__private::wasm_bindgen::JsValue,
        ) -> ::core::result::Result<(), $crate::__private::wasm_bindgen::JsValue> {
            $crate::__private::run($build, ports, &job, due, given).await
        }

        /// The application's jobs.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = mothJobs,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_fetch_jobs(
            ports: $crate::__private::wasm_bindgen::JsValue,
        ) -> ::core::result::Result<
            $crate::__private::wasm_bindgen::JsValue,
            $crate::__private::wasm_bindgen::JsValue,
        > {
            $crate::__private::jobs($build, ports).await
        }

        /// The application's job due first after an instant.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = mothNext,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_fetch_next(
            ports: $crate::__private::wasm_bindgen::JsValue,
            after: $crate::__private::wasm_bindgen::JsValue,
        ) -> ::core::result::Result<
            $crate::__private::wasm_bindgen::JsValue,
            $crate::__private::wasm_bindgen::JsValue,
        > {
            $crate::__private::next_due($build, ports, after).await
        }

        /// The limits the application is served within.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = mothLimits,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_fetch_limits(
            ports: $crate::__private::wasm_bindgen::JsValue,
        ) -> ::core::result::Result<
            $crate::__private::wasm_bindgen::JsValue,
            $crate::__private::wasm_bindgen::JsValue,
        > {
            $crate::__private::limits($build, ports).await
        }
    };
}
