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

- Not a container. Nothing is registered or looked up by type while the
  application runs; every wire is checked by the compiler.
- Not an ORM. SQL is written by hand, with its parameters typed, and
  its rows read into the application's own structs.
- No procedural macro an application needs. It is plain Rust: builders,
  and declarative macros as the kit's `port!` is one.

## Crates

| Crate | What it holds | May name |
|-------|---------------|----------|
| `moth` | the core: the router, the context and its extractors, the pipeline, the entry points | kit components, and the outside crates its row lists |
| `moth-<feature>` | a part that an application may leave out: `moth-sql`, `moth-queue`, `moth-workflow`, `moth-auth`, `moth-otel`, `moth-contract`, `moth-mail` | `moth`, kit components, the feature crates and the outside crates its row lists |
| `moth-<host>` | a host: `moth-tokio`, `moth-workers`, `moth-spin`, `moth-fastly`, `moth-lambda` | `moth`, the feature crates whose ports it gives, the kit's adapters for its host, and the outside crates its row lists |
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
[Moth's hosts](moth-hosts.md).

## An application

An application names a `Context` of its own: the ports and the config its
handlers use. Each host builds it from what that host has, egress through
the host's `egress` adapter, the store, the SQL database, the queue, the
clock, randomness and files, and hands it to each handler. A handler asks
for its parts by extractors, the context's ports among them, and the
compiler checks that each is there.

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
  and reaches no handler.
- **Commands.** The same application built as a command-line program, for
  migrations, administration and a tool's own commands, with `clap` in
  `moth-cli`.

The core names no feature crate. A feature crate adds to an application
through an extension trait of its own, `app.queue(consumer)` of
`moth-queue` and `app.migrate(migrator, migrations)` of `moth-sql`.

It keeps what it adds beside the application, one value of each type,
which a host reads by its type as it sets up and never while a request is
answered: `moth-queue` keeps the consumers of its queues so, and
`moth-sql` runs the migrations as a start step.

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
  for a path with more segments than the deepest route. Its tests count
  the steps.
- A handler is an `async fn` or a closure whose arguments, up to eight,
  are extractors, and whose future is `Send`. Its arguments are taken in
  their order, and the first that cannot be is answered in its place.
  An extractor reads the request and the context and does not wait.
- The extractors: a `Part<T>` of the context, which the context
  `Holds<T>`; the context whole; the `Path`'s values, each decoded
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
  `unnamed` (500), a handler that asks for a parameter its route does
  not name, `unwritten` (500), an answer that cannot be written as JSON,
  `unhooked` (500), a handler that asks for a webhook's delivery on a
  route that verifies none, `unheld` (500), a handler that asks for a
  stream of events or a socket on a route that holds neither,
  `unupgraded` (426), a socket's request that asks for no WebSocket, and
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
- **Request ids and logs.** Every request carries an id, answered in a
  header (`x-request-id` unless the application names another). The id a
  request arrives with is kept where it is the one such header and a token
  of at most 128 bytes, and an application that trusts no proxy keeps
  none; any other request's id is 16 bytes drawn from the host's `rand`,
  in hexadecimal, or counted out where the host gives no source. Each
  request and its answer is a line, as is each refusal and problem (an
  error where the status is a 5xx), and so is each line a handler writes
  through its logger, each with the request's id. Every line passes
  through `redact` first, and where no redactor could be built a line
  saying so is written in its place. A host's own lines, that it listens
  or that the application did not start, pass through the application's
  redactor, or one of the rules that ship where it holds no application,
  and are written alike, by the core's one function, to the host's own
  log.
- **A body limit.** A body longer than the limit, 1 MiB unless the
  application sets its own, or a `Content-Length` that announces one, is
  refused `too_large` before the request is routed, and the limit is what
  a host reads of a body before it hands the request over: every host
  reads one through the core's `Taken`, none where its first
  `Content-Length` announces more than the limit and one byte past the
  limit otherwise, so that a host and the application read the
  announcement alike. A `Json` body is held to `json`'s bounds as well,
  which the application sets beside it.
- **Auth.** Bearer tokens checked by `token`; sign-in by a password
  hashed by `crypto`, by a link whose token `token` signs, by OAuth and
  OpenID Connect through `oauth` and `webhook`'s ID tokens, and by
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
  Each runs once the guards, the body limit, a preflight and the rate
  limits let a request past and a route is found for it, so a request
  refused before then, or answered `404` or `405`, costs no store and no
  verifier anything. An admission refuses nothing itself: the extractor
  of its crate refuses, in the handler's place, a request that does not
  carry what it needs. The core names no feature crate, so every host
  admits alike, as each hands every request to `App::answer`.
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
  address by its `/64`, and a handler takes as `Option<Peer>`: a native
  process the address that connected, Lambda its event's `sourceIp`,
  Fastly the client's address, and Workers and Spin the header their
  platform writes over the client's, `CF-Connecting-IP` and
  `spin-client-addr`, which each platform replaces where a client sends
  it. Cloudflare's edge writes `CF-Connecting-IP`, but a request another
  Worker sends over a service binding does not pass the edge, and
  carries what that Worker put in it. No host reads a header a client may write, such as
  `X-Forwarded-For`. A host's `Peer` is the address that connected to it,
  so an application behind a proxy of its own limits by the proxy's
  address unless its subject names the client by the header that proxy
  writes, as `Peer::from_header` reads one.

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
  preflight. A host that hands a request past the router, to a Durable
  Object, runs the guards first with `App::admit`, which answers the
  headers its answer carries or the refusal in its place; where the
  guards let the request past, it runs the admissions too and puts the
  request's id beside it, so whatever holds the connection reads who
  opened it as a handler does, and `App::refuse` answers a refusal of its
  own through the pipeline, with the request's id and its CORS. A `HEAD`
  of a held route holds nothing open.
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

- A job is a name, a schedule of `schedule`'s, a cron expression read on
  a zone's wall clock, and an `async fn` of the context and what fired
  it: the job's name, the instant it was due at and a logger. A name is
  the application's once; a second job of it is refused as `repeated`.
- The core keeps no clock and no timer. A host reads the application's
  jobs and maps each to a trigger of its own, a platform's cron or a
  timer it sleeps on; it asks which jobs are due in a stretch, in the
  order of their instants and then of the jobs, or which is due first,
  and fires a job by its name with the instant it was due at, so that a
  run that is late does the work of its own instant. Instants are the
  standard library's at that boundary.
- A run is logged as run or as failed. A job the application does not
  have is `unknown`, and one whose work failed is `failed`, its error
  kept as the source; the error's own words name the job and not the
  fault's, which may quote what it connected to, and its log line is the
  same. Each explains itself as a problem, the fault its detail.

### Inbound webhooks

- A webhook route is a `POST` whose request is checked by `webhook`
  before any extractor reads it: the vendor's scheme, the keys that are
  active, the `crypto` port that checks a signature and the clock a
  signed time is judged by. A vendor that signs the address it sends to
  is checked against the origin it was given, never one the request's
  `Host` names. The body is checked as it was received, byte for byte,
  and the handler then reads it as any other does, with what was proven
  as an argument; a handler of another route that asks for that is
  refused as `unhooked`, and what was proven is carried under a type of
  the core's own, so that no host can put one beside a request.
- A delivery that fails reaches no handler and is refused as
  `unverified`: `403`, `500` where the application's keys or its
  address can verify none, and `503` where the store of deliveries did
  not answer, so that the vendor sends it again. Its answer says that it
  was refused and never why, which would help whoever forged it; its log
  line and its problem's detail, withheld as every problem's is, say why.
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

- **Its commands.** Each is offered where it has something to act on:
  `serve`, where the program was given a host's serving, which it hands
  the application to, and which runs where the program is named no
  command; `routes`, each route's method and template, and last the
  fallback; `jobs`, each job and the next instant it is due at, and
  `job NAME`, one job run once for the instant `--at` gives in RFC 3339
  or for the clock's now, where the application has jobs; `migrate run`,
  `migrate status` and `migrate repair VERSION --undone` or `--done`,
  each with `--history` to name one list, where the application keeps
  lists; and each of the application's own, a `clap` command and a
  function of the context and what `clap` read. The names `serve`,
  `routes`, `jobs`, `job`, `migrate` and `help` are the program's
  whether it offers them or not: a command of the application's named or
  aliased as one is refused as `reserved`, and one named as another of
  its own as `repeated`.
- **What starts.** A job and a command of the application's run on the
  application started, its start steps run first, as a host runs a
  request and a job. `routes` and `jobs` start nothing, and neither does
  `migrate`, which runs the migrations a start would, through the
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
  released contract. `--host` names what serves it: `tokio`, the default
  and the one host a project is written for.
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
- **The project builds.** Its files are kept as the tokio host's test
  `tests/starter/field-notes`, built and run there against the host as
  it is, and a test holds each file `new field-notes` writes to the file
  there.

Its tests drive a program over the core's application and the kit's
fakes, its migrations over SQLite in memory, and `new` over the kit's
fake of the files port.

## Data

- **The store.** The kit's `store` port, given the host's backend.
- **SQL.** `moth-sql`: plain SQL with typed parameters over postgres,
  sqlite, D1, and Spin's SQLite and Postgres, and versioned migrations, run from a
  command or as the application starts. No query is built for the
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

`moth-sql` runs the SQL an application writes over the store's `Sql`
port, so over every database a host has one for, and builds no query of
its own.

- **One text.** A statement names its parameters `$1`, `$2` and on in
  every dialect, and SQLite, D1 and Spin's SQLite are handed them as
  `?1`, `?2`. A `$` in a string, a quoted name, a comment or a body
  between dollar quotes is text, as `store`'s `scan` reads it. A
  statement given a value it names no parameter for, or naming one it is
  given no value for, is refused before it is sent, so it is refused
  alike on every host.
- **Typed values.** A value is bound by its Rust type: an integer, a
  `bool` as `1` or `0`, text, bytes, and `NULL` for `None`. A row is read
  as a tuple of such types, and a column that holds another kind is
  refused by its number, never by what it holds. One value of one row is
  a `scalar`.
- **Rows by name.** A struct of the application's is read from a row by
  the names of its columns, through a trait it implements by hand, a
  line for each field, which `moth-derive` can write. The names are those
  the port's answer carries, as the database reports them: the name a
  column is written as, the one `AS` gives it, and each column of a `*`
  by its own, so no order of a statement's columns is depended on. A
  name is compared whatever the case of its ASCII letters. Rows whose
  answer names no column are refused `unnamed`. Of a row, a field that
  names no column is `missing`, one that names two `twice`, one read
  twice `taken`, a `NULL` read as a type that is no `Option` `null`, and
  a value of another kind `mistyped`, each by the column's name and
  never by what it holds.
- **Pages.** A page by its number holds the number to at least 1 and
  its size to at least 1 and at most what the application allows, and
  gives what a `LIMIT` and an `OFFSET` are bound with. A page by a
  cursor begins after the values the row before it is ordered by. Each
  binds the `LIMIT` to one row more than a page and reads that row as
  more to follow. Neither writes SQL, so both are the same in every
  dialect. A page is answered as `items`, `page`, `per_page`, `more`
  and a `total` where one was counted, and a page by a cursor as
  `items` and the `next` cursor where more follow, each written through
  `serde` and described for a contract by a JSON Schema the crate gives.
- **A cursor.** Its values are written one after the other, each by its
  kind: `0` for `NULL`; `1` and an integer's eight bytes, the highest
  first; `2` or `3`, a length in four bytes, the highest first, and the
  bytes of a text or of bytes. Its tag is the HMAC-SHA256, under the
  application's key, of `lunarlight-moth-sql.cursor.v1`, a zero byte,
  the length of the query's name in eight bytes, the name, and the
  values. The cursor is the values and the tag in base64url without
  padding. One longer than 1024 characters is `long`, read or made; one
  that is no base64url or shorter than its tag `unreadable`; one whose
  tag does not hold, as it was changed or made under another key or for
  another query, `forged`; and one that holds with other values than the
  query reads `unfit`. It is signed and not sealed. Moth is Rust alone,
  and a client hands a cursor back as it got it, so no other language
  reads one.
- **Rows for a test.** A factory holds the `INSERT` the application
  wrote and, for each of its parameters in order, a name and what makes
  its value: one every row has, one a test sets by the name, or one made
  for each row from its number and bytes drawn through `rand`'s port.
  A name given twice is `twice` and a value set for no column
  `unknown`, each said when rows are asked for; a source with no bytes
  fails them as `random`. The rows are made before anything is sent and
  inserted in one transaction, so a seeded source makes the same rows
  in every run, over a scripted database as over SQLite in memory.
- **Migrations.** A migration is a version, a name and a file of
  statements, as `0001_notes.sql`, embedded in the program as it is
  built, with the SHA-256 of its text, each `\r\n` read as `\n`, kept as
  64 lower-case hexadecimal digits. A list of them has a name, its
  history, so that each part of an application with tables of its own
  keeps a list in one database.
- **Running them.** A run takes the list's lease (P9.97): of the copies
  of an application that start together one runs the migrations, and
  the others wait for it and then find them run. The lease is kept in a
  store's `Kv`, which is laid out before the run: where it is a table of
  the database, by a step the application gives before its migrations,
  which a start and a command each run first. Each
  migration runs in a
  transaction of its own with its row in `moth_migrations`, written
  first, so none runs twice. No migration runs where one that ran was
  changed, which is refused by its name; where one ran that the program
  does not list; where one that has not run is below one that has,
  unless the runner is told to run such a one, which then runs with the
  others that have not, in the order of their versions, and is named out
  of order until it has; or where one begins or ends a transaction of its
  own.
- **A migration that fails.** It is rolled back with its row where the
  database rolls back a change of its layout, as Postgres and SQLite do.
  A runner told that its database keeps such a change records a
  migration as begun before it runs it, reports one that fails as begun,
  and runs none until an operator has repaired it as undone or as done.
  A write whose answer is lost is read back from the record: a migration
  done as it is written is done, and one recorded as begun stops the run
  as begun, since its statements are not known to have run. A run that
  stops, at a migration that fails or at a fault of its database or its
  lease, names in its error those it ran before, which are kept.
- **From a command or at start.** An application runs its migrations as
  it starts, before it serves, as a start step `app.migrate` adds, and
  `moth-cli` runs them, says where each stands and repairs one from a
  command, each through the same runner. The application keeps each list
  with its runner, and each step `app.before_migrations` gives them, and
  `moth-cli` reads them from it, so they are given once; a list of a
  history given twice is refused as `history`.

## Queues

`moth-queue` gives an application a queue of messages of its own type.
A message is written as JSON through `json` and read back, sent under an
id, and handed to its queue's handler with that id and the number of its
try.

The handler answers that the work was done, that it failed in a way
that may pass, naming its wait or not, or that it never will. A handler
whose work was a request answers as `pace` decides whether that request
would be sent again.

An application adds a consumer for each queue with
`app.queue`, a queue's name taken once, and a host reads the consumers
it was given and hands each batch its queue delivers to its consumer.

A message that failed in a way that may pass is tried again after
`backoff`'s doubling wait, spread at random, or after the wait it named.
It keeps the reason it was set aside, which happens after its last try,
and at once where it:

- never will pass;
- cannot be read as its queue's message;
- names a wait longer than its queue waits.

A queue tries
each message five times, half a minute apart at first, unless it says
otherwise.

A message is delivered at least once on every host. Its id names the
work and not the sending: a message sent twice under one id is handled
once, by the table where the queue is one, and through a mark kept in the
store's `Kv` where the host's queue cannot tell.

Each mark is listed under
the day it was written as well, so that the marks older than the host's
queue keeps a message are let go of a day at a time, and never read all
at once. A mark dated by a clock that is behind moves back the first day
not yet let go of, so every mark is let go of in the end.

| Host | The queue | A message tried again | A message set aside |
|------|-----------|-----------------------|---------------------|
| A native process, Spin | a table of the SQL store, polled from a timer or a cron trigger | due again after its wait | kept in the table with its reason, until taken up again |
| Cloudflare Workers | Workers Queues | retried with its wait as its delay | sent to a dead-letter queue, with its reason |
| AWS Lambda | SQS | out of sight for its wait | sent to a dead-letter queue, with its reason |

In the table, a consumer claims a batch of the messages that are due,
each for a while, in one statement that holds it to messages still due,
so that two consumers never take one message. A message whose consumer
stopped is due again once that while is over, its try counted, and a
consumer writes what came of a message only where its claim still
holds.

Messages are claimed in the order they are due and handed over in
the order they were sent, but two consumers handle their batches at
once, so the table is not first in, first out.

## Workflows

`moth-workflow` runs work in steps that survives a restart. A workflow
is a name, the type of its input, and a body, an async function of its
steps and its input.

An application keeps its workflows with `app.keep_workflows`, or
`app.run_workflows` on a host without workflows of its own, and starts an instance of one through its host's
`Instances` under an id, once: an instance started again under its id
is the one started first.

- **Steps.** A body does its work through its steps. A step's work runs
  once the step is asked for and has no record, and its value, written
  through `store`'s `Record`, is recorded before the step answers it. A
  run after a restart calls the body from its start: each step recorded
  answers its value, and the first that was not does its work. So a body
  asks for its steps in the same order on every run, and does nothing
  outside them that must not be done twice. Steps of one name are
  counted, so a step in a loop is one for each turn.
- **Tries.** A step's work that failed in a way that may pass is tried
  again after `backoff`'s doubling wait, spread at random, or after the
  wait it named, five times unless the step says otherwise, by the rule
  the core's `Failure::decide` holds for a queue's message as well. Each
  try is a step of its own, and so is each wait, so a restart between
  two tries waits the rest of the wait. A step that fails for good, at
  its last try, or naming a wait past twelve hours, the longest a
  queue's message waits, fails its instance, which keeps the reason,
  every credential in it withheld. A workflow's own sleep is a step as
  well.
- **At least once.** A step's work is done at least once: a runner that
  stops after the work and before its record leaves the work to be done
  again. Each try has a key, of its workflow, its instance, the
  instance's start, its step and the number of its try, and work that
  must not be done twice is keyed by it. The start is the same on every
  run of one start of an instance and another for each start, a draw
  the engine keeps in the instance's record, and on Workers the instant
  the platform made the instance at, so an instance forgotten and
  started again under its id never reuses a key.

| Host | Its instances and steps | A run that sleeps |
|------|-------------------------|-------------------|
| A native process, Spin, AWS Lambda | `Engine`, over the host's `Kv`, run from a scheduled job | goes on at the job's first firing at or after its instant |
| Cloudflare Workers | Cloudflare's Workflows, through a Workflow binding | the platform's `step.sleep` |
| Fastly Compute | none: it has no scheduled trigger to run them from | |

The engine keeps each open instance in the store's `Kv` with the
instant it is due at, and each step's record at a key of its own,
written once. A pass lists each workflow's open instances and runs each
that is due under its lease (P9.97), so that of the runners that pass
together one runs an instance.

Each run takes the lease under a name of its own, the runner's and a
random draw, so that two runs of one runner never both hold an instance.
A runner that stopped and started again waits for its last run's lease
to lapse, and has the lapse counted.

The runner reads the instance again once it holds the lease, and renews
the lease by compare and swap, one renewal at a time for steps that run
at once:

- before each step's work;
- before each record;
- before it writes what the run came to.

A step that outlasted the lease is recorded where nobody took it over.
A runner whose lease was taken over records nothing more and leaves the
instance to the runner that took it, which does the step that was under
way again.

A run that finds a step recorded first goes on with that record. One
that stopped with the lease leaves it to lapse, and an instance whose
runners stopped three times in a row fails.

An instance that came to its end leaves a mark under its id, so that it
is not started again, and lets go of its steps. One that failed is kept
apart from the open ones, with its steps, and its id taken, until it is
forgotten.

A runner whose record of its own start moved on as it wrote that end
takes the mark or the failure back. One whose record is gone, let go of
by a runner that took the instance over and found that end, or is a
later start's, keeps it, as it is all that is left of the instance, and
that start finds it and lets its record go.

A runner that stopped between the two writes leaves both for the next run,
which lets the record and that start's steps go. Each start draws a name
its record and its mark keep, and its steps are kept under it, so that
letting go of one start's steps never touches another's, as an instance
forgotten and started again under its id has steps of its own.

A start writes its record before it reads whether the instance came to
its end, so that a start racing an instance's end does not run it
again. Forgetting deletes the mark first, at the stamp it read, and the
steps of its start after, so that a start made meanwhile is its own.

A record names the version of its layout, and one of another version is
refused, by its run, by every pass and by its status, rather than read
as this one's.

On Workers each try of a step is a `step.do` the platform tries once,
its value carried as text, a character for each byte, and each wait a
`step.sleep`, so that the tries and the waits are the workflow's own on
every host. One Workflow holds every workflow of an application: an
instance is known there by its workflow's name and its id joined by
`_`, and its input names its workflow.

## Auth

How `moth-auth` signs a client or a person in, what it keeps of them
and what it refuses are in [Moth's auth](moth-auth.md).

## Mail

`moth-mail` is a mailer an application builds once: whom its mail is
from, the domain its messages' ids are written at, and a transport. The
message, its bounds, the SMTP dialogue and each provider's request and
answer are `mail`'s.

- **Transports.** A port of one method takes a written message. Two are
  given: an SMTP server over the host's dialer, and a list of providers'
  HTTP APIs over its HTTP client, asked in turn as `mail`'s `vendors`
  says. Amazon SES's API is refused as the transport is built, since its
  requests are signed by their caller.
- **A mail.** Each address is read as one mailbox, so no text handed
  over adds a field or a recipient. A message is dated by the clock,
  known by an id of 128 random bits, and held to a megabyte as it is
  written unless the application says another.
- **Notices.** Behind the `auth` feature the mailer is `moth-auth`'s
  `Sender`. A link that verifies or resets is the application's callback
  with the token as its `token` parameter, written into the
  application's wording where `{link}` stands, escaped in the HTML part.
  A sign-in link's mail is sent as `moth-auth` wrote it.
- **No wording, no mailer.** A notice with no wording, a link's wording
  with a part that has no place for it, and a callback that is not
  `https`, or `http` at this machine, are each refused as the
  application starts.
- **Failures.** An error names its kind, a stage, a code and a provider,
  and never an address, a link or a server's words. It says whether the
  same mail may pass later, the wait a provider asked for, and whether
  the mail may have arrived all the same. The port answers `Unsent`.

A feature crate names no other but `moth-mail`, a rank above the rest,
which names `moth-auth`, whose port for a notice it implements behind a
feature. `moth-auth` names no mail.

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
  tracer is one, beginning a server span named by its route. It trusts the
  trace a request carries on by default, as W3C Trace Context means it to
  be carried, and the span is a child of the request's `traceparent`; a
  service at the edge of what it trusts is traced with `restarting`, and
  begins a trace of its own for each request. A `tracestate` of more than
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
  as it stops. Where the host goes on, what is due is sent; where it may
  stop once it is done, all that is held.
- **Metrics.** Counters and histograms of `trace`'s `Meter`, each
  attribute through `redact`. `moth-otel`'s `Metered` measures how long
  each request took in the histogram `http.server.request.duration`, in
  seconds, told by its method, its route's template and its status, and
  never by its path. `Scraped::prometheus` mounts a `GET` route, usually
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
- **An audit log.** Who did what to what, and when: the core's `Audit`,
  behind its `audit` feature, over the store's `Kv`, the host's clock and
  its random bytes. Each entry is written once, with `set_if` and no
  version, under the log's prefix, its instant as twenty decimal digits of
  nanoseconds since the Unix epoch and a suffix of eight random bytes in
  hexadecimal, so entries of one instant from two instances each keep
  theirs and none writes over another. Its bytes are the JSON object of
  its actor, its action, its target and its instant, in that order, each
  a string quoted as `JSON.stringify` quotes it, which
  `vectors/moth/audit/` holds every language to. The log is read back
  whole with `list`, sorted by key, which is the order it was written in,
  and an entry the log did not write, under its prefix, fails the read
  rather than being passed over; `forget_before` deletes what an
  application need not keep. The actor is at most 256 bytes, the action
  at most 64, and the target at most 512, and an entry with a field past
  its bound, an empty actor or action, or a control character is refused
  whole. An actor and a target may be a credential, so an entry holds each
  as a `secret` `Secret`, which prints as redacted.

## The contract

The contract of an application's routes, its OpenAPI document, its diff
and its clients are in [Moth's contract](moth-contract.md).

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
routes, its body limit, its guards and its rate limit, kept in the store
each host gives.

The test host answers the cases in the core's
own tests, and one script asks them of each real host over HTTP, of Lambda
as an HTTP API's events through its runtime interface emulator, with its
store in `DynamoDB` Local.

## Quality

Moth is held to the kit's whole bar (SPEC 4): every line covered, no
mutant surviving and none passed over, the architecture tests, nothing
that can print a secret, and no `unwrap`, `panic!` or `#[allow]` outside
tests.

## Versions

Each crate of Moth has a version and a changelog of its own, as each
component of the kit has, and is released on the same train.
