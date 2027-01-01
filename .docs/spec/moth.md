# Lunarlight — specification, Moth

<p align="center">
  <img alt="Moth: a pixel-art luna moth flying to the lit tile of Lunarlight's moon, beside the word Moth and the line A Lunarlight framework" src="../brand/moth.svg" width="600">
</p>

Part of [SPEC.md](../../SPEC.md), whose section 2.4 places Moth above the
kit. [ADR-0012](../adr/0012-moth-a-framework-above-the-kit.md) says why it
is shaped this way.

## What Moth is

Moth is an application framework built from Lunarlight's components. An
application is declared once, its routes, jobs, queues, webhooks,
commands, ports and config, and runs on any host Moth serves: a native
process, Cloudflare Workers, Spin, Fastly Compute and AWS Lambda.

What each host does differently, how a request arrives, where a row is kept,
what a queue is, is the host's crate's to know, and the application names
none of it.

The kit under it stays what SPEC 1 says it is: components taken one at a
time, none of which decides how an application is shaped. Moth is the one
place that does decide, and nobody has to take it. No component of the
kit names a crate of Moth.

Moth is written in Rust only. An application in PHP or TypeScript keeps
the framework of its language and takes the kit's components through the
extension, the module and the twins.

What Moth is not:

- Not a container. The application writes every wire, and one it left out
  is [found before it serves](moth-wiring.md), by the compiler or its start.
- Not an ORM. SQL is written by hand, with its parameters typed, and
  its rows read into the application's own structs.
- No procedural macro an application needs. It is plain Rust: builders,
  and declarative macros as the kit's `port!` is one.

## Crates

| Crate | What it holds | May name |
|-------|---------------|----------|
| `moth` | the core: the router, the context and its extractors, the pipeline, the entry points | kit components, and the outside crates its row lists |
| `moth-<feature>` | a part that an application may leave out: `moth-sql`, `moth-queue`, `moth-workflow`, `moth-webhook`, `moth-auth`, `moth-otel`, `moth-contract`, `moth-files`, `moth-spa`, `moth-locale`, `moth-mcp` | `moth`, kit components, `moth-contract` where it is `moth-mcp`, and the outside crates its row lists |
| `moth-testkit` | Moth's test doubles: a session begun for a test; only ever a dev-dependency | `moth`, kit components, `moth-auth` for its tests, and the outside crates its row lists |
| `moth-<runtime>-…` | what the hosts of one runtime share, below them: `moth-wasi-http`, `moth-fetch-handler`, `moth-hyper` | `moth`, the feature crates, kit components, and the outside crates its row lists; no host |
| `moth-<host>` | a host: `moth-tokio`, `moth-fetch`, `moth-workers`, `moth-wasi`, `moth-spin`, `moth-fastly`, `moth-lambda`, `moth-azure` | `moth`, the feature crates whose ports it gives, the kit's adapters for its host, and the outside crates its row lists |
| `moth-cli` | the commands: a tool that drives an application, on the hosts' line | `moth`, the feature crates whose commands it runs, kit components, and the outside crates its row lists |
| `moth-derive` | optional derives of `Named` and `Typed`, each an `impl` written by hand otherwise; no crate names it | kit components, and `proc-macro2`, `quote` and `syn` |

Each crate is published as a component is, as `lunarlight-` and its
name: `lunarlight-moth`, `lunarlight-moth-sql`, `lunarlight-moth-tokio`
and so on, in a directory of that name under `crates/`. This file calls
each by its name alone, as the specification calls the components.

`moth-derive`, the fourth `moth` line of SPEC 2.2's diagram, holds
Moth's only procedural macros: a derive for each `impl` an application
writes a line of for each field of a struct. Each `impl` is written by
hand against public API, and no crate of the workspace names
`moth-derive`, for its tests either: it stands above every other crate
of Moth, and is no core crate.

Three rules hold the split, each enforced by `lunarlight-arch` as the
kit's are:

1. **Nothing below names Moth.** No component, adapter, binding, harness
   or tool of the kit names a crate of Moth. Moth names the kit's
   components and adapters, and not the `lunarlight` crate, which nothing
   but the bindings and the harnesses uses.
2. **The core is runtime-free.** `moth`, every feature crate and
   `moth-cli` build for `wasm32-unknown-unknown` and `wasm32-wasip2`, and
   reach none of the
   crates SPEC 2.1 principle 2 names. Only a host crate names `tokio`,
   `hyper`, `worker`, `wasip2` or `fastly`.
3. **An outside crate is listed.** Each crate's row in the architecture
   table names the outside crates it may use, and the test fails one it
   leaves out. Taking another is a reviewed change to that row.

Moth's crates turn the `problem` feature on by default, where a
component of the kit leaves it off (SPEC 2.1 principle 5): an
application answers each error as a problem, so each of their errors
explains itself as one unless the application turns the feature off, and
`problem` stays an optional dependency.

Handlers, jobs and ports return `impl Future + Send`, as the kit's ports
do (ADR-0002). A host whose values are not `Send`, Workers', wraps them
as `egress-workers` does.

## Hosts

The hosts Moth runs on, what each gives an application and how, are in
[Moth's hosts](moth-hosts.md) and [its hosts of
functions](moth-functions.md).

## An application

