//! Moth on Cloudflare Workers: each request a Worker receives answered by
//! an application, its scheduled jobs fired by a cron trigger, its queues
//! consumed from Workers Queues, its workflows run on Cloudflare's
//! Workflows, and connections held in the isolate and in a Durable
//! Object.
//!
//! A Worker is a module the runtime calls by name: `fetch` for a request,
//! `scheduled` for a cron trigger, `queue` for a batch of messages, and a
//! class of its own for each Durable Object and each Workflow. An
//! application names none of that.
//!
//! Its crate builds as a `cdylib` for `wasm32-unknown-unknown` and hands
//! [`serve!`] the function that builds it. This crate's [`ENTRY`] module,
//! `worker.js`, is the Worker's main module, which hands each event to the
//! application.
//!
//! It reaches the runtime through the `worker` crate's bindings; anywhere
//! else this crate holds the entry module and nothing a program can call.
//!
//! ```ignore
//! use std::error::Error;
//!
//! use lunarlight_moth::App;
//! use lunarlight_moth_workers::d1::D1;
//! use lunarlight_moth_workers::{Console, Env, Worker, serve};
//!
//! /// What the application's handlers use, as this host gives it.
//! struct Context {
//!     notes: D1,
//! }
//!
//! async fn home() -> &'static str {
//!     "hello"
//! }
//!
//! fn build(env: &Env) -> Result<Worker<Context>, Box<dyn Error>> {
//!     let context = Context { notes: env.d1("NOTES")? };
//!     let app = App::new(context).log(Console).get("/", home)?;
//!     Ok(Worker::new(app))
//! }
//!
//! serve!(build);
//! ```
//!
//! The crate is built and bound to its glue as a Worker's module is:
//!
//! ```text
//! cargo build --release --target wasm32-unknown-unknown
//! wasm-bindgen --target web --out-dir build --out-name app target/wasm32-unknown-unknown/release/notes.wasm
//! ```
//!
//! and `build/` holds `worker.js`, written from [`ENTRY`], beside the
//! `app.js`, the `app_bg.wasm` and the `snippets/` that `wasm-bindgen`
//! wrote: `snippets/` holds the JavaScript a crate writes inline, which
//! `app.js` imports, as the `worker` crate does for its own start. The
//! Worker's configuration names `worker.js` as its main module.
//!
//! # A build that waits
//!
//! A build may have to ask before the application can be built, as one
//! that reads its sign-in provider's metadata first. Such a build is an
//! `async fn`, and `serve!` takes it as it takes
//! one that answers at once:
//!
//! ```ignore
//! async fn build(env: &Env) -> Result<Worker<Context>, Box<dyn Error>> {
//!     let provider = discovered(env).await?;
//!     let app = App::new(Context { provider }).log(Console).get("/", home)?;
//!     Ok(Worker::new(app))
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
//! # One application for each isolate
//!
//! An isolate takes one event after another, and several at once while
//! one waits. The first event builds the application, with the Worker's
//! `Env`, and starts it, its start steps run; those that arrive while it
//! starts wait for that start, and every later one finds it started. A
//! build or a start that fails leaves nothing started, so the next event
//! tries again.
//!
//! # What the application is given
//!
//! `Env` is the Worker's bindings, read by their names in the Worker's
//! configuration:
//!
//! - **SQL**: `Env::d1`, a D1 database through `lunarlight-store-d1`,
//!   and `Env::object_sql`, the SQLite database of a Durable Object of
//!   this Worker's through `lunarlight-store-durable-object`, which the
//!   object answers in itself. A key-value store is a table of either,
//!   through `lunarlight-store`'s `SqlKv`.
//! - **Queues**: `Env::queues`, a sender of `lunarlight-queue`'s
//!   that sends each queue's messages through the producer binding it is
//!   named with.
//! - **Files**: `Env::r2`, the kit's files port in an R2 bucket, through
//!   `lunarlight-files-r2`.
//! - **Workflows**: `Env::workflows`, the instances of the application's
//!   workflows in a Workflow of Cloudflare's, `lunarlight-workflow`'s
//!   `Instances`, through the binding it is named with.
//! - **Egress**: `http`, a client of `lunarlight-egress-fetch` that sends
//!   through the runtime's `fetch`, and `sockets`, one of
//!   `lunarlight-egress-workers` that opens connections through
//!   `cloudflare:sockets`, each held to an egress policy.
//! - **Configuration**: `Env::var`, a variable, and `Env::secret`, a
//!   secret, kept where it cannot be printed.
//! - **Metrics**: `Env::binding`, a dataset of Analytics Engine, which
//!   `Analytics` writes a meter's points to.
//! - **The time and random bytes**: `lunarlight-clock`'s
//!   [`SystemClock`](lunarlight_clock::SystemClock) and `lunarlight-rand`'s
//!   [`SystemRandom`](lunarlight_rand::SystemRandom), which `Worker::new`
//!   draws each request's id from as well.
//!
//! The application's lines are written where it names a sink with
//! [`App::log`](lunarlight_moth::App::log); `Console` writes them to the
//! Worker's console, which the platform's logs and `wrangler tail` read. Each
//! is an object, with its level, its message, its trace and its fields,
//! since Workers Logs reads an object's fields into columns and a text's
//! none.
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
//! the runtime sends, which ends in an error where the answer broke off.
//!
//! A header's value is read a byte for each of its characters, as Fetch
//! holds one, and written back so.
//!
//! Each is answered by the host, with no body and a line on the console
//! that names no value of the request, where the application cannot
//! answer it. The line passes through the application's redactor, or
//! through one of every rule that ships where the isolate holds no
//! application.
//!
//! It answers as every host does where it can, as
//! `lunarlight_moth::Unserved` says:
//!
//! - `503` where it did not build or start;
//! - `400` where the request cannot be held as an `http` request;
//! - `500` where the Worker's configuration lacks a binding the request is
//!   sent on through.
//!
//! A request whose body breaks off before it is read is the application's
//! to refuse, as [`Refusal::Broken`](lunarlight_moth::Refusal::Broken),
//! and a line on the console says so.
//!
//! A status Fetch sends no response with, outside 200 to 599, is answered
//! `500`.
//!
//! A panic traps, as WebAssembly unwinds nothing: the application answers
//! nothing, and the platform answers the request with an error page of its
//! own, a `500`. What the panic said is a line on the console first,
//! through the application's redactor, unless it is
//! `App::keeping_panic_hook`.
//!
//! An isolate that goes on taking events holds what the panic left in its
//! memory, so a handler that can fail answers a `Result`, and does not
//! panic.
//!
//! # Scheduled jobs
//!
//! The application's jobs are its own, each a schedule read on a zone's
//! wall clock, and a cron trigger is the platform's, read in UTC. So the
//! Worker has one cron trigger, `* * * * *`, and each time it fires the
//! jobs due since it last fired run, each for the instant it was due at,
//! in the order they are due.
//!
//! A Worker whose trigger fires less often says how often with
//! `Worker::every`. A job whose hour is the choice of whoever deploys the
//! Worker is given a trigger of its own with `Worker::cron`, by the text the
//! deployment writes it with: that trigger fires that job and no other, and
//! the trigger of the rest leaves it alone.
//!
//! A job of a moment, `App::schedule_at`, is looked at by the trigger of the
//! rest: each firing asks its moment, and runs it for that moment where the
//! moment has come by the firing's instant. It runs no sooner than that
//! firing; one that must run to the second is a Durable Object's alarm.
//!
//! A firing whose jobs did not all run throws, naming the jobs that failed,
//! so that the platform counts it as failed; the application logged each
//! failure as it happened.
//!
//! # Work after an answer
//!
//! Once a request is answered, a cron trigger's jobs have run or a batch
//! of messages is handled, the work the application does once it has
//! answered, `lunarlight_moth::App::afterwards`, is handed to the event's
//! `waitUntil`. That keeps the isolate running until it is done; as all
//! that is held, as the platform may evict an isolate once its events are
//! done.
//!
//! A Durable Object begins it beside the answer, as an object runs until
//! the work it began is done.
//!
//! The work a handler leaves through a `Leave` is among it, cut at its
//! deadline, which is below the thirty seconds a Worker is let run once it
//! answered. A Worker is told of no stop, so the deadline is what ends it.
//!
//! The work of a request that goes on where its client hangs up, as
//! `Idempotent::finishing` has it, is handed to the event's `waitUntil` before it
//! begins, as the platform cuts a request whose client is gone. It has the thirty
//! seconds the platform gives work once the client left.
//!
//! # A job an answer wakes
//!
//! A handler that leaves a job to be run later puts a
//! [`Wake`](lunarlight_moth::Wake) on its answer, and a job answers one. The
//! Worker waits for its instant within the event's `waitUntil` and then fires
//! the job, and the work after it, and so the job that one wakes in its turn.
//! One whose instant has passed is fired at once.
//!
//! Each wake is a run of its own, and one that fails is not run again. Work
//! left through a `Leave` wakes one alike.
//!
//! The platform keeps an isolate for a bounded time after its answer, so a
//! job whose instant is further off than that is cut with no word: one that
//! must run then is set as a Durable Object's alarm by the handler itself. An
//! object has one alarm, and setting it moves it, so a handler that is to keep
//! the sooner of two reads `Object::wakes_at` first.
//!
//! # Metrics in Analytics Engine
//!
//! `Analytics` writes a `lunarlight-trace` meter's points to a dataset of
//! Workers Analytics Engine, bound by its name, once each event is done.
//! It is an `After`, handed to the application with
//! [`App::after`](lunarlight_moth::App::after), so its work runs through
//! the event's `waitUntil`.
//!
//! Analytics Engine sums the points it is written, so the meter counts
//! delta points, and `Analytics::new` refuses one that counts cumulative
//! ones.
//!
//! Each point is one data point, as [`analytics`] lays it out:
//!
//! - the metric's name is its index;
//! - its attributes are its blobs, sorted by key, each `key=value`;
//! - a counter's value, or a histogram's count, sum and buckets, are its
//!   doubles.
//!
//! A metric no data point holds, such as a histogram of more than 17
//! bounds, whose buckets are past the 20 doubles of a data point, is
//! refused whole, with a line of the console that names it, rather than
//! cut. At most 250 points are written in an invocation, as the runtime
//! takes no more. `Analytics::written` counts what was written, refused and
//! thrown back.
//!
//! ```ignore
//! let meter = Metering::new("notes", redactor, Temporality::Delta).start(SystemClock);
//! let analytics = Analytics::new(env.binding("METRICS")?, &meter)?;
//! let app = App::new(context).metered(&meter, SystemClock).after(analytics);
//! ```
//!
//! # Queues
//!
//! A batch Workers Queues hand the Worker is consumed by the application's
//! consumers, which it adds with `lunarlight-moth-queue`'s `AppQueues`,
//! each message by the consumer of its queue. Each message's body is an
//! event of CloudEvents 1.0, as `Outgoing::envelope` writes it, and what
//! its consumer said is done with it:
//!
//! - **Done**: the message is acknowledged.
//! - **Tried again after a wait**: it is retried with that wait as its
//!   delay, in whole seconds, rounded up. A wait longer than twelve hours,
//!   the longest Workers Queues hold a message back, sets it aside.
//! - **Set aside**: its letter, as `DeadLetter::envelope` writes it, with
//!   the reason it was set aside, is sent to the dead-letter queue the
//!   Worker names with `Worker::dead_letters`, and the message is then
//!   acknowledged. It is the message's own event, with why among its
//!   extensions, so moved back to its queue it is tried again. Where the Worker names none, each message set aside is
//!   retried instead, so that it is not lost; where one letter cannot be
//!   sent, as one too large for a message, or a batch of letters is not,
//!   only those letters' messages are.
//!
//! Each message is settled, and each letter sent, even where the runtime
//! throws at one: what was decided of the others stands. The batch throws
//! the first error once all are settled.
//!
//! A message whose body is no event is set aside at once, as no try
//! would read it. A batch of a queue the application consumes none of is
//! retried whole, until the version that consumes it takes it.
//!
//! The queue's own configuration tries a message at least as often as the
//! application's queue does, so that its last try is the application's to
//! decide. A message may be delivered twice; `Worker::once` has each
//! done once by the marks of `lunarlight-queue`'s `Once`.
//!
//! A Worker with no Workers Queues keeps its queue itself, in a table of D1 as
//! `lunarlight-queue`'s `SqlQueue` or in a key-value store as its `KvQueue`,
//! and names it with `Worker::polling`: each firing of the cron trigger polls
//! it once the jobs ran, so a message waits for the next firing.
//!
//! # Workflows
//!
//! An application keeps its workflows with `lunarlight-moth-workflow`'s
//! `AppWorkflows::keep_workflows`, and starts an instance through
//! `Env::workflows`.
//!
//! The Workflow's class is `Flow` of [`ENTRY`], which runs every workflow
//! of the application, so a Worker binds one Workflow for them all. An
//! instance is known there by its workflow's name and its id joined by
//! `_`, and its input, a character for each byte, names its workflow.
//!
//! Each try of a step is a `step.do` of the platform's, which records its
//! value as text, and each wait, between two tries or the workflow's own,
//! a `step.sleep`. The platform tries no step again itself: its tries and
//! the waits between them are the workflow's, as on every host.
//!
//! A try's key carries the instant the platform made the instance at, the
//! same on every run of it, so an instance made again under its id keys its
//! work afresh.
//!
//! A run that stops, its workflow's own failure or a step that failed for
//! good, throws, and the platform ends the instance as errored, with what
//! it threw; an instance's status reads it back.
//!
//! A `step.do` or a `step.sleep` that throws stops the run, which throws
//! again what the platform threw. So the platform deals with its own error
//! as it deals with any, as a run over a store leaves a store that did not
//! answer to the run after it.
//!
//! Steps a body asks for at once each wait by themselves in the platform, so no
//! step stops another: a branch goes on as its own wait is over, and a body is
//! handed no stop of a step that sleeps or cannot be read. Over a store it is,
//! once every branch waits. A body that hands each stop on does the same on
//! both.
//!
//! A step that fails, or a `step.do` that throws, is handed to the body once
//! the `step.do`s under way beside it are recorded, as over a store. No
//! `step.sleep` is waited for: a body that returns lets go of its sleeping
//! branches.
//!
//! A step's work is done at least once, as on every host: an isolate that
//! stops after the work and before the platform recorded it leaves the
//! work to the next run.
//!
//! An instance outlives the version of the Worker that started it, and
//! Cloudflare does not document which version runs it while one is rolled out.
//! So an input and a step's value are read by later code, and may be by
//! earlier: `lunarlight-workflow` says how each changes.
//!
//! What a run cannot read it waits for, and so does an instance of a workflow
//! the Worker has not. Each wait is a `step.sleep`, from a minute to six hours,
//! and no pass is the last: the instance does not fail while a version that
//! reads it may be live.
//!
//! Cloudflare says that an instance may hibernate in a sleep, and that `run` is
//! then called again as it wakes. It promises neither. A run that stays in
//! memory is of the version it began with however often it waits, and it goes
//! on waiting. workerd as Miniflare runs it keeps a run of three seconds' sleep
//! in memory.
//!
//! The platform's own retry of a step is not used for it, as it calls the same
//! version's work again. At each pass a line on the console names the instance,
//! written in a `step.do`, so once. That is a step in the platform's count of
//! them, four a day in the end: the 1,024 a free account's instance may have
//! last some eight months, and the 10,000 of a paid one years.
//!
//! The waits start from the first again where a run comes back more than an hour
//! after its last wait was over, as another version went on with the instance
//! in between.
//!
//! An instance ended as errored, by its workflow or a step that failed for
//! good, is not started again under its id here. The platform's `restart`
//! starts one again from a step it is given. It keeps what the steps before it
//! recorded, and does that step and each after it again.
//!
//! # Connections held in the isolate
//!
//! A route of `App::events` or `App::socket` is held by the isolate that
//! answered it, for as long as the runtime keeps the request, so a
//! `Worker` takes an `App<C, Held>` as it takes an `App<C>`.
//!
//! A stream of events is the readable end of a `TransformStream` whose
//! writer is fed each piece the stream writes, paced by `WorkersTimer`. A
//! write waits until the client took the one before, so a client that reads
//! slowly holds its publishers back.
//!
//! A socket is answered `101` with the client's end of a `WebSocketPair`,
//! and its work is run on the server's end, held as
//! `lunarlight-egress-workers` holds a socket it opened. Its messages wait
//! in an inbox of the route's most bytes in all, which closes the socket
//! `1009` where more than that waits for the work.
//!
//! The runtime writes the handshake's own headers, and every other header
//! of the application's `101` is answered.
//!
//! # Connections held in a Durable Object
//!
//! A WebSocket, or a stream of events, that outlives one request is held
//! in a Durable Object. A request that `Worker::forward` names an object
//! for is sent on to that object of the Worker's class `Held`, and there
//! the application's `Connections` say what it opens:
//!
//! - a WebSocket the object holds through the runtime's hibernation API,
//!   with tags it is found by again;
//! - a stream of events the object holds open with its tags;
//! - or the application's answer, as any request has.
//!
//! A message a socket sends, and its close, are handed to the connections
//! with the `Object` that holds them, which finds the sockets and the
//! streams of a tag.
//!
//! A stream is written as it is in the isolate: the object's request is
//! answered by the application's route of `App::events`, through its
//! router. The object keeps a `Publisher` of the `Events` it answers,
//! which `Object::streams` hands back, so the room's events are published
//! as any handler publishes its own.
//!
//! The stream stays open while the object keeps it, until its client goes
//! or `Object::let_go` lets go of it, and is written as the isolate writes
//! one, paced by `WorkersTimer`.
//!
//! A socket is opened past the application's router, so the object holds
//! its request to the application's guards first, through `App::admit`:
//! one sent elsewhere, or one opened from a page of another site, is
//! answered with its refusal, and the rate limits are asked.
//!
//! The admissions `Connections::wiring` names then put who opened it beside
//! it, as a bearer token or a session says, and `Connections::admits` says
//! whether it may open the socket: one it refuses is answered through the
//! application's pipeline, by `App::refuse`. The `101` carries the headers
//! the guards answer with, its id and what its CORS says.
//!
//! A stream, routed, passes the guards and the admissions as any request
//! does, and is asked `Connections::admits` before its handler runs,
//! through `App::answer_admitting`, so a room is held alike over a socket
//! and a stream.
//!
//! The class's `transaction` answers the SQL of `Env::object_sql`, so a
//! Worker reaches the object's database through it.
//!
//! # Calls to an object, and its alarm
//!
//! A Worker asks an object of its class `Held` to do something with a typed
//! call: an implementation of `Calls` names what is asked, what it is
//! answered and what the object does. `Env::calls` is the Worker's end and
//! `Worker::calls` the object's, so both are held to the one type. A call and
//! its reply cross as JSON, as a queue's messages do. One is made once, and
//! `Uncalled` says on which side it stopped.
//!
//! While Cloudflare rolls a Worker out, a Worker and an object of two versions
//! call each other: `Calls` says how a call, a reply and a failure change so
//! that each side reads the other's.
//!
//! An object has one alarm, which `Object::wake_after` sets or moves,
//! `Object::wakes_at` reads and `Object::wake_never` clears. It fires at its
//! instant or later, in an object that may have been let go of since, and its
//! work is `Worker::alarm`'s, done at least once.
//!
//! Work that fails is done again as its `Failure` says: by the platform, two
//! seconds later and then twice as long each time, six times at most; after
//! the wait the failure names, by an alarm the host sets; or never. After the
//! platform's last retry the object has no alarm, and a line on the console
//! says so.
//!
//! A frame, a stream's chunk and a request's body are the application's,
//! and may hold a credential, so nothing here prints one: a socket's
//! message shows its length alone, and the host's own lines name none.
//!
//! # A bot's session in an object
//!
//! The `gateway` feature, off by default, is `DiscordGateway`: a Discord
//! bot's session held by an object of its class `Held`, as the work of its
//! alarm. Each time the alarm fires it is set again for `GATEWAY_EVERY`, a
//! minute unless told otherwise, before anything else.
//!
//! Whether an object with only an outbound socket stays in memory is the
//! platform's to decide, so the alarm works either way. Where the object
//! holds a serving that runs, it does nothing more. Where it holds none, it
//! begins one from the place kept in the object's storage, or afresh, and
//! Discord replays what it dispatched since.
//!
//! Each place a handled dispatch moves the session on to is kept, and a
//! serving whose driver has not waited for a minute past its last wait is
//! taken as cut off. The application sets the first alarm; clearing it
//! stops the session being taken up again.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod alarm;
pub mod analytics;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod application;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod called;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod connections;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod console;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod dataset;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod entry;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod env;
#[cfg(all(
    feature = "gateway",
    any(test, all(target_family = "wasm", target_os = "unknown"))
))]
mod gateway;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod host;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod incoming;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod instance;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod jobs;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod objects;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod passes;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod plan;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod polling;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod sender;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod settle;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod timer;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod unserved;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod workflows;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::alarm::{ALARM_RETRIES, Unset, Woken};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::called::Uncalled;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::connections::{Connections, Handled, Object, Opened, Said, Socket, Unsent};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::dataset::{Analytics, Written};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::env::{Env, Unbound, http, sockets};
#[cfg(all(feature = "gateway", target_family = "wasm", target_os = "unknown"))]
pub use crate::gateway::{DiscordGateway, GATEWAY_EVERY};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::host::Worker;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::objects::{Alarm, Calls, Objects, Working};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::sender::WorkersQueues;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::timer::WorkersTimer;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use crate::workflows::WorkersWorkflows;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use lunarlight_files_r2 as files_r2;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use lunarlight_moth_fetch_handler::Console;
pub use lunarlight_moth_fetch_handler::Told;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use lunarlight_store_d1 as d1;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use lunarlight_store_durable_object as durable_object;

