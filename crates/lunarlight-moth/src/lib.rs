//! Moth's core: the router, an application's context and its extractors,
//! the pipeline, and the entry points an application is declared with.
//!
//! Moth is a framework built over Lunarlight's components, for whoever wants
//! one; none of the components names it.
//!
//! An application declares its routes, jobs, queues, webhooks, commands,
//! ports and config once. A host crate runs it natively, on Cloudflare
//! Workers, on Spin, on Fastly Compute or on AWS Lambda. What each host does
//! differently is its host crate's to know, and the application names none
//! of it.
//!
//! The core keeps the components' rules, so that it runs wherever they do:
//! it builds for `wasm32-unknown-unknown` and `wasm32-wasip2`, reaches no
//! runtime, and a handler returns `impl Future + Send`, as a component's
//! port does.
//!
//! The outside crates its row in the architecture table lists are `http`,
//! whose types the router routes over, and `serde` and `serde_json`, through
//! which a JSON body is read into a type of the application's and an answer
//! written from one.
//!
//! # An application
//!
//! An application is its context, the ports and the config its handlers
//! use, and its routes. [`App::new`] takes the context, and each route is a
//! method, a path template of `lunarlight-http`'s, and a handler: an
//! `async fn` whose arguments are each taken from the request or the
//! context. A host hands the application each request it receives, as the
//! `http` crate holds one, and sends the response it answers with.
//!
//! ```
//! use std::sync::Arc;
//! use std::task::Poll;
//!
//! use lunarlight_moth::{App, Holds, Param, Parameter, Part, Refusal};
//!
//! /// Where the application keeps its notes: a port a host gives it.
//! #[derive(Clone)]
//! struct Notes(Arc<Vec<String>>);
//!
//! /// The application's context.
//! struct Context {
//!     notes: Notes,
//! }
//!
//! impl Holds<Notes> for Context {
//!     fn part(&self) -> Notes {
//!         self.notes.clone()
//!     }
//! }
//!
//! /// The note a path names.
//! struct NoteId;
//!
//! impl Parameter for NoteId {
//!     const NAME: &str = "id";
//!     type Value = usize;
//! }
//!
//! async fn show(
//!     Param(id): Param<NoteId>,
//!     Part(notes): Part<Notes>,
//! ) -> Result<String, Refusal> {
//!     notes.0.get(id).cloned().ok_or(Refusal::NotFound)
//! }
//!
//! let notes = Notes(Arc::new(vec!["Buy milk".to_owned()]));
//! let app = App::new(Context { notes }).get("/notes/{id}", show)?;
//!
//! let request = http::Request::get("https://notes.example/notes/0").body(Vec::<u8>::new())?;
//! let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
//!     return Err("a handler that answers at once answers when it is first polled".into());
//! };
//! assert_eq!(response.status(), 200);
//! assert_eq!(response.body(), b"Buy milk");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What is here
//!
//! - [`App`]: an application's context and its routes, built with
//!   [`App::new`], [`App::route`] and a builder for each method, and the
//!   answer to each request a host hands it, [`App::answer`].
//! - The router: routes over the `http` crate's method and path, each a
//!   template of `lunarlight-http`'s, found in steps that the table bounds
//!   whatever the path. Text is tried before a parameter, and a route that
//!   does not answer the method gives way to the next that does; a `HEAD`
//!   is answered by its `GET`.
//! - [`Handler`]: every `async fn` and closure whose arguments are
//!   extractors, up to eight, and whose future can be sent.
//! - [`Extract`], and the extractors: a [`Part`] of the context, which the
//!   context [`Holds`], the context whole as an `Arc`, a [`Param`] of the
//!   path, by the [`Parameter`] that names it, or each of the [`Path`]'s
//!   values, the [`Query`] read as a form, the [`Body`] as bytes, as
//!   [`Text`] or as a [`Json`] document of a type of the application's,
//!   and the request's method, target, version and headers, or the whole
//!   of it, as the `http` crate holds them, or its headers as
//!   `lunarlight-http`'s received.
//! - [`Extract::wiring`]: what an extractor says something else has to give
//!   it, a [`Wiring`] of each [`Need`], as [Wiring](#wiring) says.
//! - [`BodyStream`] and [`AnswerStream`]: a request's body read, and an answer
//!   written, piece by piece, as [Large bodies](#large-bodies) says.
//! - [`Answer`]: what a handler returns, a text, bytes, a [`Json`]
//!   document, a status, a response, a [`Refusal`], a
//!   `lunarlight_problem::Problem`, or a `Result` of them.
//! - A page's forms and files: a [`Form`] of fields read as a type of the
//!   application's, a [`Multipart`] form of parts, each a field or a file,
//!   a [`Redirect`] to a path of the application's own or to an origin its
//!   [`Destinations`] list, and a [`File`] answered with its type, its name
//!   and its version, which answers what a request asks of it, held as a
//!   [`FileAsked`]: one range, or only a version the client does not hold.
//! - [`Cached`]: an answer that says how long it is kept, by whom, which
//!   version it is and what it varies by, as `lunarlight-http` writes each,
//!   and that answers the `Conditions` of its request with a `304` or a
//!   `412`; and [`precondition`], which holds a change to the version it is
//!   for.
//! - [`Compression`]: which answers are packed with gzip, and which are left
//!   as they are because their length would tell a secret; and [`Packed`], an
//!   answer whose handler says it holds none, or is never to be packed.
//! - [`Refusal`]: each way a request is answered in its handler's place,
//!   or refused by it, its own kind with its own status, and
//!   [`RouteError`], each way a route is not added. A feature crate's
//!   refusal is a [`FeatureRefusal`], of a kind and a status of its own,
//!   which the pipeline answers, logs and explains as the core's.
//! - The pipeline every request passes through, each [`Stage`] on until
//!   the application takes it out by name: problems, request ids, logs, a
//!   body limit, security headers and compression, set with [`Limits`],
//!   [`RequestIds`], a [`Log`], [`App::security_headers`] and
//!   [`App::compression`].
//! - `lunarlight-http`'s `Nonce`, which a page's handler takes as an
//!   argument to mark its own scripts with. An application that has no
//!   source to draw it from does not start, and one whose source fails
//!   refuses the page as [`NonceUndrawn`].
//! - [`Readers`]: what finds the language of whoever reads an answer, so
//!   that each refusal and each problem is told in it, by
//!   [`App::readers`]; without one, in English.
//! - [`App::events`] and [`App::socket`]: a route that holds its connection
//!   open past its answer, a stream of server-sent events or a WebSocket,
//!   which its host carries on, as [Connections](#connections) says.
//!   [`App::streamed`] is a route of any method that may answer so, and
//!   [`App::mounted`] one wired to more than its handler takes, both for a
//!   feature crate that hands a request on to handlers of its own.
//! - [`App::starting`]: the steps an application runs once before it
//!   serves, and [`StartError`], why it did not start.
//! - [`App::webhook`]: a route whose request a [`Webhook`] verifies by
//!   `lunarlight-webhook`'s scheme before its handler runs, which takes
//!   what was proven as a `lunarlight_webhook::Verified`, with a replay
//!   refused through `Verified::once` where the hook remembers what it
//!   verified.
//! - [`App::schedule`]: a job that runs at each instant of a cron schedule or
//!   an interval of `lunarlight-schedule`'s, which a host reads with
//!   [`App::jobs`], maps to a trigger of its own, and runs with
//!   [`App::fire`]; [`App::due`] and [`App::next_due`] say which is due
//!   when, and [`JobError`] why a job was not added or did not run. An
//!   answer that leaves a job to be run later carries a [`Wake`], its name
//!   and its instant, which the host takes off and fires.
//! - [`App::schedule_at`]: a job that runs at the moment the application
//!   names each time its host looks, such as the earliest of what it holds
//!   back; a host lists them with [`App::moments`], asks each with
//!   [`App::moment`] or [`App::moments_due`], and runs it with
//!   [`App::fire`]; one that keeps a timer of its own looks as
//!   [`next_look`] says.
//! - [`Feature`]: what a feature crate adds to an application, a typed part
//!   of it that the crate's own extension trait keeps with [`App::keep`]
//!   and reads with [`App::feature`]; and [`Runs`], what a host runs of the
//!   parts and the jobs, which it says as it starts the application. One
//!   that keeps work its host leaves undone does not start:
//!   [`StartError::Unrun`] names it.
//! - [`App::watch`]: a [`Watch`] told of each request and each job as it
//!   begins, which follows it with a [`Watching`] told how it [`Ended`]:
//!   how a feature crate traces or counts them, which the core knows
//!   nothing of.
//! - [`App::admitting`]: an [`Admission`], which puts beside a request who
//!   sent it, before the handler runs, for the extractors of a feature
//!   crate, such as `lunarlight-moth-auth`'s, to read: whatever waits for a
//!   store or a verifier, which an extractor does not. It is run only for a
//!   request that something reads it of, so one to a route anyone may reach
//!   costs neither. The answer to whoever it says it let in, with
//!   [`mark_admitted`], is kept by no cache unless the handler says so.
//! - [`App::admitting_first`]: an extractor taken of each request before a
//!   route is looked for, so that a stranger is told the same of a path that
//!   is there and of one that is not. It is off unless an application chooses
//!   it, as its store or verifier is then asked for every stray request.
//! - [`App::before`]: a [`Before`], middleware of the application's own,
//!   asked of each request its route answers once every guard and each
//!   admission let it past, which may answer in the handler's place. One
//!   that reads who sent it says so by [`Before::wiring`].
//!   [`before_fn`] makes one of a function.
//! - [`App::group`]: routes that share a [`Group`]'s prefix, guards, rate
//!   limits and middleware, each a route of the one flat table under its
//!   whole template; and what their answers carry, security headers of
//!   their own, and that they are going, with [`Group::retired`].
//! - [`App::fallback`]: the handler of each path no route matches, behind
//!   the guards, the limits, the admissions and the middleware a route is
//!   behind.
//! - [`App::after`]: an [`After`]'s work, done once the application has
//!   answered, which its host asks for with [`App::afterwards`] where it
//!   can do work that answers no one, [`Then`] saying whether it goes on
//!   once that is done: what a watch kept, sent on.
//! - [`App::later`]: the work a handler leaves through a [`Leave`] to be
//!   done once its answer is written, held to a [`Later`]'s bound, a
//!   request past it answered `503` as [`Busy`]; each piece cut at its
//!   deadline, and named by [`App::undone`] where its host stops first.
//! - [`App::liveness`], [`App::readiness`] and [`App::doctor`]: whether
//!   the application is up, whether it is ready, as the checks of a
//!   [`Health`] say, and `lunarlight-doctor`'s report of every check, past
//!   a guard the application chooses, as [Health](#health) says.
//! - [`Audit`]: who did what to what, and when, kept in the store every
//!   instance shares, as [The audit log](#the-audit-log) says.
//! - [`App::answer_from`]: what a host hands each request over with, its
//!   head and its body as a [`HostBody`](handover::HostBody): the body read
//!   whole or piece by piece, as the application reads it, once for every
//!   host, and the answer beside why a body was not read, a
//!   [`Handed`](handover::Handed).
//! - [`App::answer_unread`]: the answer to a request whose body its host
//!   could not read whole, late or broken off as an [`Unread`] says: a
//!   refusal as any other, behind the guards, which no handler sees.
//! - [`Unserved`]: why a host answers a request in its application's
//!   place, which every host answers alike, with its status alone.
//! - [`run`]: a future run to its answer on a host with no executor, and
//!   [`Stalled`] where it waits for what nothing there wakes.
//! - [`TestHost`]: a host in the test's own process, which runs an
//!   application as every host runs it, over the ports its context was
//!   built with, such as `lunarlight-testkit`'s fakes and a
//!   `lunarlight-cassette` replay; and, with the `limit`, `idempotency` and
//!   `compression` features, [`conformance`], the one application every
//!   host is held to by the shared suite of `vectors/moth/hosts/`, in that
//!   host and in each real one.
//! - [`TestRequest`]: a request a test writes part by part, its query, its
//!   headers, a body of JSON, of a form's fields or of a form's parts, and
//!   the [`Actor`] it is made as; and [`TestAnswer`], whose checks each say
//!   what was expected and show the answer where it is another, as an
//!   [`Unmet`].
//!
//! With the `problem` feature, on by default, a [`Refusal`], a
//! [`RouteError`], a [`CorsError`], a [`StartError`], a [`JobError`] and an
//! [`AuditError`] each explain themselves as a
//! `lunarlight_problem::Problem`, and a handler answers with one of the
//! application's own.
//!
//! The other parts are features too, each on by default, for an application
//! that takes none to leave out:
//!
//! | Feature | What it carries |
//! |---|---|
//! | `webhook` | inbound webhooks |
//! | `health` | the health routes |
//! | `schedule` | jobs |
//! | `idempotency` | a request sent again, carried out once |
//! | `limit` | rate limits |
//! | `caching` | answers that are kept, and conditions |
//! | `compression` | answers packed with gzip |
//! | `audit` | the audit log |
//! | `sse` | streams of events |
//! | `socket` | sockets |
//!
//! # The pipeline
//!
//! Every request passes through the same stages, each on unless the
//! application takes it out with [`App::without`]:
//!
//! - [`Stage::Problems`]: a refusal is answered as an RFC 9457 problem
//!   document, of the type `about:blank` unless the application names a
//!   code for it with [`App::codes`], and a handler's problem as its own.
//!   Without it, each is its status alone. A refusal [`App::refusals`]
//!   writes is answered as the application writes it, either way, with the
//!   headers a client needs put in it.
//! - [`Stage::RequestIds`]: each request has a [`RequestId`], the one it
//!   arrives with where it is a short token and drawn otherwise, answered
//!   in a header and written in each line it logs.
//! - [`Stage::Logs`]: each request and its answer is a [`Line`], and so is
//!   each refusal and problem, and each line a handler writes through its
//!   [`Logger`], with typed fields beside its text and the span it was
//!   written in, as [Logs](#logs) says; every one passes through a `lunarlight_redact::Redactor`
//!   before the application's [`Log`] sees it, and where no redactor could
//!   be built, a line that says so is written in its place. A host's own
//!   lines pass through the same, with [`App::host_line`], or through a
//!   redactor of its own with [`host_line`] where it holds no application.
//! - [`Stage::BodyLimit`]: a body longer than [`Limits::most_body`], or
//!   announced so, is refused `413` before it is routed. A host reads a
//!   body through [`App::taken`], a [`Taken`] that reads no more of it
//!   than the application needs to refuse it.
//! - [`Stage::SecurityHeaders`]: each answer carries `lunarlight-http`'s
//!   `SecurityHeaders`, as strict as a page that is all its own can be held
//!   until [`App::security_headers`] or [`Group::security_headers`] says
//!   otherwise: a policy of what a page loads, that its type is believed,
//!   that it is framed by no page and tells no other its address, and,
//!   where the application or a proxy it trusts says it is served over
//!   TLS, that it is asked for over TLS alone. A page whose handler takes
//!   a `Nonce` writes it on its own scripts, and no cache keeps the page.
//! - [`Stage::Compression`]: an answer that gains by it is packed with gzip
//!   for a client whose `Accept-Encoding` takes it, but for one that may hold
//!   a secret beside what a client sent, as [`Compression`] says. A host
//!   whose platform packs takes the stage out, with [`Runs::packs`].
//!
//! # A panic
//!
//! A handler that panics, or an admission, a middleware or a limit before
//! it, breaks its own request alone. The request is answered `500`, as a
//! refusal of the kind `panicked` with the request's id, its headers and
//! nothing of what the panic said; and what it said is a line of the log
//! under that id, every credential withheld.
//!
//! That is so where the process unwinds, as a native build and Lambda's
//! do. A WebAssembly build ends its instance on a panic, and so does a
//! native one built with `panic = "abort"`: nothing of the application is
//! left to answer, and the platform answers in its place. Each host says
//! what its platform does.
//!
//! The standard library writes a panic to the standard error before anything
//! catches it, as it is. So each host sets a hook that writes it through the
//! application's redactor in its place, with [`App::note_panics`], or with
//! [`note_panics`] before there is an application; one that sets its own is
//! [`App::keeping_panic_hook`].
//!
//! # Logs
//!
//! A line is a text for a person and [`field`]s for a machine, by
//! OpenTelemetry's model of a log record. `logger.info("sent")` writes one
//! of no field; [`Logger::with`] adds them, for one line or for all that
//! follow it.
//!
//! - **What a field is.** A text, a whole number, a double, a bool, or a
//!   list of one of these, under a name written as OpenTelemetry's semantic
//!   conventions write one. Each passes through the redactor by its name
//!   and its value; one whose name is no field's, one past
//!   [`MOST_LOG_FIELDS`] and what is longer than [`MOST_LOG_TEXT`] is left
//!   out or cut, and the line says so.
//! - **What Moth says itself.** A request's line says its
//!   `http.request.method`, its `http.route`, its
//!   `http.response.status_code`, the `error.type` of a fault, and how long
//!   it took, `moth.request.duration` in seconds, where the application has
//!   an [`App::clock`]; a job's its `moth.job.name`, and one that failed its
//!   `exception.message`, which [`exception`] makes of any error.
//! - **Where it goes.** To each sink the application hands [`App::log`]:
//!   [`LogLines`] writes one in a [`LogForm`], as text or as JSON lines, to
//!   any output, each host's crate has a sink for what its platform reads
//!   best, and `lunarlight-moth-otel` sends lines over OTLP. A sink never
//!   holds a request up: one that is slow or down loses lines, and says how
//!   many.
//!
//! # Wiring
//!
//! An application writes each of its wires, and one it left out is found
//! before it serves.
//!
//! - What a handler takes of the context, a [`Part`], the compiler checks:
//!   where the context does not hold it, the application does not build.
//! - What it takes of the request that something else has to put there, a
//!   session, a verified delivery, a stream to answer with or a parameter
//!   of the path, [`App::start`] checks. Each extractor says it in its
//!   [`Extract::wiring`], a [`Need`] met by the type that gives it: an
//!   admission, middleware of the application or of the route's group, or
//!   the way the route was added.
//! - A page's nonce is drawn from the source of random bytes that
//!   every host gives the application, which its start asks for too.
//!
//! Where nothing meets one, the application does not start:
//! [`StartError::Unwired`] names each such route and what it takes, all of
//! them at once, and no start step is run.
//!
//! What an admission finds is found only where a wiring names it: the
//! handler's, middleware's, a group's by [`Group::wired`], or that of the
//! connections a host holds, by [`App::connecting`]. A check that is
//! stricter for whoever is signed in names what it reads with
//! [`Wiring::where_given`].
//!
//! An extractor of an application's own says its wiring as the kit's do.
//! What it makes once for every request, as a schema read, it keeps with
//! its route through [`Wiring::keeping`], and in no state of the process.
//!
//! # Guards
//!
//! Each guard is off until the application declares it, as each needs
//! what only the application knows, and holds a request before any route
//! sees it:
//!
//! - [`App::listening`]: a request is answered only where its `Host` names
//!   where the application listens, as `lunarlight-http`'s `Listening`
//!   says, and its `Origin`, where it has one, its own or one its CORS
//!   lets past: the guard against a name rebound to the application's
//!   address, and against a page of another site.
//! - [`App::cors`]: which pages of other origins a browser lets read the
//!   answers, as a [`Cors`] says, and the preflight a browser asks first,
//!   answered before any route.
//! - [`Group::idempotent`]: [`Idempotent`], a change that is sent again with
//!   its `Idempotency-Key` answered as the first was and carried out once,
//!   each key its caller's own and kept through `lunarlight-store`'s `Once`:
//!   a missing key is `400`, one used for another request `422`, and one still
//!   under way `409`.
//! - [`App::rate_limits`]: [`RateLimits`], token buckets per subject kept
//!   in a store every instance shares, through `lunarlight-store`'s
//!   `Limiter`; a request past one is refused `429` with a
//!   `Retry-After`, and each limit [`Fails`] open or closed where its
//!   store does not answer, as the application says of it. A handler that
//!   finds a request to ask for several things counts the others with
//!   [`Incoming::costing`]. An answer says
//!   what is left of them and when they are whole again, in the
//!   `RateLimit` fields of the IETF draft, unless
//!   [`RateLimits::untold`] leaves them out.
//!
//! A limit holds a client by what the application makes of its request,
//! its [`Peer`] among it: the address it came from, which its host puts
//! beside it. Behind a proxy that address is the proxy's, and
//! [`App::trusting`] names the [`TrustedProxies`] whose word on the client
//! is taken in its place: none unless the application names it, as a
//! client may write the same header.
//!
//! A host that ended a connection's TLS itself puts an [`Encrypted`] beside
//! its requests.
//!
//! A host of an application's own, on a runtime no crate of the kit serves,
//! reads its requests and writes its answers through [`handover`].
//!
//! A host that hands a request to a connection it holds by means of its own,
//! past the router, holds it to the same guards and to the admissions
//! [`App::connecting`] names first, with [`App::admit`], and answers a
//! refusal of its own with [`App::refuse`]; a connection its route answers,
//! such as a stream it holds, is asked the same check with
//! [`App::answer_admitting`].
//!
//! # Connections
//!
//! A route of [`App::events`] answers with a stream of server-sent events,
//! and one of [`App::socket`] upgrades its request to a WebSocket. Each
//! holds its connection open past its answer, which its host carries on
//! once it has sent the answer's head, taking it out of the response with
//! [`Connection::taken`].
//!
//! Every guard holds the request first, as it holds any other: a socket
//! opened from a page of another site is refused by the `Origin` guard
//! before its handler runs.
//!
//! - A handler of [`App::events`] takes an [`EventStream`], with the
//!   `Last-Event-ID` a reconnecting client names, and answers with
//!   [`Events`]: a [`Publisher`] hands them `lunarlight-sse`'s frames,
//!   waiting while its client has [`MOST_WAITING`] unread, and its host
//!   writes them, paced by its timer through [`Events::writing`], with a
//!   comment line each [`HEARTBEAT`] it is quiet.
//! - A handler of [`App::socket`] takes an [`Upgrade`], the handshake read
//!   as RFC 6455 has a server read it, and answers with [`Upgraded`]: the
//!   `101`, and the work its host runs over the socket, which is
//!   `lunarlight-socket`'s `WebSocket` port, reading no message past
//!   [`MOST_MESSAGE`], pinged after [`PING`] of silence where its host
//!   sends pings, and closed with the [`close`] codes.
//!
//! An application with such a route is an `App<C, Held>`; every other is an
//! `App<C>`, which is `App<C, Unheld>`. A host that can hold no connection
//! serves an `App<C>` alone, so an application that holds one does not
//! build for it: it fails as the application is compiled, before it is
//! deployed, and not at its first request.
//!
//! An application whose handler of any other route takes an
//! [`EventStream`] or an [`Upgrade`] does not start, as [Wiring](#wiring)
//! says, so that no `App<C>` answers with a connection.
//!
//! ```
//! use std::sync::mpsc;
//! use std::task::Poll;
//!
//! use lunarlight_moth::{App, Line, Logger, Stage};
//!
//! async fn hello(logger: Logger) -> &'static str {
//!     logger.info("greeted with password: Abc123Def456");
//!     "hello"
//! }
//!
//! let (sent, received) = mpsc::channel();
//! let app = App::new(())
//!     .log(move |line: &Line| {
//!         sent.send(line.to_string()).ok();
//!     })
//!     .without(Stage::BodyLimit)
//!     .get("/hello", hello)?;
//!
//! let request = http::Request::get("/hello").body(Vec::<u8>::new())?;
//! let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
//!     return Err("the handler answers at once".into());
//! };
//! assert_eq!(response.headers().get("x-request-id").ok_or("no id")?, "1");
//! let lines: Vec<String> = received.try_iter().collect();
//! assert!(lines.iter().all(|line| !line.contains("Abc123Def456")));
//! assert_eq!(lines.get(1).map(String::as_str), Some("info 1 GET /hello answered 200"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Large bodies
//!
//! A body is read whole before its handler runs, and an answer is held whole
//! before it is sent, unless the handler takes them otherwise. Then neither
//! is held, and each end waits for the other:
//!
//! - A handler that takes a [`BodyStream`] runs once the request's head is
//!   there, and reads its body a [`piece`](BodyStream::piece) at a time. One
//!   that is too long, late, broken off or not as long as it said is a
//!   [`BodyFault`], which the handler answers with as a refusal.
//! - A handler that takes an [`AnswerStream`] answers with [`Pieces`], which a
//!   [`PieceWriter`] writes while they are sent. An answer whose writer was
//!   not ended breaks off, so that no part is taken for the whole.
//!
//! Each is held to [`StreamBounds`] of size and time, set with
//! [`Limits::reading`] and [`Limits::writing`]. What needs a body whole, such
//! as a [`Json`] document or the fingerprint of an `Idempotency-Key`, is
//! refused beside one as the application starts, and so is either on a host
//! that does not say [`Runs::streams`].
//!
//! # Health
//!
//! Three routes an application mounts at paths of its own, each a `GET`:
//!
//! - [`App::liveness`] answers that the process answers, and asks nothing
//!   else, so an orchestrator restarts a process that hung and not one
//!   whose database is down.
//! - [`App::readiness`] asks the checks a [`Health`] holds for readiness,
//!   its store and the services it reaches, so a balancer sends nothing to
//!   an instance that cannot serve.
//! - [`App::doctor`] answers `lunarlight-doctor`'s report of every check,
//!   to a request a guard of the application's lets past, an extractor such
//!   as a bearer token's: the report names the application's parts, so
//!   there is no form of the route without one.
//!
//! Liveness and readiness answer as the IETF draft "Health Check Response
//! Format for HTTP APIs" has a check answer, [`HEALTH_JSON`] with a
//! `status` of `pass`, `warn` or `fail`, `200` for the first two and `503`
//! for the last. They name no check, as they are open.
//!
//! Each check is a `lunarlight-doctor` `Check`, re-exported as [`doctor`],
//! so one written for a command-line doctor serves the routes as well, and
//! its evidence is written with every credential withheld. No answer of the
//! three is kept by a cache.
//!
//! ```
//! use std::task::Poll;
//!
//! use lunarlight_moth::doctor::{Check, Finding};
//! use lunarlight_moth::{App, Health};
//!
//! /// Whether the store answers: here, always.
//! struct Store;
//!
//! impl Check for Store {
//!     fn id(&self) -> &str {
//!         "store.reachable"
//!     }
//!
//!     fn title(&self) -> &str {
//!         "The store"
//!     }
//!
//!     fn run(&self) -> impl Future<Output = Finding> + Send {
//!         std::future::ready(Finding::ok("The store answers."))
//!     }
//! }
//!
//! let health = Health::new("notes doctor").ready(Store);
//! let app = App::new(())
//!     .liveness("/livez")?
//!     .readiness("/readyz", &health)?;
//!
//! let request = http::Request::get("/readyz").body(Vec::<u8>::new())?;
//! let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
//!     return Err("a check that answers at once answers when it is first polled".into());
//! };
//! assert_eq!(response.status(), 200);
//! assert_eq!(response.headers()["content-type"], "application/health+json");
//! assert_eq!(response.body(), br#"{"status":"pass"}"#);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The audit log
//!
//! [`Audit`] keeps who did what to what, and when, in the application's
//! key-value store, which every instance shares, at the instant the host's
//! clock reads.
//!
//! Each entry is written once, under the log's prefix, its instant as twenty
//! digits of nanoseconds since the Unix epoch and a suffix of random bytes,
//! with the store's check that the key is free. So two instances that write
//! at one instant each keep theirs, and none writes over another's.
//!
//! [`Audit::entries`] reads the log back in the order it was written, and
//! [`Audit::between`] the entries of a stretch of time.
//! [`Audit::forget_before`] deletes what the application need not keep, and
//! passes over a key it does not write, which it counts.
//!
//! An entry's actor, its action and its target are each bounded, by
//! [`MOST_ACTOR`], [`MOST_ACTION`] and [`MOST_TARGET`] bytes. One past its
//! bound, an empty actor or action, or one with a character that would
//! not read as it is, such as a line separator or a bidi override, is
//! refused whole rather than cut, as a log that keeps part of an entry says
//! something else happened.
//!
//! An actor and a target may name a credential, so an [`Entry`] holds each
//! as a `lunarlight_secret::Secret`, which prints as redacted and is read
//! with `expose`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod admission;
mod after;
mod answer;
mod app;
#[cfg(feature = "audit")]
mod audit;
mod before;
#[cfg(feature = "caching")]
mod cached;
mod carried;
#[cfg(all(feature = "compression", feature = "idempotency", feature = "limit"))]
pub mod conformance;
mod cors;
mod document;
#[cfg(feature = "sse")]
mod events;
// Written by the generator, and laid out as it lays a file out.
#[cfg(feature = "problem")]
#[rustfmt::skip]
mod explained;
mod extract;
mod fallback;
mod feature;
mod file;
mod first;
mod form;
mod group;
mod guard;
mod handler;
pub mod handover;
#[cfg(feature = "health")]
mod health;
mod held;
mod hosted;
#[cfg(feature = "idempotency")]
mod idempotency;
mod ids;
mod incoming;
#[cfg(feature = "schedule")]
mod jobs;
mod json;
mod keyed;
mod later;
#[cfg(feature = "limit")]
mod limit;
mod log;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod method;
mod nonce;
#[cfg(feature = "compression")]
mod packed;
mod panics;
mod param;
mod peer;
mod pipe;
mod pipeline;
#[cfg(feature = "problem")]
mod problem;
mod proxies;
mod reader;
mod redirect;
mod refusal;
mod router;
mod run;
mod start;
mod stream;
mod taken;
mod test_host;
#[cfg(test)]
mod testing;
mod unread;
mod unserved;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod titles;
#[cfg(feature = "socket")]
mod upgrade;
mod wake;
mod watch;
#[cfg(feature = "webhook")]
mod webhook;
#[cfg(feature = "problem")]
mod wire;
mod wiring;