An application names a `Context` of its own: the ports and the config its
handlers use. Each host builds it from what that host has, egress through
the host's `egress` adapter, the store, the SQL database, the queue, the
clock, randomness and files, and hands it to each handler. A handler asks
for its parts by extractors, and the compiler checks that the context
holds each; [Moth's wiring](moth-wiring.md) says how the rest is checked.

An application is built with `App::new(context)` and its builders:

- **Routes.** A method and a template of `http`'s, and a handler. The
  router is Moth's own, over `http` crate types, with no outside router in
  the core.
- **Scheduled jobs.** A name, a schedule of `schedule`'s, and a handler;
  each host maps it to its own trigger.
- **Queues.** A queue's name, the type of its messages, and a handler;
  a failed message is tried again by `backoff`'s and `pace`'s rules, and
  set aside after its last try.
- **Inbound webhooks.** A route whose request is verified by `webhook`'s
  scheme before its handler sees it; one that fails answers as a problem
  and reaches no handler. `moth-webhook` adds it, beside the webhooks an
  application sends.
- **Commands.** The same application built as a command-line program, for
  migrations, administration and a tool's own commands, with `clap` in
  `moth-cli`.

The core names no feature crate. A feature crate adds to an application
through a trait of its own, `app.queue(consumer)` of `moth-queue`, and its
engine is a component of the kit, as [Moth's engines](moth-engines.md) says.

What it adds is a [typed part](moth-wiring.md#what-a-feature-crate-adds)
of the application, which says what of it is its host's to run. A host
that does not run it [refuses to start](moth-wiring.md#what-a-host-runs)
the application.

### Routes and handlers

- A route is a method, any the `http` crate holds, and a path template of
  `http`'s, `/notes/{id}` or `/v1/{name}:cancel`, and a handler.
  `App::route` takes one, and `get`, `post`, `put`, `patch` and `delete`
  name its method. A template that is none is refused as `template`, and
  a method routed already to a template written alike, its parameters
  perhaps named otherwise, as `repeated`.
- A path is matched as it is written, a segment at a time: text before a
  parameter, of two segments with parameters the one with more text and
  then the one added first, and a route that leads nowhere, or does not
  answer the method, gives way to the next. A path no route matches is
  answered by the application's
  [fallback](moth-requests.md#the-fallback), or `404`, and one routed for
  other methods alone `405`, with an `Allow` that names them, `HEAD` beside
  `GET`. A `HEAD` is answered by its `GET` where it has no route of its
  own, with no body. A `.` or `..` segment, encoded or not, matches no route.
- Routes in groups, under a shared prefix and guards, and middleware of
  the application's own, asked before a handler runs, are in
  [Moth's requests](moth-requests.md).
- A page's forms, a redirect and a file a handler answers with are there
  too: [forms](moth-requests.md#forms) and
  [redirects and files](moth-requests.md#redirects-and-files).
- The router is a tree of segments in which each node is the child of
  one alone, so a search visits each node once at most: it takes no more
  steps than twice the nodes of the table, whatever the path, and none
  for a path with more segments than the deepest route, where no route
  takes the rest of one. Its tests count the steps.
- A route of `/files/{+path}` takes the rest of a path and is tried last:
  after the text and the parameters of its segment, and where those lead to
  no route of the method.
- A handler is an `async fn` or a closure whose arguments, up to eight,
  are extractors, and whose future is `Send`. Its arguments are taken in
  their order, and the first that cannot be is answered in its place.
  An extractor reads the request and the context and does not wait.
- The extractors: a `Part<T>` of the context, which the context
  `Holds<T>`; the context whole; a `Param` or the whole `Path`, decoded
  strictly; the `Query`, read as `http`'s form reads one, `+` a space,
  within its bound on fields, and refused where a name or a value does
  not decode to text, or where a name the handler reads one value of is
  given twice; the `Body` as bytes, as `Text` or as `Json` of a type of
  the application's; and the method, the target, the version and the
  headers, or the request whole, as the `http` crate holds them, or the
  headers as `http`'s received ones, for a verifier.
- A `Json` body is taken from a request whose one `Content-Type` is JSON,
  so that a form another site posts is not read as one. It is read as a
  stranger's text is, through `json`'s parser, within the length and the
  depth the application's limits give, and each member named once, and
  then into the application's type through `json`'s
  strict reader, which reads a struct from an object alone.
- A handler answers with a text (`200`, `text/plain`), bytes (`200`,
  `application/octet-stream`), `Json` of a type of the application's
  (`200`, `application/json`), a status, a response, nothing (`204`), a
  status beside an answer, a `Refusal`, or a `Result` of them.
- Each refusal is its own kind with its own status: `not_found` (404),
  `method_not_allowed` (405), `parameter`, `query`, `missing`,
  `repeated`, `unreadable` and `text` (400), `json` (400, and 413 where
  the body passes a bound), `too_large` (413), `late` (408) and `broken`
  (400), a [body its host could not
  read](moth-requests.md#a-body-that-was-not-read), `media` (415), a
  body that is not of the type the handler reads, `unfit` (422), a JSON
  body that is not of the application's type, `unverified` (as below),
  `unwritten` (500), an answer that cannot be written as JSON, `unwired`
  (500), an extractor that took what [it does not
  say](moth-wiring.md#what-the-start-checks), `unupgraded` (426), a
  socket's request that asks for no WebSocket, and
  `handshake` (400), one whose handshake is broken. Each names a
  parameter and never a value the request wrote, and explains itself as
  a problem.
- A [feature crate's refusal](moth-requests.md#a-feature-crates-refusal),
  `moth-auth`'s among them, is answered, explained and logged as one of
  the core's.

## The pipeline

Each part is on by default, and an application takes out any it does not
want by its name (`problems`, `request_ids`, `logs`, `body_limit`, and so
on for each part below):

- **Problems.** Every error answers as an RFC 9457 problem through
  `problem`. A handler's own problem answers under its code, with the
  status its code declares and a `Retry-After` where it gives a wait. A
  refusal answers under the code the application names for it, or else
  as `about:blank`, the status's reason its title, the refusal's
  sentence its detail and its kind beside it. Without the part, each
  answers by its status alone. A refusal the application [writes
  itself](moth-requests.md#a-refusal-the-application-writes) is answered
  as written. A problem's document is the one `problem` writes of it,
  and a refusal's of `about:blank` is written through `json`'s quoting.
  Each is told in [its reader's
  language](moth-requests.md#the-language-of-an-answer) where the
  application finds that.
- **Request ids and logs.** Every request carries an id, answered in a
  header (`x-request-id` unless the application names another). The id a
  request arrives with is kept where it is the one such header and a token
  of at most 128 bytes, and an application that trusts no proxy keeps
  none; any other request's id is 16 bytes drawn from the host's `rand`,
  in hexadecimal, or counted out where the host gives no source. Each
  request and its answer is a line, as is each refusal and problem (an
  error where the status is a 5xx), and so is each line a handler writes
  through its logger, each with the request's id, typed fields and the
  span it was written in. Every line passes through `redact` first, and
  where no redactor could be built a line saying so is written in its
  place. A host's own lines, that it listens or that the application did
  not start, pass through the application's redactor, or one of the rules
  that ship where it holds no application. [Moth's logs](moth-logs.md) say
  what a line holds and where each host writes it.
- **A body limit.** A body longer than the limit, 1 MiB unless the
  application sets its own, or a `Content-Length` that announces one, is
  refused `too_large` before the request is routed, and the limit is what
  a host reads of a body before it hands the request over: every host
  reads one through the core's `Taken`, none where its first
  `Content-Length` announces more than the limit and one byte past the
  limit otherwise, so that a host and the application read the
  announcement alike. A `Json` body is held to `json`'s bounds as well,
  which the application sets beside it.
- **Compression.** An answer that gains by it is packed with `gzip` for a
  client that takes it, but for one that may hold a secret beside what a
  client sent, as [Moth's
  requests](moth-requests.md#an-answer-that-is-packed) say.
- **Auth.** Bearer tokens checked by `token`; sign-in by a password
  hashed by `crypto`, by a link whose token `token` signs, by OAuth and
  OpenID Connect through `oauth` and `openid`, and by
  passkeys through `webauthn`; sessions in a cookie of `http`'s, with a
  CSRF check on every request that changes something; and policies of
  who may do what.
- **Guards.** Each is off until the application declares it, as each
  needs what only the application knows, and each holds a request before
  any route sees it, as the section below says.
- **Admissions.** What a request's handler needs to know of who sent it,
  and has to wait for a store or a verifier to find, such as a bearer
  token or a session, is found by an admission the application takes
  with `App::admitting` and put beside the request, in its extensions,
  for the handler's extractors to read, as an extractor does not wait.
  An application takes one admission of each type, run in the order it
  first took each, a later one of a type in the earlier one's place.
- **When an admission runs.** Once the guards, the body limit, a preflight
  and the rate limits let a request past and a route is found for it, and
  only where the wiring of what the request reaches
  [names it](moth-wiring.md#what-is-found-of-a-request). So a request
  refused before then, one answered `404` or `405`, and one to a route
  anyone may reach cost no store, no verifier and no issuer anything.
- **An admission before a route.** An application may have an extractor
  taken of each request before a route is looked for, with
  `App::admitting_first`, off unless it chooses it. A stranger is then told
  [the same of every path](moth-requests.md#admitted-before-a-route).
- **What an admission says.** It refuses nothing itself: the extractor
  of its crate refuses, in the handler's place, a request that does not
  carry what it needs. The core names no feature crate, so every host
  admits alike, as each hands every request to `App::answer`.
- **Large bodies.** A request's body read, and an answer written,
  [piece by piece](moth-requests.md#a-body-that-goes-by-in-pieces), within
  bounds of size and time.
- **Streams and connections.** A response streamed as server-sent events
  through `sse`, and a connection upgraded to a WebSocket through
  `socket`, on a host that holds a connection, as the section below
  says.

### Guards

- **Where a request was sent.** `App::listening` takes `http`'s
  `Listening`: the port a request names, whether the application is
  served over TLS, whether it is offered past this machine, and the names
  it answers to besides loopback's. A request whose `Host` is missing,
  sent twice or names another host is `misdirected` (421): a name rebound
  to the application's address carries the name it was rebound from. So
  is one whose `Host` names another than the authority its target names,
  as one in HTTP/2 or of an absolute target may: RFC 9113 calls it
  malformed, and RFC 9112 settles it for the target. A host gives a
  request in HTTP/2 with no `Host`, which names where it was sent in its
  `:authority` alone, the `Host` of it. One whose `Origin` is sent twice,
  cannot be read, is `null` or names an origin other than the
  application's is `cross_origin` (403), unless its CORS lets it past: an
  origin it lists, or, where it lets in every origin, a request with no
  credential its browser added of its own. Those are a `Cookie` and an
  `Authorization` of a scheme a browser answers a challenge with and then
  sends unasked, `Basic`, `Digest`, `Negotiate` and `NTLM`, or one whose
  scheme cannot be read: what a page of another site makes a browser send
  without seeing it, which a forged request rides on. A bearer token or a
  key is the page's own, and a preflight carries no credential, so a
  page of anyone may call an API whose callers carry a token of their
  own. A request with no `Origin` is let through, as a script sends none
  and a browser always does. Each is refused before the body limit, so a
  rebound request costs nothing to read.
- **CORS.** `App::cors` takes a `Cors`: every origin, answered `*`, or a
  list of origins, each an origin alone, compared as a browser writes
  one; the methods and the headers a page may send besides those every
  page may, the headers of an answer it may read, whether it may send its
  credentials, which every origin may not, and how long a browser keeps
  an answer to a preflight. A preflight, an `OPTIONS` with an `Origin` and
  an `Access-Control-Request-Method`, is answered before any route, `204`
  with what is let in, or refused `preflight` (403) where its origin, the
  method it asks for or a header is not; `GET`, `HEAD` and `POST` are let
  in unlisted, and a method is compared as it is written. Every other
  answer, a refusal and a problem among them, says that a page of an
  origin let in may read it, and varies by `Origin` where the origins are
  listed; a preflight's varies by the method and the headers it asks for
  too. The answers are the shared vectors of `vectors/moth/cors/`.
- **Rate limits.** `App::rate_limits` takes `RateLimits` over `store`'s
  `Limiter` (P9.96), whose buckets every instance shares through the
  host's `Kv`. Each limit is added with what makes a subject of a
  request, the client's `Peer` or an account or nothing, and a limit that
  makes none does not hold it, which is how a limit guards one route. A
  request is held to every limit that holds it, after the guards above,
  the body limit and a preflight, which cost a limit nothing; a preflight
  is the browser's own, sent before the request it means to send, which
  is counted. One past a limit is `rate_limited` (429), named by the
  limit, with a `Retry-After` of the wait in whole seconds, rounded up,
  and reaches no handler. Whether a limit lets a request through where
  it cannot count it, as its store does not answer or every try at its
  bucket lost to other writers, is the application's to say of each,
  `Fails::Open` or `Fails::Closed`: closed for one that guards a sign-in,
  open for a courtesy; `store` stays neutral. A lost race says nothing of
  the client that lost it, as a bucket shared by many clients is raced by
  the others. An open limit lets the request through. A closed one
  refuses it `limit_unkept` (503) where the store did not answer, and
  `rate_limited` (429) with a `Retry-After` of a second and no limit
  named where the race was lost. Either way the log says which it was.
  The chain is asked once, and where it cannot be counted, the closed
  limits are asked again alone. A bucket that cannot be read or written
  refuses the request `limit_unkept`, whatever the limit fails as. What
  the store said is the log's, and no answer's. A request a limit holds to no
  subject where its host put no `Peer` beside it is let through by that
  limit, and the log warns of it once for the request.
- **The client.** Each host puts a `Peer` beside each request, the
  address its client came from, which a limit holds a client by, an IPv6
  address by its `/64`, and a handler takes as `Option<Peer>`. It is the
  one answer: whatever reads a request's client reads that one, and
  [its host](moth-hosts.md#the-client-of-a-request) says where it is from.

### Streams and connections

- **Held routes.** `App::events` adds a `GET` route whose handler answers
  a stream of server-sent events, and `App::socket` one whose handler
  answers a WebSocket. Either turns the application into an
  `App<C, Held>`, and only a host that holds a connection takes one: the
  Workers and the native hosts are generic over it, and Spin, Fastly and
  Lambda take an `App<C>` alone, so an application that holds a
  connection fails to build for a host that cannot, as it is compiled,
  and never at its first request. Every other part of the application,
  its feature crates and its commands among them, takes either.
- **Guarded as any request.** A held route's request passes the same
  pipeline before its handler: its `Host` and its `Origin` are checked,
  a preflight is answered, its rate limits are counted, and its answer
  carries its id and what its CORS says. A page of another site that
  opens a socket is refused `cross_origin` before the upgrade, as a
  browser sends the page's `Origin` with a WebSocket's handshake and no
  preflight. That check is `App::listening`'s, so an application that
  holds a connection, by a route or past the router with `App::connecting`,
  and says no `listening` does not start, refused `unlistened`, unless
  `App::any_origin` says that a page of any site may open one. A
  connection that reads what a change needs, a session, is held to the
  `Origin` alone, as its `GET` is a safe request no token is asked of:
  under `any_origin` it is refused `unwired`. A host that hands a request past the router, to a Durable
  Object, runs the guards first with `App::admit`, which answers the
  headers its answer carries or the refusal in its place; where the
  guards let the request past, it runs the admissions too that
  `App::connecting` names and puts the request's id beside it, so
  whatever holds the connection reads who opened it as a handler does,
  and `App::refuse` answers a refusal of its own through the pipeline, with
  the request's id and its CORS. A `HEAD` of a held route holds nothing
  open.
- **Server-sent events.** The handler takes an `EventStream`, which reads
  the one `Last-Event-ID` the client sent back (`unreadable` where it
  sent two or one that is no text), and answers the `Events` of a
  bounded channel, whose `Publisher` sends frames of `sse`'s. A send
  waits while as many frames as the channel holds are unwritten, so a
  client that reads slowly slows its publisher and nothing is buffered
  without bound; `try_send` says the channel is full instead. A channel
  holds `MOST_WAITING` (64) frames at most, and a frame past `MOST_EVENT`
  (1 MiB) written is refused as too long. The stream is answered
  `text/event-stream`, uncached, with `X-Accel-Buffering: no`, writes its
  `retry:` first where it sets one, and a comment line, `:`, after each
  `HEARTBEAT` (15 s unless it sets another, and no less than a second)
  without a frame, so that a proxy keeps an idle stream open. The host
  gives the timer. The stream ends where its publishers are all dropped,
  and its publisher is told the client is gone where the host drops it.
  `Events::publisher` hands one more, which a host that holds the stream
  for others to write to keeps, as a Durable Object keeps a room's.
- **WebSockets.** The handler takes an `Upgrade`, which is a `GET` with
  `Upgrade: websocket`, `Connection: upgrade`, a version of 13 and a key
  of sixteen bytes in base64; one that asks for no upgrade is refused
  `unupgraded`, which answers the version it speaks, and one whose
  handshake is broken `handshake`. It chooses the first sub-protocol the
  client offers of those the handler speaks, and answers with the work
  run on the socket once the host upgraded the connection: `101` with
  the accept key RFC 6455 derives through `crypto`'s SHA-1. A message
  past `MOST_MESSAGE` (1 MiB, unless the handler sets its own) closes
  the socket `1009`. The host pings a socket silent for `PING` (30 s) and
  lets go of one that answers no ping by the next; it answers a client's
  ping and its close, closes with `close::DONE` (1000) once the work
  ends, and with `close::GOING_AWAY` (1001) when it stops, and waits
  `CLOSING` (5 s) for the client's close before it lets go. The socket
  reads only as fast as the work receives, so a client that sends faster
  than the work reads is held back by its own connection. The handshake's
  answers and refusals are the shared vectors of `vectors/moth/upgrade/`;
  a stream's framing is `sse`'s, and a socket's frames are `socket`'s,
  each with its own vectors.

### Starting

- An application names the steps it runs as it starts: each any future
  of a `Result` whose error can be sent, as a run of its migrations is.
  The host awaits the application's start once, before it serves; the
  steps run once, in the order they were named, and the first that fails
  stops the rest and fails the start with its error kept as the source.
  The start's own error names the step and not the error's words, which
  may quote what the step connected to; explained as a problem, they are
  its detail, withheld as every problem's detail is.

### Scheduled jobs

- A job is a name, a `When` of `schedule`'s, a cron expression read on
  a zone's wall clock or an interval of so many minutes, and an `async fn`
  of the context and what fired
  it: the job's name, the instant it was due at and a logger. A name is
  the application's once; a second job of it is refused as `repeated`.
- The core keeps no clock and no timer. A host reads the application's
  jobs and maps each to a trigger of its own, a platform's cron or a
  timer it sleeps on; it asks which jobs are due in a stretch, in the
  order of their instants and then of the jobs, or which is due first,
  and fires a job by its name with the instant it was due at, so that a
  run that is late does the work of its own instant. Instants are the
  standard library's at that boundary.
- **Every process names the same instants.** An interval is counted from the
  Unix epoch and not from a start, so a restart moves none. What a host does
  where a run lasts longer than the time to the next instant, where it slept
  and where two processes run is [each host's](moth-hosts.md#when-a-job-is-missed).
  A job whose work is to be done once claims it by its name and its instant.
- **A job may leave another to be run later**, as an answer may: it answers a
  `Wake`, a job's name and an instant, or nothing. A job that failed leaves
  none. [Each host](moth-hosts.md#a-job-an-answer-wakes) says what it does.
- A run is logged as run or as failed. A job the application does not
  have is `unknown`, and one whose work failed is `failed`, its error
  kept as the source; the error's own words name the job and not the
  fault's, which may quote what it connected to, and its log line is the
  same. Each explains itself as a problem, the fault its detail.

### Inbound webhooks

`moth-webhook` holds both halves of an application's webhooks: the route
below, `app.webhook`, and [those it sends](#webhooks-that-go-out).

- A webhook route is a `POST` whose request is checked by `webhook`
  before any extractor reads it: the vendor's scheme, the keys that are
  active, the `crypto` port that checks a signature and the clock a
  signed time is judged by. A vendor that signs the address it sends to
  is checked against the origin it was given, never one the request's
  `Host` names. The body is checked as it was received, byte for byte,
  and the handler then reads it as any other does, with what was proven
  as an argument, a `Delivery`; an application whose handler of another
  route takes one does not start, and what was proven is carried under a
  type of the crate's own, so that no host can put one beside a request.
- A delivery that fails reaches no handler and is refused as
  `unverified`, a refusal of the feature crate's in the words of its
  catalog: `403`, `500` where the application's keys or its
  address can verify none, and `503` where the store of deliveries did
  not answer, so that the vendor sends it again. Its answer says that it
  was refused and never why, which would help whoever forged it; its log
  line and its problem's detail, withheld as every problem's is, name why
  by `webhook`'s kind of it.
- A webhook that remembers what it verified refuses a delivery sent
  again: each delivery verified is kept in a `Seen` store, under the id
  its vendor signed or a digest of all it signed, for as long as the
  application says and never less than its signed time is accepted,
  before its handler runs. A handler that fails tries again on its own,
  as the vendor's next attempt of the same delivery is refused.

## Commands

`moth-cli` builds the same application as a command-line program, over
`clap`. An application's `main` hands it the application, a clock, and
what else the program offers: the host's serving and commands of its
own. The migrations it runs are those the application keeps, each list
given once with its runner.

It reads the arguments it is handed, as no crate of Moth reads a
process's own, runs the command they name, and answers what the command
came to as text and a code, which `main` writes and ends with. So it
reaches no runtime, and builds for both wasm32 targets.

Why a command is not added and why a project is not written are messages of
the crate's catalog, and `said()` is each one's id with its arguments. What
a command prints is English.

- **Its commands.** Each is offered where it has something to act on:
  `serve`, where the program was given a host's serving, which it hands
  the application to, and which runs where the program is named no
  command; `routes`, each route's method and template, and last the
  fallback; `jobs`, each job and the next instant it is due at, and
  `job NAME`, one job run once for the instant `--at` gives in RFC 3339
  or for the clock's now, where the application has jobs; `letters list`,
  `letters again` and `letters forget`, where the application says where
  its messages set aside are; `migrate run`,
  `migrate status` and `migrate repair VERSION --undone` or `--done`,
  each with `--history` to name one list, where the application keeps
  lists; and each of the application's own, a `clap` command and a
  function of the context and what `clap` read. The names `serve`,
  `routes`, `jobs`, `job`, `letters`, `migrate` and `help` are the program's
  whether it offers them or not: a command of the application's named or
  aliased as one is refused as `reserved`, and one named as another of
  its own as `repeated`.
- **What starts.** A job and a command of the application's run on the
  application started, its start steps run first, as a host runs a
  request and a job. `routes` and `jobs` start nothing, and neither do
  `letters`, which ask the database alone, and `migrate`, which runs the migrations a start would, through the
  runner `app.migrate` runs them through, over the same database, after
  the steps the application gives before them: the store the leases are
  kept in, laid out.
- **Migrations.** `migrate run` runs each list in the order it was
  given, says each migration it ran, and stops at the first list that
  fails, saying, before why, the migrations it ran of that list, which
  are kept; `--out-of-order` tells the runner to run one below the last
  that ran. `migrate status` says where each migration stands, its
  history, its version, its state, its name and when it ran, and runs
  none. `migrate repair` repairs one begun as undone or as done, and
  fails where the record holds none begun.
- **Letters.** `app.keep_letters` of `moth-queue` names the tables that keep
  an application's messages set aside, `SqlQueue`'s and an `Outbox`'s, each
  with its queues. `letters list` says each message's queue, its id, the
  kind of aside, its tries and its reason, at most twenty of a queue unless
  told, and what it says only with `--text`. `letters again` has one, or all
  of a queue, tried again. `letters forget` lets one go, and changes nothing
  without `--yes`. Every line passes through the redactor, a control
  character written as a space. Dead letters of Workers Queues and SQS are a
  queue of the platform's, which its own tools read and move back.
- **What it says.** A command that did what it was asked ends with `0`,
  and says its answer on the standard output, the application's own as
  it wrote it. One that failed ends with `1`, and says why on the
  standard error: the words of its error and of each beneath it, through
  the application's redactor or one of the rules that ship, as a host's
  own lines are, and through one of the rules that ship where `serve`
  failed, as the program holds the application no more. A command line
  that is not one of the program's ends with `2`, as `clap` writes it,
  and runs nothing.

- **A project to start from.** `moth` is a program of its own, which
  stands before any application: `moth new NAME [--host HOST]` writes a
  small, complete project, through the files port, into a directory
  named for it below the one it is handed. The project is an API with a
  group of routes behind a middleware, a body held to its type, a table
  with its migration and its row, a test over `TestHost`, and its
  released contract. `--host` names what serves it: `tokio`, the default,
  `workers`, `spin`, `lambda` or `fastly`. The application's `src/lib.rs`
  is the same file for each, and only what its host needs beside it
  differs: the program or the entry, the manifest and the host's own
  files. The manifest takes each crate at the version of the program that
  wrote it, as one release puts all of them out.
- **Its name.** It is the project's directory and its crate at once, so
  it is one both take on every platform: `a` to `z` first, then `a` to
  `z`, `0` to `9`, `-` and `_`, 64 bytes at most, no word of Rust's or
  of cargo's, no crate the project depends on, and no name Windows gives
  a device. One that is not is refused with `2`, by its kind: `empty`,
  `long`, `start`, `character`, `reserved` or `unportable`.
- **Where it writes.** Every path is the name and a path below it, read
  as a path every file system takes, so nothing is written beside the
  project's own directory. The caller says whether that directory is
  there and holds something, as the port lists none: one that does is
  left as it is, and the command fails as `occupied`. A file the port
  refuses fails it as `unwritten`.
- **The project builds.** The files of each host's project are kept as
  that host's test `tests/starter/field-notes`, built and run there
  against the host as it is, and a test holds each file `new field-notes`
  writes to the file there.

Its tests drive a program over the core's application and the kit's
fakes, its migrations over SQLite in memory, and `new` over the kit's
fake of the files port.

## Data

- **The store.** The kit's `store` port, given the host's backend.
- **SQL.** `sql`: plain SQL with typed parameters over postgres, sqlite,
  D1, and Spin's SQLite and Postgres, and versioned migrations, which
  `moth-sql` runs as the application starts. No query is built for the
  application.
- **Workflows.** `moth-workflow`: steps that survive a restart, over the
  store's lease (P9.97) on a host without workflows of its own, and over
  Cloudflare's Workflows on Workers, as Workflows below says.
- **Files.** The kit's `files` port: a directory natively through
  `files-std`, R2 through its binding on Workers through `files-r2`, and
  a bucket of S3's, or of a service that speaks its API, through
  `files-s3` on the hosts with no store of files of their own: Lambda,
  Spin and Fastly. Over an object store each directory is a marker, an
  empty object whose key ends in `/`, so that every backend passes one
  suite.

## SQL and migrations

An application writes its SQL by hand and runs it through
[`sql`](l3-work.md), a component of the kit: a statement with typed
parameters, its rows, its pages, the rows of a test, and the runner of
migrations. `moth-sql` gives its migrations their place in the
application.

- **From a command or at start.** An application runs its migrations as
  it starts, before it serves, as a start step `app.migrate` adds, and
  `moth-cli` runs them, says where each stands and repairs one from a
  command, each through the same runner. The application keeps each list
  with its runner, and each step `app.before_migrations` gives them, and
  `moth-cli` reads them from it, so they are given once; a list of a
  history given twice is refused as `history`.

## Queues

`moth-queue` adds a consumer to an application for each of its queues,
with `app.queue`, a queue's name taken once, and a host reads the consumers
it was given and hands each batch its queue delivers to its consumer.

What a queue is, how often a message is tried and why one is set aside,
is [`queue`](l3-work.md)'s, a component of the kit.

An event that several parts of an application act on has its receivers
listed in one `Receivers`, which `app.receivers` takes whole, so that each
one listed is consumed. Each is a queue of its own on every host: a name in
the table, a queue of Workers Queues with a binding, or a queue of SQS.

| Host | The queue | A message tried again | A message set aside |
|------|-----------|-----------------------|---------------------|
| A native process, Spin | a table of the SQL store, polled from a timer or a cron trigger | due again after its wait | kept in the table with its reason, until taken up again |
| Cloudflare Workers | Workers Queues | retried with its wait as its delay | sent to a dead-letter queue, with its reason |
| AWS Lambda | SQS | out of sight for its wait | sent to a dead-letter queue, with its reason |

How a message is sent with the data it belongs to depends on where the
queue is:

| Host | A message and its data in one transaction |
|------|-------------------------------------------|
| A native process, Spin | the queue is a table of the host's database: `SqlQueue::statement`, with no relay |
| Cloudflare Workers | `queue`'s `Outbox` in D1, relayed to Workers Queues by a job of the application |
| AWS Lambda | that `Outbox` only over a SQL database the application brings, relayed to SQS by a job; the host's own store, DynamoDB, has no SQL |
| Fastly Compute | none: it has neither a queue nor SQL |

A Durable Object's database is reached by its object alone, so an outbox
in one is written and relayed there. The relay is a job the application
lists, `app.schedule`, and no host runs one it was not given.

## Workflows

`moth-workflow` keeps an application's workflows with
`app.keep_workflows`, for a host with workflows of its own, or runs them
over a store with `app.run_workflows`, from a scheduled job, whose log warns of
an instance that waits for another version, and of steps nobody asked for.

What a workflow is, its steps, their tries and the engine that runs one
over a store, is [`workflow`](l3-work.md)'s, a component of the kit. An
instance is started through its host's `Instances`.

| Host | Its instances and steps | A run that sleeps |
|------|-------------------------|-------------------|
| A native process, Spin, AWS Lambda | `Engine`, over the host's `Kv`, run from a scheduled job | goes on at the job's first firing at or after its instant |
| Cloudflare Workers | Cloudflare's Workflows, through a Workflow binding | the platform's `step.sleep` |
| Fastly Compute | none: it has no scheduled trigger to run them from | |

On Workers each try of a step is a `step.do` the platform tries once,
its value carried as text, a character for each byte, and each wait a
`step.sleep`, so that the tries and the waits are the workflow's own on
every host. One Workflow holds every workflow of an application: an
instance is known there by its workflow's name and its id joined by
`_`, and its input names its workflow.

## A directory served by its grants

`moth-files` has an application serve files with `app.serve_files(prefix,
Served::new(files, grants))`, to a client that holds a link of the kit's
`GrantedLinks`: a `GET` and a `PUT` of each path below the prefix. A bucket checks its own links; this is for files that have no server.

- **A grant is the whole of who may.** It is checked before anything else, and
  a request without one that holds is `403`, `file_ungranted`. Which reason it
  was is in the log alone.
- **An upload is streamed**, held to the grant's size, media type and SHA-256
  as its pieces come, and staged beside its place. It lands whole, or is
  abandoned and the file that was there stays.
- **A file is a stranger's bytes.** It is served as
  `application/octet-stream` unless the application says otherwise, an
  attachment, with `nosniff`, a policy of `default-src 'none'; sandbox`, and
  `private, no-store`.
- **So many uploads at once**: 8, and 2 by one grant, which never has every
  place where there are two. One more is `503`, `file_crowded`, with a
  `Retry-After`. A place is given back however its upload ends. The count is the
  program's own, so on Spin and Fastly, with an instance to a request, the
  platform bounds it.
- **A download is streamed**, a piece read from the files as the client takes
  the one before, all of the version its `ETag` names. A file changed meanwhile
  breaks the answer off. It answers a `Range` and a request's conditions, and
  says no `Last-Modified`, as two versions may be of one second.
- **A path is a stranger's text**, read as a `Below` every platform takes. One
  that is none, encoded or not, is `404`.

It needs a host that [streams bodies](moth-hosts.md#what-streams-a-body), and
does not start on another.

## Webhooks that go out

`moth-webhook` runs the webhooks an application's context holds with
`app.run_webhooks::<Hooks>`: their tables are made as it starts, what is due
is sent from the scheduled job `webhooks`, and a handler that writes one
takes them as `Sending`, a part of the context, so nothing is put beside a
request for them. The start and the job ask them through the port `Sends`,
whose `DynSends` is for an application that chooses them as it starts.

How each is signed, where it may be sent, how often it is tried and when a
subscriber is switched off is [`webhook-sender`](l3-work.md)'s, a component
of the kit. A webhook that comes in is the same crate's, `app.webhook`.

`Sending` says its need, `Need::kept` of the mark `run_webhooks` keeps: an
application that takes it in a handler and runs no webhooks is refused
`unwired` as it starts, since what the handler wrote would never be sent.

| Host | Where they are kept | A name that leads inside |
|------|---------------------|--------------------------|
| A native process | its SQL database | refused, and the request held to the addresses that were judged |
| Cloudflare Workers | D1 | for the platform's network, as a Worker looks no name up |
| Spin | its SQL database | for the runtime's `allowed_outbound_hosts` |
| AWS Lambda | a SQL database the application brings | as a native process |
| Fastly Compute | none: it has neither SQL nor scheduled jobs | |

## Auth

How a client or a person is signed in is [`signin`](l3-signin.md)'s, a
component of the kit, and how `moth-auth` joins it to an application is in
[Moth's auth](moth-auth.md).

## Mail

An application sends its mail through [`mailer`](l3-work.md), a component
of the kit, over the dialer or the HTTP client its host gives.

The notices of its sign-in go through one by [`signin-mailer`](l3-signin.md),
a component too, whose `Notifier` an application makes the outbox of
`Passwords` and `MagicLinks` over.

A feature crate names no other. [`moth-mcp`](moth-mcp.md) and
`moth-contract` both read an application's types, and each has them from the
`typed` component.

## Observing

- **Health and `doctor`.** Three `GET` routes an application mounts at
  paths of its own. `App::liveness` answers that the process answers and
  asks nothing else, so an orchestrator restarts a process that hung and
  not one whose database is down. `App::readiness` asks the checks a
  `Health` holds for readiness, its store and the services it reaches.
  Both answer as the IETF draft "Health Check Response Format for HTTP
  APIs" has a check answer: `application/health+json`, a `status` of
  `pass`, `warn` or `fail`, and `200` for the first two and `503` for the
  last; they name no check, as they are open, and the log names each
  readiness check that warned or failed. `App::doctor` answers `doctor`'s
  report of every check, readiness's and those the report alone runs, as
  `doctor`'s JSON, `503` where one failed, and only to a request a guard
  the application chooses lets past: an extractor, such as `moth-auth`'s
  bearer token, and the route has no form without one. Each check is a
  `doctor` `Check`, so one written for a command-line doctor serves the
  routes as well, and its evidence is written with every credential
  withheld. No cache keeps any of the three answers. Readiness runs its
  checks on each request it answers, so an application rate-limits the
  route or mounts it on a port only its orchestrator reaches.
- **Tracing.** `moth-otel`: a span for each request and job, sent over
  OTLP where the host lets it, each attribute through `redact`. The core
  tells each `Watch` an application is given of a request as it is read
  and as it is answered, and of a job as it is due and as it ends; the
  tracer is one, beginning a server span named by its route. A request's
  trace begins at the application by default, whatever `traceparent` it
  carries, since a client would choose its own trace id or say it is not
  sampled. `traced_trusting` names the networks of the application's own
  callers, whose traces it carries on: the span is then a child of the
  request's `traceparent`, as W3C Trace Context means it to be carried. A
  tracer made `restarting` carries on none. A `tracestate` of more than
  32 members, the most W3C Trace Context allows, is refused whole, and the
  trace goes on without it, rather than cut to members its sender did not
  choose. A span that ends waits in a queue of bounded length, which
  counts and drops what it cannot hold, and is sent as OTLP/HTTP in JSON,
  through the client the application's requests go through, by the core's
  `After`: the work an application does once it has answered, which each
  host runs where it can do work that answers no one. A Worker hands it to
  the event's `waitUntil`; a Compute service once its answer is sent; a
  Spin component once its answer is sent or its tick has run; Lambda
  between two invocations; and a native process each second, and once more
  as it stops. Each `After`'s work is done beside the others', so that one
  that waits holds up no other. Where the host goes on, what is due is sent; where it may
  stop once it is done, all that is held.
- **Metrics.** Counters and histograms of `trace`'s `Meter`, each
  attribute through `redact`. `moth-otel`'s `AppOtel::metered` measures how long
  each request took in the histogram `http.server.request.duration`, in
  seconds, told by its method, its route's template and its status, and
  never by its path. `AppOtel::prometheus` mounts a `GET` route, usually
  `/metrics`, that answers the meter as Prometheus' text, version 0.0.4,
  which no cache keeps, to a request a guard the application chooses
  lets past, as `App::doctor` is: the text names the routes and how much
  each is asked. It is counted from when the meter started whatever its
  temporality, so a scrape takes nothing an export sends. Any host sends
  the meter to a collector over OTLP. On Workers, `moth-workers`'
  `Analytics`, an `After`, writes each point of a meter of delta points
  to an Analytics Engine dataset once each event is done: the metric's
  name its one index, its attributes its blobs, sorted by key, each
  `key=value`, and a counter's value, or a histogram's count, sum and
  buckets, its doubles, as `vectors/moth-workers/analytics/` holds it. A
  cumulative meter is refused, as Analytics Engine sums what it is
  written, and so is a metric no data point holds, such as a histogram
  of more than 17 bounds, whose buckets are past a data point's 20
  doubles: whole, with a line of the console, rather than cut. At most
  250 points are written in an invocation, and the rest are counted as
  refused.
- **An audit log.** The log is the kit's [`audit`](l3-storage.md), which
  names no request and no application; behind the core's `audit` feature an
  `AuditError` a handler answers with is a problem document.

## The contract

The contract of an application's routes is in [Moth's
contract](moth-contract.md), and its OpenAPI document, its diff and its
clients in [`contract`](l2-contract.md)'s.

## Testing

A test host runs the whole application in the test's own process, with
`testkit`'s fakes and `cassette`'s recordings for its ports. The same
suite runs in CI against each real host, natively, in `workerd`, in Spin,
and in Fastly's and Lambda's local runtimes, so that an application
running on every host is a thing tested, not hoped for.

That suite stands
where the kit's vectors stand: Moth has one language, and its promise is
one answer on every host.

The test host is `TestHost`, in the core: it starts the application, reads
each request's body through `Taken`, puts a `Peer` beside it, and does the
work after an answer before it hands the answer back, as every host does,
with no runtime.

What a test asks the test host, and what it holds an answer to, is in
[Moth's requests](moth-requests.md#a-tests-requests).

The suite is the cases of `vectors/moth/hosts/`, each a list of requests
and the answers they must have, asked of one application, the core's
`conformance`. Every host's crate serves it as it would any other: its
routes, its body limit, its guards, and its rate limit and the keys of its
requests, kept in the store each host gives.

The test host answers the cases in the core's
own tests, and one script asks them of each real host over HTTP, of Lambda
as an HTTP API's events through its runtime interface emulator, with its
store in `DynamoDB` Local.

A case names what it `needs` of a host, and a host that lacks it is not asked:
to unwind, to pack, to stream, to serve files, to leave a client, or to be told
a client's address. `conformance::SUITE` is where the script is, for a host of
another repository.

The cases of `hosts/unaddressed/` are for a host that is told no address. No
`Peer` is beside a request, a `Forwarded` is believed of nobody, a rate limit
by the client holds nobody, and a key kept by the client is refused.

## Quality

Moth is held to the kit's whole bar (SPEC 4): every line covered, no
mutant surviving and none passed over, the architecture tests, nothing
that can print a secret, and no `unwrap`, `panic!`, `assert!` or
`#[allow]` outside tests.

## Versions

Each crate of Moth has a version and a changelog of its own, as each
component of the kit has, and is released on the same train.
