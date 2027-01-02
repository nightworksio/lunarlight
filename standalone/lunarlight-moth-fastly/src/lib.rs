//! Moth on Fastly Compute: each request a service receives answered by an
//! application, with the store in a Fastly KV store, files in a bucket of
//! S3's and egress through Fastly's dynamic backends.
//!
//! A Compute service runs once for each request: Fastly starts the program,
//! hands it the request, and ends it once the answer is sent. So `serve`
//! does in one call what a host that keeps running does once and then for
//! each request:
//!
//! 1. it tells the host which version of its calls the program makes;
//! 2. it builds the application with the function it is handed, and awaits
//!    its start;
//! 3. it reads the request into an `http` crate `Request`;
//! 4. it has [`App::answer`](lunarlight_moth::App::answer) answer it, and
//!    sends the answer back.
//!
//! It exists where a Compute service runs (`wasm32-wasip1`), through the
//! `fastly` crate; anywhere else this crate holds what it hands an
//! application, and nothing a program can call.
//!
//! ```ignore
//! use lunarlight_clock::SystemClock;
//! use lunarlight_egress::{Egress, NoResolver, Outward, Policy};
//! use lunarlight_moth::App;
//! use lunarlight_moth_fastly::egress::FastlyHttp;
//! use lunarlight_moth_fastly::kv::{Fastly, FastlyKv};
//! use lunarlight_moth_fastly::{egress, serve};
//! use lunarlight_rand::SystemRandom;
//!
//! /// What the application's handlers use, as this host gives it.
//! struct Context {
//!     pages: FastlyKv<Fastly, SystemRandom>,
//!     http: Egress<FastlyHttp, NoResolver>,
//!     clock: SystemClock,
//! }
//!
//! async fn home() -> &'static str {
//!     "hello"
//! }
//!
//! fn application() -> Result<App<Context>, Box<dyn std::error::Error>> {
//!     let store = Fastly::open("pages")?;
//!     let pages = FastlyKv::overwrite_protection_unproven(store, SystemRandom);
//!     let http = egress::client(Policy::STANDARD.outward(Outward::NamesUnchecked))?;
//!     let context = Context { pages, http, clock: SystemClock };
//!     Ok(App::new(context).get("/", home)?)
//! }
//!
//! fn main() {
//!     serve(application);
//! }
//! ```
//!
//! # What the application is given
//!
//! - **The store**: `kv`, which is `lunarlight-store-fastly-kv`, over a KV
//!   store the service is linked to, opened by its name. That one writer
//!   of several wins rests on Fastly's word alone, as its documentation
//!   says, and a deleted key is kept a day as an empty item.
//! - **No store for sign-in or workflows.** Fastly may answer a read with what
//!   was there before the last write. A person who signed out would be let in
//!   by such a read, and a workflow would do a step again that it had done. So
//!   keep neither in a Fastly KV store: keep there what may be a little late,
//!   such as pages and settings.
//! - **What to keep them in.** `lunarlight-store-dynamodb`, made by
//!   `DynamoDbKv::one_region_or_mrsc`, reads what was last written, and sends through any client, so it
//!   takes the one `egress` gives. No test runs it on Compute yet. Fastly gives
//!   no scheduled job, so workflows need a host that has one all the same.
//! - **Egress**: `egress`, which is `lunarlight-egress-fastly`, a client
//!   held to an egress policy that sends through a backend it makes for
//!   each origin. The service has to be allowed dynamic backends.
//! - **Files**: `files`, which is `lunarlight-files-s3`, the kit's files
//!   port in a bucket of S3's, or of a service that speaks its API, such as
//!   Fastly's Object Storage, sent through a client of `egress`: Compute
//!   has no store of files a service keeps.
//! - **The time**, `lunarlight-clock`'s
//!   [`SystemClock`](lunarlight_clock::SystemClock), and **random bytes**,
//!   `lunarlight-rand`'s [`SystemRandom`](lunarlight_rand::SystemRandom),
//!   which `serve` also draws each request's id from.
//! - **Its settings**: `Stores`, Fastly's Config Store and Secret Store read
//!   as one through `lunarlight_settings`' `Reader`, each setting a secret. One
//!   that is in both is refused, and one whose name neither can hold is told
//!   with every other that is wrong, before the application is built.
//! - **No SQL database and no scheduled job.** Fastly Compute has none, so
//!   an application that asks for a database fails to build here, by a port
//!   this host does not give, and one with a job does not start.
//! - **A queue only beside its requests.** Compute has none and no timer. A
//!   `Service` made with `Service::polling` keeps one in a KV store, and
//!   hands a batch of it over once an answer is sent, so a message waits for
//!   the next request. Two requests at once may be handed one message, which
//!   `lunarlight_queue`'s `KvQueue::shared` has the application say it can
//!   take. An application that consumes a queue without one does not start.
//!   Fastly takes one write a second to a key, so a service that does more than
//!   some twenty messages a second lets go of what is done slower than it does
//!   it: it calls `Backlog::forget` at times.
//!
//! The application's lines are written where it names a sink with
//! [`App::log`](lunarlight_moth::App::log): what a Compute program writes
//! to its standard error is shown by Fastly's log tail, which a person
//! reads, so `LogLines::stderr(LogForm::Text)` writes a line
//! as text there; and `LogForm::Json` writes JSON lines to a log endpoint
//! of the service, for whatever it sends them to.
//!
//! # A panic
//!
//! A panic traps, as WebAssembly unwinds nothing: the program ends, the
//! application answers nothing, and Fastly answers the request `500` with a
//! page of its own. What the panic said is a line on the standard error
//! first, through the application's redactor, unless it is
//! `App::keeping_panic_hook`. Every other request has a run of its own, and
//! is not touched.
//!
//! # No connection held
//!
//! A program ends once its answer is sent, and has no executor to wait
//! for a stream's next event or a socket's next message, so it holds no
//! connection. `serve` takes a function that builds an `App<C>`, which
//! holds none, so an application with a route of `App::events` or
//! `App::socket`, an `App<C, Held>`, fails to build for Compute, as it is
//! compiled, and not at its first request.
//!
//! For the same reason a job an answer wakes, a
//! [`Wake`](lunarlight_moth::Wake), is not run: there is no instant past the
//! answer to wait for, nor a timer to wait with. The application logs a
//! warning that names the job.
//! One that work left through a `Leave` wakes is logged alike.
//!
//! # The body
//!
//! The application says the most of a body it reads,
//! [`App::most_body`](lunarlight_moth::App::most_body), and no more of one
//! is read: none where the request's `Content-Length` announces more, and
//! otherwise one byte past it, so that the application refuses the request
//! `413` as it refuses every body too long. An application without a limit
//! is handed the whole body.
//!
//! A body its handler takes as a `BodyStream` is read as the handler asks,
//! and an answer of an `AnswerStream` is streamed to the client as it is
//! written, and abandoned where it broke off. One that says its length is sent
//! with that `Content-Length`, and not in chunks. There is no timer here, so
//! the time of either is read from the clock at each piece.
//!
//! # Waiting
//!
//! A Compute service has no executor, and needs none: Fastly answers each
//! call before the program runs on, so the store and the egress client
//! answer when they are first polled.
//!
//! The application's start, its answer, the work after it and a queue's
//! consumers are each run as `lunarlight_moth::run` runs a future: one that
//! wakes itself, as one that yields does, goes on, and one that waits unwoken
//! waits for something nothing here will ever wake. Work after an answer that
//! does is cut, with a line on the standard error.
//!
//! The work a handler leaves through a `Leave` is started among the work
//! after its answer, and cut at its deadline. Each piece the run's end leaves
//! undone is named in a line of its own, and told so before the run ends.
//!
//! # What is answered in the application's place
//!
//! Each with its status alone, as `lunarlight_moth::Unserved` says every
//! host answers, and with a line on the standard error that says why,
//! which names no value of the request and passes through the
//! application's redactor, or through one of every rule that ships where
//! no application was started:
//!
//! - `503` where the application could not be built or its start failed:
//!   nothing of the request was looked at, and a service that is mended
//!   answers it. The line names the step that failed and not its error,
//!   whose words may quote what the step connected to, as Moth's own
//!   explanation of a start withholds them; for the same reason, the error
//!   of an application that was not built is not written.
//! - `400` where the request's URL is no URI the `http` crate reads.
//! - `500` where the application's start or its answer waited.
//!
//! A request whose body broke off before it was read is the application's to
//! refuse, as `lunarlight_moth::Refusal::Broken`, and a line on the standard
//! error says so as well.
//!
//! With the `problem` feature, which is off by default, an `Unopened`, why a
//! store of the service's was not opened, explains itself as a
//! `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(test, all(target_arch = "wasm32", target_os = "wasi")))]
mod body;
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod fastly;
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod fastly_settings;
#[cfg(all(
    feature = "problem",
    any(test, all(target_arch = "wasm32", target_os = "wasi"))
))]
mod problem;
#[cfg(any(test, all(target_arch = "wasm32", target_os = "wasi")))]
mod received;
#[cfg(any(test, all(target_arch = "wasm32", target_os = "wasi")))]
mod served;
#[cfg(any(test, all(target_arch = "wasm32", target_os = "wasi")))]
mod service;
#[cfg(any(test, all(target_arch = "wasm32", target_os = "wasi")))]
mod settings;
#[cfg(test)]
mod testing;
#[cfg(any(test, all(target_arch = "wasm32", target_os = "wasi")))]
mod unserved;

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
pub use crate::fastly::serve;
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
pub use crate::service::Service;
#[cfg(any(test, all(target_arch = "wasm32", target_os = "wasi")))]
pub use crate::settings::{Stores, Unopened};
pub use lunarlight_egress_fastly as egress;
pub use lunarlight_files_s3 as files;
pub use lunarlight_store_fastly_kv as kv;
