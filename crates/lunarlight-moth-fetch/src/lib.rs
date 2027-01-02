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
//! let served;
//! export default {
//!   fetch: (request, env, ctx) => {
//!     served ??= host(app, { ...portsOf(env), packs: true, pipe: (length) => new FixedLengthStream(length) });
//!     return served.fetch(request, { waitUntil: (work) => ctx.waitUntil(work) });
//!   },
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
//! # One application for each set of ports
//!
//! `host(app, ports)` is one application, built with the ports it is called
//! with. Call it once for each set of ports and keep what it answers: a
//! Worker calls it with its `env` at the first event its isolate takes, Deno,
//! Node and Bun as they start, and a Durable Object with a database of its
//! own once for itself, beside the one of its Worker.
//!
//! A runtime takes one event after another, and several at once while one
//! waits. The first event builds the application and starts it, its start
//! steps run; those that arrive while it starts wait for that start, and
//! every later one finds it started. A build or a start that fails leaves
//! nothing started, so the next event tries again.
//!
//! An application JavaScript holds no more is let go of with its ports,
//! where the runtime has a `FinalizationRegistry`, as each of these has.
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
//!   On a Worker they are its own `fetch` and `connect`, and elsewhere those
//!   of [`SOCKETS`], as below.
//! - **Configuration**: `vars`, read by `Ports::var`, and `secret(name)`,
//!   by `Ports::secret`, which waits where it answers a promise, as a store
//!   of secrets does, kept where it cannot be printed.
//! - **Stores**: `sql(kind)` and `kv(kind)`, the binding of the kind, which
//!   the application makes the adapter of that kind of.
//! - **The rest**: `ai` and `streams`, and any other member by
//!   `Ports::port`.
//! - **The time and random bytes**: `lunarlight-clock`'s
//!   [`SystemClock`](lunarlight_clock::SystemClock) and `lunarlight-rand`'s
//!   [`SystemRandom`](lunarlight_rand::SystemRandom), which `Fetch::new`
//!   draws each request's id from as well.
//!
//! The application's lines are written where it names a sink with
//! [`App::log`](lunarlight_moth::App::log); `Console` writes them to the
//! runtime's console, each an object, with its level, its message, its trace
//! and its fields.
//!
//! With the `problem` feature, which is off by default, a port that was not
//! handed in, and a client that was not made of one, explain themselves as a
//! `lunarlight_problem::Problem`.
//!
//! # A request sent again
//!
//! A group with an `Idempotency-Key` has all of it here. One sent again waits
//! for the first by the runtime's `setTimeout`, where the group says
//! `Idempotent::waiting`.
//!
//! Work that is `Idempotent::finishing` goes on where its client hangs up, as
//! the promise of its answer does. A Worker ends what it does for a client
//! that went, so that work is handed to `given.waitUntil` before it begins,
//! and the work of no other request is.
//!
//! Cloudflare gives it thirty seconds past its client. Work it cuts leaves its
//! key held until the key ends, and no line says so. In a Worker that hands in
//! no `waitUntil`, the first such request of an application is an error on the
//! console that says what to hand in.
//!
//! # Connections from Node, Bun and Deno
//!
//! [`SOCKETS`], `sockets.js`, holds the two ports of egress for a runtime that
//! has no `cloudflare:sockets` and looks names up by itself:
//!
//! ```text
//! import { connect, outward } from "./sockets.js";
//!
//! // The runtime's own `fetch` and a `connect` for the servers you name yourself, on
//! // your own network among them, and beside them a `fetch` for the places anybody
//! // else may name, a webhook's or a feed's.
//! const { fetch: checked } = outward(app);
//! const ports = { fetch, connect, checked };
//! ```
//!
//! An application is handed both, and takes each by its name under the policy
//! it is for:
//!
//! ```ignore
//! let own = ports.http(Policy::STANDARD.outward(Outward::InternalAllowed))?;
//! let named = ports.http_named("checked", Policy::STANDARD.outward(Outward::NamesUnchecked))?;
//! ```
//!
//! `connect(address, { secureTransport })` is for all three, and is what a mail
//! server, a database or a chat service is spoken to through. `outward(app)`
//! is such a `connect`, and a `fetch` for Node and Deno.
//!
//! In Bun that `fetch` refuses every request, by name, and sends none. It sends
//! over the connection whose address was checked, which the runtime's
//! `node:http` has to take as it is handed one; Node's and Deno's do, and of
//! Bun's that is not known. One that connected by itself would look the name up
//! again, past the check.
//!
//! - **Turning to TLS in place**, as STARTTLS does, goes on over TLS or not at
//!   all. Where the other side sent more than was read, a read still waits, or
//!   the handshake fails, the connection is ended, and nothing more is written to
//!   it in the clear. Whether a server offers it is its protocol's to ask, before
//!   `startTls()` is.
//! - **A certificate** is trusted and names the host, whatever
//!   `NODE_TLS_REJECT_UNAUTHORIZED` says. Where the place is looked up by another
//!   name than the certificate's, `startTls({ expectedServerHostname })` says it.
//! - **Outward**, a host is looked up once, and refused where any address it
//!   stands for is not out on the internet. The connection is made to an address
//!   of that one answer, and judged once more as it is made, so a name that
//!   stands for another address a moment later leads nowhere new. `fetch` asks
//!   all of it again at each redirect it follows.
//! - **The rules** of addresses are `lunarlight-egress`', asked of the module by
//!   `mothPublic`, so the JavaScript keeps no list of its own: IPv4, IPv6, each
//!   form one carries the other in, and every special-purpose range.
//!
//! The policy of the checked `fetch` still says `Outward::NamesUnchecked`, as
//! what a `fetch` checks is not its to know.
//! `fetch` sends each request over a connection of its own, and reads a
//! request's body whole first.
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
//! [`Wake`](lunarlight_moth::Wake) on its answer, a job answers one, and so may
//! the work a handler left: the name of a job of the application's and the
//! instant it is to run at. The host hands it to `given.wake(job, at)`.
//!
//! Where that answers a promise, the event is answered once it settled, so what
//! a client was told of is kept; one that is refused is a line on the console.
//! What left work wakes is kept within `given.waitUntil`.
//!
//! Where no `wake` is handed in, the host waits until that instant within
//! `given.waitUntil`, and then fires the job, and so the one that wakes in its
//! turn. One whose instant has passed is fired at once. Each wake is a run of
//! its own, one that fails is not run again, and a runtime that ends before the
//! instant loses it with no word. What keeps wakes longer is the `wake` you hand
//! in.
//!
//! # A Durable Object that keeps them
//!
//! [`OBJECT`], `object.js`, is the class of a Durable Object whose alarm runs
//! the jobs that were woken, and the `wake` that leaves one with it:
//!
//! ```text
//! import { DurableObject } from "cloudflare:workers";
//! import { host } from "./fetch.js";
//! import { object, waker } from "./object.js";
//!
//! // `WAKES` is the binding of the class, its `class_name` `Woken`.
//! export class Woken extends object(DurableObject, app, (env, ctx) => portsOf(env)) {}
//!
//! let served;
//! export default {
//!   fetch: (request, env, ctx) => {
//!     served ??= host(app, portsOf(env));
//!     return served.fetch(request, { waitUntil: (work) => ctx.waitUntil(work), wake: waker(env.WAKES) });
//!   },
//! };
//! ```
//!
//! Each object is served by an application of its own, built with the ports
//! the last argument makes, of the object's `ctx.storage` too. `waker` leaves
//! every job with the one object named `wakes`, or the name it is given. A
//! request sent on to the object is answered by its application, and what
//! that answer wakes is kept there.
//!
//! Each wake is kept in the object's storage, and the alarm set for the
//! earliest:
//!
//! - **Two wakes** are each run at their instant, whichever was left first. Two
//!   of one job for one instant are one, and those of a job that came meanwhile
//!   are one run, for the last of them.
//! - **One in the past** is run at once, for the instant it was left at.
//! - **A job that fails** is run again after two seconds, and then after waits
//!   that double, six times at most, as the platform fires an alarm again.
//!   It holds no other job back meanwhile. One given up on is a line on the
//!   console that names it.
//! - **Jobs that are due together** run one after another, the earliest first.
//! - **So many**: a job has 1,024 wakes waiting at most, as in the ledger of a
//!   native process. One more is not kept, which a line on the console says.
//! - **An alarm that throws**, as one whose storage is down, is fired again by
//!   the platform the same way, and its wakes stay. After its last retry they
//!   wait until another is left, and a line says so.
//! - **An object let go of** before an instant is made again by its alarm, and
//!   runs what it kept. One let go of as a job runs has that job run again, as
//!   one that failed.
//!
//! So a job that is woken runs at least once, and is one that may run twice. One
//! woken again as it runs, for the same instant too, runs again.
//!
//! ## One alarm, and a use of your own for it
//!
//! An object has one alarm, and setting it moves it. A class that extends this
//! one may have methods and an `alarm` of its own. The wakes set the alarm only
//! where there is none or a later one, and never clear it. `super.alarm(info)`
//! runs what is due and answers `{ ran, next }`: each job it ran as `{ job, at,
//! failed }`, none where the alarm was for something else, and when the next
//! wake is due, where one waits.
//!
//! One that holds something every 60 seconds beside the wakes:
//!
//! ```text
//! export class Held extends object(DurableObject, app, portsOf) {
//!   async alarm(info) {
//!     await super.alarm(info);
//!     const { storage } = this.ctx;
//!     // An alarm for a wake is none for what is held, so its own instant is kept.
//!     let held = (await storage.get("held")) ?? Date.now();
//!     if (held <= Date.now()) {
//!       await this.hold();
//!       held = Date.now() + 60_000;
//!       await storage.put("held", held);
//!     }
//!     const set = await storage.getAlarm();
//!     if (set === null || set > held) await storage.setAlarm(held);
//!   }
//! }
//! ```
//!
//! It asks `getAlarm()` right before it sets its own, and leaves one that is
//! sooner, as a wake may be left while it holds: one set by `next` alone would
//! move that wake's alarm later. A method that sets the alarm does the same.
//!
//! One that sets its own first and then asks `super.alarm` needs no more: a
//! wake that is sooner takes the alarm, and one that is later leaves it.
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
//! nothing, and the runtime throws. An isolate or a process that goes on
//! holds what the panic left in its memory, so a handler that can fail
//! answers a `Result`, and does not panic.
//!
//! So does a piece of work a handler left that panics: none is told it was
//! not done, no piece beside it goes on, and the place it held stays taken.
//! The shared suite's `panickedLater` is for a host whose process unwinds,
//! and is not asked of this one.
//!
//! What the panic said is a line on the console first, through the rules of
//! every application that started, as which of them panicked is not known. It is said where each of them would write the same
//! of it, and withheld where they would not. An application that keeps a
//! panic hook of its own, by `App::keeping_panic_hook`, sets it in its build,
//! and no application that starts after it takes it away.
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
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod outward;