pub use admission::{Admission, DynAdmission, mark_admitted};
pub use after::{After, DynAfter, Then};
pub use answer::{Answer, Answered, Response};
pub use app::App;
#[cfg(feature = "audit")]
pub use audit::{Audit, AuditError, Entry, Field, Forgotten, MOST_ACTION, MOST_ACTOR, MOST_TARGET};
pub use before::{Before, BeforeFn, DynBefore, before_fn};
#[cfg(feature = "caching")]
pub use cached::{Cached, OtherVersion, precondition};
pub use cors::{Cors, CorsError, CorsRefused};
#[cfg(feature = "sse")]
pub use events::{
    EventStream, Events, HEARTBEAT, MOST_EVENT, MOST_WAITING, Publisher, Unsent, Writing,
};
pub use extract::{Body, Extract, Holds, Part, Path, Query, Text};
pub use feature::{FeatureRefusal, MemberRefused};
pub use file::{File, FileAsked, FileError, Written};
pub use form::{Form, FormRefused, Multipart, MultipartRefused};
pub use group::Group;
pub use handler::{Answering, Handler};
#[cfg(feature = "health")]
pub use health::{HEALTH_JSON, Health};
#[cfg(not(feature = "socket"))]
pub use held::Accepted;
#[cfg(not(feature = "sse"))]
pub use held::Events;
pub use held::{Connection, Held, Hold, Unheld};
pub use hosted::{Feature, Runs};
#[cfg(feature = "idempotency")]
pub use idempotency::{IdempotencyRefused, Idempotent};
pub use ids::{MOST_ID_BYTES, RequestId, RequestIds};
pub use incoming::Incoming;
#[cfg(feature = "schedule")]
pub use jobs::{Fired, JobError, LOOK_EVERY, next_look};
pub use json::Json;
pub use keyed::Keyed;
pub use later::{Busy, Later, Leave, Place, Undone, Unfinished};
#[cfg(feature = "limit")]
pub use limit::{Fails, RateLimits};
pub use log::{
    Level, Line, Log, LogField, LogForm, LogLines, Logger, MOST_LOG_FIELDS, MOST_LOG_TEXT,
    exception, field, host_line,
};
/// `lunarlight-doctor`, whose checks readiness asks and whose report
/// [`App::doctor`] answers, so that an application writes a check without
/// naming the crate itself.
#[cfg(feature = "health")]
pub use lunarlight_doctor as doctor;
pub use method::method_name;
pub use nonce::NonceUndrawn;
#[cfg(feature = "compression")]
pub use packed::{Compression, Packed};
pub use panics::{Panicked, note_panics};
pub use param::{Param, Parameter};
pub use peer::{Encrypted, Peer};
pub use pipeline::{Limits, Stage};
pub use proxies::{ProxiesError, TrustedProxies};
pub use reader::{Reader, Readers, Told, told};
pub use redirect::{Destinations, Redirect, RedirectError};
pub use refusal::Refusal;
pub use router::RouteError;
pub use run::{Stalled, run};
pub use start::StartError;
pub use stream::read::{BodySource, BodyStream};
pub use stream::write::{AnswerStream, PieceWriter, Pieces, PiecesWriting};
pub use stream::{BodyFault, PolledTimer, StreamBounds};
pub use taken::Taken;
pub use test_host::{Actor, TestAnswer, TestHost, TestRequest, Unasked, Unmet};
pub use unread::Unread;
pub use unserved::Unserved;
#[cfg(feature = "socket")]
pub use upgrade::{Accepted, CLOSING, MOST_MESSAGE, PING, Upgrade, Upgraded, close};
pub use wake::Wake;
pub use watch::{Ended, Watch, Watching};
#[cfg(feature = "webhook")]
pub use webhook::Webhook;
pub use wiring::{Need, Unwired, Wiring};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refusal of the core's into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

/// Every catalog a refusal of the core's is said by, each for
/// `lunarlight_catalog::Catalog::read`: its own [`MESSAGES`], and those of
/// `lunarlight-json` and `lunarlight-http`, whose faults it gives as the
/// reason a body was not read. A refusal whose reason is in no catalog an
/// application has is told in English whole.
pub const CATALOGS: [[(&str, &str); 3]; 3] = [
    MESSAGES,
    lunarlight_json::MESSAGES,
    lunarlight_http::MESSAGES,
];