/// The Worker's main module: the class of its Durable Object, the class of
/// its Workflow and the handlers the runtime calls, each handing its event
/// to the application.
///
/// It imports the application's glue as `wasm-bindgen --target web
/// --out-name app` writes it, `./app.js` and `./app_bg.wasm`, so it is
/// written beside them. The class is a `DurableObject` of
/// `cloudflare:workers`, so that a Worker can call its `transaction`, and
/// `Flow` is a `WorkflowEntrypoint` of it, as a Workflow's class must be.
pub const ENTRY: &str = include_str!("../worker.js");

/// What [`serve!`] writes into the application's crate names, and nothing
/// an application calls itself.
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
#[doc(hidden)]
pub mod __private {
    pub use crate::entry::{Held, fetch, queue, scheduled, workflow};
    pub use worker::{web_sys, worker_sys};
    pub use {js_sys, wasm_bindgen, wasm_bindgen_futures};
}

/// Serves the application that `build` makes: writes into the calling
/// crate the functions and the class that [`ENTRY`] hands the runtime's
/// events to.
///
/// `build` is a function of the Worker's `Env` that answers a `Worker`,
/// or an error, which is not looked at: its words may quote whatever a
/// binding answered. It is a function that answers at once or an `async`
/// one, which may ask before it answers, as
/// `lunarlight_moth_fetch_handler::Build` says. It is called by the first
/// event an isolate takes, and again by the next where it failed.
///
/// It is written once in a `cdylib` crate, and writes nothing anywhere but
/// on `wasm32-unknown-unknown`.
///
/// ```ignore
/// fn build(env: &Env) -> Result<Worker<Context>, Box<dyn Error>> {
///     // The application, as the crate documentation shows.
/// }
///
/// lunarlight_moth_workers::serve!(build);
/// ```
#[macro_export]
macro_rules! serve {
    ($build:expr) => {
        /// The Worker's `fetch`: a request, answered by the application or
        /// sent on to the Durable Object that holds its connection.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = workerFetch,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_workers_fetch(
            request: $crate::__private::web_sys::Request,
            env: $crate::__private::wasm_bindgen::JsValue,
            ctx: $crate::__private::worker_sys::Context,
        ) -> ::core::result::Result<
            $crate::__private::web_sys::Response,
            $crate::__private::wasm_bindgen::JsValue,
        > {
            $crate::__private::fetch($build, &request, env, &ctx).await
        }

        /// The Worker's `scheduled`: the application's jobs that fell due.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = workerScheduled,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_workers_scheduled(
            event: $crate::__private::worker_sys::ScheduledEvent,
            env: $crate::__private::wasm_bindgen::JsValue,
            ctx: $crate::__private::worker_sys::Context,
        ) -> ::core::result::Result<(), $crate::__private::wasm_bindgen::JsValue> {
            $crate::__private::scheduled($build, &event, env, &ctx).await
        }

        /// The Worker's `queue`: a batch, each message handed to the
        /// consumer of its queue.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = workerQueue,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_workers_queue(
            batch: $crate::__private::worker_sys::MessageBatch,
            env: $crate::__private::wasm_bindgen::JsValue,
            ctx: $crate::__private::worker_sys::Context,
        ) -> ::core::result::Result<(), $crate::__private::wasm_bindgen::JsValue> {
            $crate::__private::queue($build, &batch, env, &ctx).await
        }

        /// A run of an instance of the application's workflows, which
        /// `worker.js` calls from its class `Flow`.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                    js_name = workerWorkflow,
                                    wasm_bindgen = $crate::__private::wasm_bindgen,
                                    wasm_bindgen_futures = $crate::__private::wasm_bindgen_futures
                                )]
        pub async fn __lunarlight_moth_workers_workflow(
            event: $crate::__private::wasm_bindgen::JsValue,
            step: $crate::__private::wasm_bindgen::JsValue,
            env: $crate::__private::wasm_bindgen::JsValue,
        ) -> ::core::result::Result<
            $crate::__private::wasm_bindgen::JsValue,
            $crate::__private::wasm_bindgen::JsValue,
        > {
            $crate::__private::workflow($build, event, step, env).await
        }

        /// The object `Held` is, of `state` in the Worker of `env`, made
        /// here, where the application's build is named as the caller
        /// names it.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        fn __lunarlight_moth_workers_held(
            state: $crate::__private::worker_sys::DurableObjectState,
            env: $crate::__private::wasm_bindgen::JsValue,
        ) -> $crate::__private::Held {
            $crate::__private::Held::new(state, env, $build)
        }

        // wasm-bindgen's derive of an exported struct names `wasm_bindgen`
        // as it is, whatever path it is given, so the object is in a module
        // of its own that brings that name in, where no name of the caller's
        // is in the way.
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        #[doc(hidden)]
        mod __lunarlight_moth_workers_held {
            use $crate::__private::wasm_bindgen;

            /// The Durable Object that holds the application's connections,
            /// which `worker.js` calls from its class `Held`.
            #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                        js_name = Held,
                                        wasm_bindgen = $crate::__private::wasm_bindgen
                                    )]
            pub struct __LunarlightMothWorkersHeld {
                held: $crate::__private::Held,
            }

            #[$crate::__private::wasm_bindgen::prelude::wasm_bindgen(
                                        js_class = Held,
                                        wasm_bindgen = $crate::__private::wasm_bindgen
                                    )]
            impl __LunarlightMothWorkersHeld {
                /// The object of `state`, in the Worker of `env`.
                #[wasm_bindgen(constructor)]
                pub fn new(
                    state: $crate::__private::worker_sys::DurableObjectState,
                    env: $crate::__private::wasm_bindgen::JsValue,
                ) -> Self {
                    Self {
                        held: super::__lunarlight_moth_workers_held(state, env),
                    }
                }

                /// A request sent on to the object.
                pub fn fetch(
                    &self,
                    request: $crate::__private::web_sys::Request,
                ) -> $crate::__private::js_sys::Promise {
                    self.held.fetch(request)
                }

                /// A message a socket the object holds sent.
                pub fn message(
                    &self,
                    socket: $crate::__private::web_sys::WebSocket,
                    said: $crate::__private::wasm_bindgen::JsValue,
                ) -> $crate::__private::js_sys::Promise {
                    self.held.message(socket, said)
                }

                /// A socket the object holds, closed by its client.
                pub fn close(
                    &self,
                    socket: $crate::__private::web_sys::WebSocket,
                    code: u16,
                    reason: ::std::string::String,
                ) -> $crate::__private::js_sys::Promise {
                    self.held.close(socket, code, reason)
                }

                /// A socket the object holds, broken off.
                pub fn error(
                    &self,
                    socket: $crate::__private::web_sys::WebSocket,
                    error: $crate::__private::wasm_bindgen::JsValue,
                ) -> $crate::__private::js_sys::Promise {
                    self.held.error(socket, error)
                }

                /// A call a Worker made to the object.
                pub fn called(
                    &self,
                    asked: ::std::string::String,
                ) -> $crate::__private::js_sys::Promise {
                    self.held.called(asked)
                }

                /// The object's alarm, fired.
                pub fn alarm(
                    &self,
                    info: $crate::__private::wasm_bindgen::JsValue,
                ) -> $crate::__private::js_sys::Promise {
                    self.held.alarm(info)
                }

                /// A transaction a Worker sent the object's database.
                pub fn transaction(
                    &self,
                    asked: $crate::__private::wasm_bindgen::JsValue,
                ) -> ::core::result::Result<
                    $crate::__private::wasm_bindgen::JsValue,
                    $crate::__private::wasm_bindgen::JsValue,
                > {
                    self.held.transaction(&asked)
                }
            }
        }
    };
}