pub use crate::host::{Fetch, Host, HostLimits};
pub use lunarlight_moth_fetch_handler::Told;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use lunarlight_moth_fetch_handler::{Console, PortError, Ports, UnboundPort};

/// The module the runtime's own main module imports: `host(app, ports)`,
/// the application served, and `every(served)`, its jobs run each at its
/// instant.
///
/// It imports nothing, and is handed the application's glue as
/// `wasm-bindgen --target web --out-name app` writes it, once that is
/// instantiated, so it is written beside it.
pub const ENTRY: &str = include_str!("../fetch.js");

/// The module of a Durable Object that serves an application and keeps the
/// jobs an answer or a job woke: `object(DurableObject, app, portsOf)`, the
/// class a Worker exports, and `waker(namespace)`, the `wake` a Worker hands
/// in, which leaves a job with one.
///
/// It imports [`ENTRY`]'s `fetch.js`, so it is written beside it.
pub const OBJECT: &str = include_str!("../object.js");

/// The module that serves the application in Node: `listen(served,
/// options)`, an HTTP server of `node:http` that hands each request to it as
/// a `Request` of Fetch, its time and its connections bounded by the limits
/// the application is served within.
///
/// It imports `node:http` and `node:stream`, so it is written beside
/// [`ENTRY`] for Node alone.
pub const NODE: &str = include_str!("../node.js");

/// The module of the sockets of Node, Bun and Deno: `connect`, the port of
/// that name, a connection in the clear, over TLS or turned to TLS in place;
/// and `outward(app)`, a `connect` and, for Node, a `fetch` that reach
/// addresses out on the internet alone.
///
/// It imports modules of `node:` alone, which each of the three has, and is
/// handed the application's glue, whose rules of addresses it asks.
pub const SOCKETS: &str = include_str!("../sockets.js");

/// What [`serve!`] writes into the application's crate names, and nothing
/// an application calls itself.
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
#[doc(hidden)]
pub mod __private {
    pub use crate::entry::Served;
    pub use crate::outward::public;
    pub use {js_sys, wasm_bindgen, web_sys};
}

/// Serves the application that `build` makes: writes into the calling
/// crate the class `Moth`, an application for each set of ports it is made
/// with, that [`ENTRY`] hands the runtime's events to.
///
/// `build` is a function of the `Ports` handed in that answers a
/// [`Fetch`], or an error, which is not looked at: its words may quote
/// whatever a port answered. It is a function that answers at once or an
/// `async` one, which may ask before it answers, as
/// `lunarlight_moth_fetch_handler::Build` says. It is called by the first
/// event an application takes, and again by the next where it failed.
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
        /// The application served with `ports`, made here, where its build
        /// is named as the caller names it.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        fn __lunarlight_moth_fetch_served(
            ports: $crate::__private::wasm_bindgen::JsValue,
        ) -> $crate::__private::Served {
            $crate::__private::Served::new(ports, $build)
        }

        /// Whether an address is out on the internet, for the JavaScript that
        /// connects to one.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = mothPublic,
                                    wasm_bindgen = $crate::__private::wasm_bindgen
                                )]
        #[must_use]
        pub fn __lunarlight_moth_fetch_public(address: &str) -> bool {
            $crate::__private::public(address)
        }

        // wasm-bindgen's derive of an exported struct names `wasm_bindgen`
        // as it is, whatever path it is given, so the class is in a module
        // of its own that brings that name in, where no name of the caller's
        // is in the way.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[doc(hidden)]
        mod __lunarlight_moth_fetch {
            use $crate::__private::wasm_bindgen;

            /// The application served with one set of ports, which
            /// `fetch.js` makes one of for each.
            #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                                js_name = Moth,
                                                wasm_bindgen = $crate::__private::wasm_bindgen
                                            )]
            pub struct __LunarlightMothFetch {
                served: $crate::__private::Served,
            }

            #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                                js_class = Moth,
                                                wasm_bindgen = $crate::__private::wasm_bindgen
                                            )]
            impl __LunarlightMothFetch {
                /// The application, built with `ports` by its first event.
                #[wasm_bindgen(constructor)]
                pub fn new(ports: $crate::__private::wasm_bindgen::JsValue) -> Self {
                    Self {
                        served: super::__lunarlight_moth_fetch_served(ports),
                    }
                }

                /// A request, answered by the application.
                pub fn fetch(
                    &self,
                    request: $crate::__private::web_sys::Request,
                    given: $crate::__private::wasm_bindgen::JsValue,
                ) -> $crate::__private::js_sys::Promise {
                    self.served.fetch(request, given)
                }

                /// A job of the application, run for an instant.
                pub fn run(
                    &self,
                    job: ::std::string::String,
                    due: $crate::__private::wasm_bindgen::JsValue,
                    given: $crate::__private::wasm_bindgen::JsValue,
                ) -> $crate::__private::js_sys::Promise {
                    self.served.run(job, due, given)
                }

                /// The application's jobs.
                pub fn jobs(&self) -> $crate::__private::js_sys::Promise {
                    self.served.jobs()
                }

                /// The application's job due first after an instant.
                pub fn next(
                    &self,
                    after: $crate::__private::wasm_bindgen::JsValue,
                ) -> $crate::__private::js_sys::Promise {
                    self.served.next(after)
                }

                /// The limits the application is served within.
                pub fn limits(&self) -> $crate::__private::js_sys::Promise {
                    self.served.limits()
                }
            }
        }
    };
}
