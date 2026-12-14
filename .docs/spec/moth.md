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
process, Cloudflare Workers, Spin, Fastly Compute and AWS Lambda. What
each host does differently, how a request arrives, where a row is kept,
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
- Not an ORM. SQL is written by hand, with its parameters typed.
- No procedural macros. An application is plain Rust: builders, and
  declarative macros as the kit's `port!` is one.

## Crates

| Crate | What it holds | May name |
|-------|---------------|----------|
| `moth` | the core: the router, the context and its extractors, the pipeline, the entry points | kit components, and the outside crates its row lists |
| `moth-<feature>` | a part that an application may leave out: `moth-sql`, `moth-queue`, `moth-workflow`, `moth-auth`, `moth-otel`, `moth-contract` | `moth`, kit components, and the outside crates its row lists |
| `moth-<host>` | a host: `moth-tokio`, `moth-workers`, `moth-spin`, `moth-fastly`, `moth-lambda` | `moth`, the feature crates whose ports it gives, the kit's adapters for its host, and the outside crates its row lists |
| `moth-cli` | the commands: a tool that drives an application, on the hosts' line | `moth`, the feature crates whose commands it runs, kit components, and the outside crates its row lists |

Each crate is published as a component is, as `lunarlight-` and its
name: `lunarlight-moth`, `lunarlight-moth-sql`, `lunarlight-moth-tokio`
and so on, in a directory of that name under `crates/`. This file calls
each by its name alone, as the specification calls the components.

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

| Host | Crate | A request arrives through | Store | SQL | Queue | Scheduled job | Connection held |
|------|-------|---------------------------|-------|-----|-------|---------------|-----------------|
| A native process | `moth-tokio` | `hyper` | `store-postgres`, `store-sqlite` | postgres, sqlite | a table in the SQL store | a timer | yes |
| Cloudflare Workers | `moth-workers` | `worker` | `store-d1`, `store-durable-object` | D1 | Workers Queues | a cron trigger | in a Durable Object |
| Spin | `moth-spin` | `wasip2`'s wasi-http | `store-spin` | Spin's SQLite, or a Postgres server Spin reaches | a table in the SQL store, polled at each tick of the cron trigger | Spin's cron trigger | where Spin holds one |
| Fastly Compute | `moth-fastly` | `fastly` | `store-fastly-kv` | none | none | none | no |
| AWS Lambda | `moth-lambda` | `aws-lambda`'s runtime | `store-dynamodb` | none | SQS | an EventBridge rule | no |

A host answers a request itself only where the application cannot, and
answers each such case alike, with its status alone, as the core's
`Unserved` says: `503` where the application could not be built or did
not start, `400` where the request cannot be handed to it, and `500`
where its start or its answer waited for what nothing on the host wakes.

A host gives the application what it has and says what it has not: an
application that asks for a queue on Fastly fails to build, by a missing
implementation of the port, not at its first message. Each host turns its
own request into an `http` crate `Request` and a `Response` back into its
own, through `lunarlight-http`'s conversion (P9.94), and does nothing else
to it.

CI builds each host crate for the target it runs on, which the
architecture table names beside it: a native process and Lambda on the
machine's own, Workers on `wasm32-unknown-unknown`, Spin on
`wasm32-wasip2` and Fastly Compute on `wasm32-wasip1`.

### A native process

`moth-tokio` serves an application from a process that keeps running,
over `hyper` on `tokio`.

- **Its database, by configuration.** An address names it, read from
  `DATABASE_URL` where the process reads its environment, as `store`'s
  `Address` reads one: `postgres://` or `postgresql://` for
  `store-postgres`, `sqlite:` or `sqlite://` and a path for a file of
  `store-sqlite`'s, and `sqlite::memory:` for a database in memory. A
  SQLite address with options after a `?` is refused, as a file opened
  otherwise than it says would be a surprise found later. The
  application names the host's store and not the backend, so one build
  runs over either, chosen where it is deployed. The address is a
  secret: an error names it, and never quotes it.
- **Where it listens.** `LISTEN`, a whole address, or else `PORT`, at
  every address of the machine; `127.0.0.1:8080` without either.
- **What it gives.** The database behind `store`'s `Sql` port and a `Kv`
  over it, `egress-reqwest`'s client for requests and `egress-tokio`'s
  for connections, both held to one egress policy, the files below a
  directory through `files-std`, each call done on `tokio`'s threads for
  blocking work, the system's clock and its random bytes, which each
  request's id is drawn from, and a timer on `tokio`'s.
- **Its connections.** Each is served in HTTP/1.1 or HTTP/2, as its first
  bytes say, in plain text; TLS is a proxy's in front of the process. A
  client that has not sent a request's head in thirty seconds is let go
  of.
- **The body.** As `App::taken` reads one: none where its
  `Content-Length` announces more than the limit, and one byte past the
  limit otherwise. A body that breaks off is answered `400` and reaches
  no handler.
- **Jobs.** Each of the application's jobs is fired by a timer at each
  instant its schedule fires, the wall clock read again once a minute at
  least, so that a clock set right or a machine that slept moves a run by
  no more than that. Two runs of one job never overlap: a run that
  outlasts the time to the next instant passes over those it missed.
- **Queues.** Where the application consumes a queue, or was handed one
  to send to, the queues' table is laid out by the last of its start
  steps, so that a table that cannot be is a start that failed. A queue
  it consumes is polled for as long as it serves: at once
  again where a poll claimed a whole batch of a queue, and after a pause,
  a second unless it is set, otherwise.
- **Stopping.** On `SIGTERM` or `SIGINT` it accepts no connection, begins
  no job and no poll, and gives the requests, the jobs and the poll under
  way a grace, twenty seconds unless it is set, before it cuts them. What
  the application keeps to do once it has answered, such as spans to
  send, is done after, for at most five seconds more: a process takes up
  to its grace and five seconds to stop, which an orchestrator's wait
  before it kills it is to cover.
- **What it says.** A line of its own where it listens, where a job or a
  poll panicked, a poll failed or a claim ran out before its verdict, and
  where it stopped, each through a redactor, on the standard error unless
  it is given a sink. A run or a poll that panics ends itself alone. The
  application's own lines go where the application names.

Its tests serve it on a listener of the machine and ask it with clients
of HTTP/1.1 and HTTP/2. CI runs its queues against a Postgres server of
the job's own, as `store-postgres`'s suite.

### Cloudflare Workers

`moth-workers` runs an application as a Worker on
`wasm32-unknown-unknown`, through the `worker` crate's bindings to the
runtime and the kit's Workers adapters.

- **One application for each isolate.** The Worker's crate hands
  `serve!` the function that builds the application from the Worker's
  `env`, and the crate's `worker.js` is the Worker's main module. The
  first event an isolate takes builds the application and awaits its
  start; the events that arrive while it starts wait for that start, and
  one that fails leaves nothing started, so that the next event tries
  again.
- **Requests.** A request's method, URL and headers become an `http`
  crate `Request`, each header's value a byte for each of its
  characters, as Fetch holds one, and written back so. A body is read as
  far as the application reads one, as `App::taken` reads it: none where
  its `Content-Length` announces more than the limit, and one byte past
  the limit otherwise.
  A status Fetch sends no response with, outside 200 to 599, is answered
  `500`.
- **Scheduled jobs.** The Worker has one cron trigger, every minute
  unless it says how often, and each firing runs the jobs due after the
  firing before it and no later than its own instant, each for the
  instant it was due at. A firing whose jobs did not all run throws, the
  jobs named by their names alone.
- **Queues.** Each message of a batch is handed to the consumer of its
  queue. One done is acknowledged; one tried again is retried with its
  wait as its delay, in whole seconds, rounded up; one set aside is sent
  to the Worker's dead-letter queue as `DeadLetter::envelope` writes it,
  and acknowledged once it was. A wait past twelve hours, the longest
  Workers Queues hold a message back, sets the message aside. A Worker
  with no dead-letter queue retries each message set aside instead, and
  a letter that cannot be sent, one too large for a message among them,
  retries its own message alone. Every message is settled, and every
  letter sent, even where the runtime throws at one; the batch throws
  the first error after. A body that is no envelope is set aside at once,
  kept as a JSON string, and a batch of a queue no consumer reads is
  retried whole.
- **Workflows.** The application's workflows run on Cloudflare's
  Workflows, one Workflow of the class `Flow` for them all: each try of
  a step a `step.do`, tried once by the platform, and each wait a
  `step.sleep`, as Workflows below says. A run that stops throws, and
  the platform ends its instance as errored; one stopped by a `step.do`
  or a `step.sleep` that threw throws the platform's own error again,
  which the platform deals with as it deals with any of its own.
- **Connections.** A request the Worker names a Durable Object for is
  sent on to that object of the class `Held`, where the application's
  connections open a WebSocket, held through the runtime's hibernation
  API and found again by its tags, or a stream written to over time, or
  leave it to the application to answer. A socket's messages and its
  close are handed to the connections with the object, which finds the
  sockets and the streams of a tag. The class answers the transactions
  of `store-durable-object`, so that a Worker reaches the object's
  database.
- **What it gives.** `store-d1`'s D1 and `store-durable-object`'s
  database of an object, `files-r2`'s files in an R2 bucket, a sender of
  Workers Queues, the instances of a Workflow, `egress-fetch`'s
  client and `egress-workers`', each held to an egress policy, the
  Worker's variables and its secrets, the clock and the random bytes,
  which each request's id is drawn from as well, and a sink that writes
  the application's lines to the Worker's console.
- **What it answers itself.** A status alone, and a line on the console
  that names no value of the request, through the application's redactor
  or, where the isolate holds none, one of the rules that ship: `503`
  where the application could not be built or did not start, its step
  named and its error withheld;
  `400` where the request is no `http` request or its body broke off;
  `426` where a WebSocket is opened for a request that asks for no
  upgrade; and `500` where a binding the request is sent on through is
  missing.

Its mappings are tested off the target. CI builds an example Worker,
serves it in workerd under Miniflare over D1, two queues and a Durable
Object, fires its cron trigger, and asks it over HTTP and over a
WebSocket.

### Spin

`moth-spin` runs an application as a Spin component, over `wasip2`'s
`wasi:http` and the world of Spin's cron trigger, which it binds with
`wit-bindgen` as the kit's Spin adapters bind their host's.

- **One instance, one call.** Spin makes an instance of the component for
  each request and each tick, so `export!` builds the application from
  the component's function each time, awaits its start and answers the
  call. A start step that has run is cheap, as a migration that has run
  is one read.
- **Requests.** A request's method, scheme, authority, target and fields
  become an `http` crate `Request`, its URI whole where Spin names its
  scheme and authority, with a `Host` field of its authority where it has
  none. A body is read as far as the application reads one: none where
  its `Content-Length` announces more than the limit, and one byte past
  the limit otherwise. The answer to a `HEAD` leaves out the length its
  `GET` announces, which Spin would hold its empty body to.
- **No executor.** Spin answers each call of the component before it
  runs on, so the start, the answer and a tick are each polled until they
  are done, and one that waits for what nothing in the component wakes is
  a fault rather than a wait.
- **Its database.** `DATABASE_URL` names a Postgres server,
  `postgres://…`, or a SQLite database of Spin's, `sqlite:` and its
  label; without it the database is Spin's own SQLite. A function of the
  component's own may change what the environment said before the host
  opens anything: how long SQLite is waited for, the certificate authority
  of the Postgres server, and how the queues are polled.
- **Scheduled jobs and queues.** Spin's cron trigger calls the component
  on the manifest's schedule, on every instance of Spin that runs it. A
  tick runs each job whose schedule fired after the instant the table
  `lunarlight_cron` holds for it: the tick that moves that instant on, in
  one `UPDATE` held to the instant it read, runs the job, once, for the
  last instant it missed; a job the table does not know yet runs from its
  next instant on. The tick then polls the queues the application
  consumes from `moth-queue`'s table, a batch at a time, again while a
  whole batch was due, as many rounds as its configuration allows. The
  trigger is told what broke, each by its name alone.
- **What it gives.** The database through `store-spin`, a queue of
  `moth-queue`'s in its table, `egress-spin`'s client, Spin's key-value
  stores through `store-spin`, the files port in a bucket of S3's over
  that client through `files-s3`, the environment as secrets, the system's
  clock and its random bytes, which each request's id is drawn from as
  well.
- **What it answers itself.** A status alone, and a line on the standard
  error, through the application's redactor or, where there is no
  application, one of the rules that ship: `503` where the configuration
  could not be read, or the application could not be built or did not
  start; `400` where the request is no `http` request or its body broke
  off; and `500` where the start or the answer waited.

Its mapping and its tick are tested off the target, the tick over SQLite
in memory. CI builds an example component, serves it with two instances
of Spin at once and their cron triggers, over Spin's SQLite and over a
Postgres server, and asks it over HTTP.

### Fastly Compute

`moth-fastly` takes Fastly's library, which brings second versions of
crates the root's lockfile holds one of, so it is a workspace of its own
under `standalone/` (ADR-0006), beside the two adapters it names by path.

- **One run, one request.** A Compute service runs once for each request,
  so `serve` takes the function that builds the application, tells the
  host which version of its calls the program makes before it calls it,
  as a build opens stores and so calls the host, then awaits its start,
  reads the request, has the application answer it and sends the answer,
  all in the one run. Fastly's library holds a request's method, URL,
  version and headers as the `http` crate's types, which are handed over
  as they are, the whole URL the request's target.
- **The body.** A body is read as far as the application reads one, as
  `Taken` reads it: none where its `Content-Length` announces more than
  the limit, and one byte past the limit otherwise, so that the
  application refuses it as `too_large`, as it refuses every body too
  long.
- **No executor.** Fastly answers each call before the program runs on,
  so nothing waits: the start and the answer are each polled once.
- **What it gives.** `store-fastly-kv`'s store over a KV store the service
  is linked to, `egress-fastly`'s client, the files port in a bucket of
  S3's, such as Fastly's Object Storage, over that client through
  `files-s3`, the system's clock, and its random bytes, which each
  request's id is drawn from as well.
- **What it answers itself.** A status alone, and a line on the standard
  error that names no value of the request, through the application's
  redactor or, where none was started, one of the rules that ship: `503`
  where the application could not be built or did not start, its step
  named and its error withheld; `400` where the request's URL is no URI
  or its body broke off; and `500` where the start or the answer
  waited.

Its mapping is tested off the target. CI builds an example service,
serves it in Viceroy over an empty KV store, and asks it over HTTP.

### AWS Lambda

`moth-lambda` runs an application as a function on an OS-only runtime,
through the kit's `aws-lambda`, which holds the conversation with
Lambda's runtime API as values over any client.

- **One invocation at a time.** `serve` reads where the runtime API is,
  the region and the role's credentials from the environment, builds the
  application from what the host gives, awaits its start, and asks the
  runtime API for each invocation in turn until it is gone. It runs on
  one thread of a runtime of `tokio`'s, which drives the requests of its
  two clients of `egress-reqwest`'s: one to the runtime API, which allows
  the internal address it is at, and one held to the application's
  policy. Where the host cannot be read, or the build or a start step
  fails, Lambda is told so as `Moth.Unstarted`, every credential in the
  words withheld.
- **Requests.** A function URL's or an HTTP API's request of payload 2.0
  becomes an `http` crate `Request`, its cookies joined into its `cookie`
  header and each value that is a secret marked sensitive, and the
  response goes back as payload 2.0, each `Set-Cookie` in `cookies`. A
  request the `http` crate cannot hold is answered `400`.
- **Queues.** A Moth queue is the SQS queue of its name, after a prefix,
  and a message is sent as `moth-queue`'s envelope; on a FIFO queue its
  id is its deduplication id and its group. A batch's messages are handed
  to their queues' consumers, each try SQS's `ApproximateReceiveCount`,
  and settled as the verdict says: a message done is left for Lambda to
  delete; one tried again is hidden for its wait with
  `ChangeMessageVisibility`, held to twelve hours less the fifteen
  minutes a run takes at most, as SQS counts its twelve from the
  message's receipt and refuses a timeout past them, and named as a
  batch item failure; one set
  aside is sent to its queue's dead-letter queue, its name with
  `-dead-letters` after it, and then deleted. In a FIFO batch every
  message after the first failure is named as failed too, unhandled. The
  event source mapping lists `ReportBatchItemFailures`.
- **Scheduled jobs.** A job is fired by the EventBridge rule of its name,
  after a prefix, for the instant the rule's event says it fired at. A
  job that fails fails its invocation as `Moth.JobFailed`, which Lambda
  tries again; a rule that names no job fails as `Moth.UnknownJob`.
- **What it gives.** `store-dynamodb`'s store in a table, SQS as
  `moth-queue`'s sender, the files port in an S3 bucket through
  `files-s3`, each directory a marker, `egress-reqwest`'s client, the
  system's clock and its random bytes.

Its mapping is tested off the target, by stepping `aws-lambda`'s runtime
through answers a test scripted. CI builds it for the machine's own
target, and calls no AWS service.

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
`moth-queue` and `app.migrate(migrator, migrations)` of `moth-sql`, and
keeps what it adds beside the application, one value of each type, which
a host reads by its type as it sets up and never while a request is
answered; `moth-queue` keeps the consumers of its queues so, and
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
  answered `404`, and one routed for other methods alone `405`, with an
  `Allow` that names them, `HEAD` beside `GET`. A `HEAD` is answered by
  its `GET` where it has no route of its own, with no body. A `.` or `..`
  segment, encoded or not, matches no route.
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
  headers, as the `http` crate holds them, or the headers as `http`'s
  received ones, for a verifier.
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
  the body passes a bound), `too_large` (413), `media` (415), a body
  that is not of the type the handler reads, `unfit` (422), a JSON body
  that is not of the application's type, `unverified` (as below),
  `unnamed` (500), a handler that asks for a parameter its route does
  not name, `unwritten` (500), an answer that cannot be written as JSON,
  and `unhooked` (500), a handler that asks for a webhook's delivery on a
  route that verifies none. Each names a parameter and never a value the
  request wrote, and explains itself as a problem.
- A feature crate's refusal, `moth-auth`'s among them, passes through the
  same: the crate hands the core a refusal of its own kind and status,
  its sentence, its component's reason for the log, the headers its
  answer carries, such as a challenge, and how it explains itself. It is
  answered as `about:blank` or under the code the application names for
  it, which names one by the crate's own value, and logged as a refusal.

## The pipeline

Each part is on by default, and an application takes out any it does not
want by its name (`problems`, `request_ids`, `logs`, `body_limit`, and so
on for each part below):

- **Problems.** Every error answers as an RFC 9457 problem through
  `problem`. A handler's own problem answers under its code, with the
  status its code declares and a `Retry-After` where it gives a wait. A
  refusal answers under the code the application names for it, or else
  as `about:blank`, the status's reason its title, the refusal's sentence
  its detail and its kind beside it. Without the part, each answers by
  its status alone. A problem's document is the one `problem` writes of
  it, and a refusal's of `about:blank` is written through `json`'s
  quoting.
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
- **Auth.** Bearer tokens checked by `token`; sign-in by OAuth and OpenID
  Connect through `oauth` and `webhook`'s ID tokens; passkeys through
  `webauthn`; sessions in a cookie of `http`'s, with a CSRF check on every
  request that changes something.
- **Guards.** CORS; an Origin and DNS-rebinding guard; an inbound rate
  limit over the store (P9.96).
- **Streams and connections.** A response streamed as server-sent events
  through `sse`, and a connection upgraded to a WebSocket through
  `socket`, on a host that holds a connection.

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
given once with its runner. It reads the arguments it is
handed, as no crate of Moth reads a process's own, runs the command they
name, and answers what the command came to as text and a code, which
`main` writes and ends with; so it reaches no runtime, and builds for
both wasm32 targets.

- **Its commands.** Each is offered where it has something to act on:
  `serve`, where the program was given a host's serving, which it hands
  the application to, and which runs where the program is named no
  command; `routes`, each route's method and template; `jobs`, each job
  and the next instant it is due at, and `job NAME`, one job run once
  for the instant `--at` gives in RFC 3339 or for the clock's now, where
  the application has jobs; `migrate run`, `migrate status` and
  `migrate repair VERSION --undone` or `--done`, each with `--history`
  to name one list, where the application keeps lists; and each of the
  application's own, a `clap` command and a function of the context and
  what `clap` read. The names `serve`, `routes`, `jobs`, `job`,
  `migrate` and `help` are the program's whether it offers them or not:
  a command of the application's named or aliased as one is refused as
  `reserved`, and one named as another of its own as `repeated`.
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

Its tests drive a program over the core's application and the kit's
fakes, and its migrations over SQLite in memory.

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
  refused by its number, never by what it holds.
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
try. The handler answers that the work was done, that it failed in a way
that may pass, naming its wait or not, or that it never will; a handler
whose work was a request answers as `pace` decides whether that request
would be sent again. An application adds a consumer for each queue with
`app.queue`, a queue's name taken once, and a host reads the consumers
it was given and hands each batch its queue delivers to its consumer.

A message that failed in a way that may pass is tried again after
`backoff`'s doubling wait, spread at random, or after the wait it named.
It is set aside after its last try, and at once where it never will
pass, cannot be read as its queue's message, or names a wait longer than
its queue waits, and it keeps the reason it was set aside. A queue tries
each message five times, half a minute apart at first, unless it says
otherwise.

A message is delivered at least once on every host. Its id names the
work and not the sending: a message sent twice under one id is handled
once, by the table where the queue is one, and through a mark kept in the
store's `Kv` where the host's queue cannot tell. Each mark is listed under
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
holds. Messages are claimed in the order they are due and handed over in
the order they were sent, but two consumers handle their batches at
once, so the table is not first in, first out.

## Workflows

`moth-workflow` runs work in steps that survives a restart. A workflow
is a name, the type of its input, and a body, an async function of its
steps and its input. An application keeps its workflows with
`app.keep_workflows`, or `app.run_workflows` on a host without
workflows of its own, and starts an instance of one through its host's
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
together one runs an instance. Each run takes the lease under a name of
its own, the runner's and a random draw, so that two runs of one runner
never both hold an instance, and a runner that stopped and started
again waits for its last run's lease to lapse, and has the lapse
counted. The runner reads the instance again once it holds the lease,
and renews the lease by compare and swap, one renewal at a time for
steps that run at once, before each step's work, before each record and
before it writes what the run came to: a step that outlasted the lease
is recorded where nobody took it over, and a runner whose lease was
taken over records nothing more and leaves the instance to the runner
that took it, which does the step that was under way again. A run that
finds a step recorded first goes on with that record. One that stopped
with the lease leaves it to lapse, and an instance whose runners
stopped three times in a row fails. An instance that came to its end
leaves a mark under its id, so that it is not started again, and lets
go of its steps; one that failed is kept apart from the open ones, with
its steps, and its id taken, until it is forgotten. A runner whose
record moved on as it wrote that end takes the mark or the failure back;
one whose record is gone, let go of by a runner that took the instance
over and found that end, keeps it, as it is all that is left of the
instance. One that stopped between the two writes leaves both for the
next run, which lets the record and that start's steps go. Each start draws
a name its record and its mark keep, and its steps are kept under it,
so that letting go of one start's steps never touches another's, as an
instance forgotten and started again under its id has steps of its own.
A start writes its record before it reads whether the instance came to
its end, so that a start racing an instance's end does not run it
again; forgetting deletes the mark first, at the stamp it read, and the
steps of its start after, so that a start made meanwhile is its own. A
record names the version of its layout, and one of another version is
refused, by its run, by every pass and by its status, rather than read
as this one's.

On Workers each try of a step is a `step.do` the platform tries once,
its value carried as text, a character for each byte, and each wait a
`step.sleep`, so that the tries and the waits are the workflow's own on
every host. One Workflow holds every workflow of an application: an
instance is known there by its workflow's name and its id joined by
`_`, and its input names its workflow.

## Auth

`moth-auth` signs a client or a person in, keeps their session, and
refuses a request another site sent. Each refusal is its own kind with
its own status, handed to the core as a feature crate's refusal and
answered through the pipeline: a problem document, of `about:blank` or
under a code of the application's, with a line in the log; its sentence
names what was refused and never which check of a component's failed,
which the component's reason, kept beside it, names for the log. Every
credential is a `Secret`, and nothing prints one.

- **Bearer tokens.** A client carries a `token` made for one purpose
  under the application's keys in its `Authorization` (RFC 6750). None,
  or credentials of another scheme, is `no_bearer`, answered `401` with
  a `Bearer` challenge; a token malformed, forged, made for another
  purpose or out of its time is `bearer`, with a challenge that names it
  invalid.
- **Sessions.** A session's cookie is `__Host-session` unless the
  application names another: `Secure`, `HttpOnly`, `SameSite=Lax` unless
  the application asks for `Strict`, of the path `/` and with no
  `Domain`. It carries 256 random bits and nothing else, and the session,
  its subject, its form's token and when it was begun and last used, is
  kept in the store's `Kv` under the SHA-256 of that id. An id the store
  does not hold is refused, never begun, and so is a cookie sent twice.
  Every sign-in begins a session under a new id and ends the one the
  browser carried, whoever's it was; a session whose rights change is
  rotated alike, keeping its subject and its sign-in's time. A session
  ends once it is unused for its idle time, two hours unless the
  application says, or older than its absolute lifetime, a day unless
  the application says, and the browser keeps its cookie for what is left
  of that lifetime. Its use is written at most once a minute, or at half
  its idle time where that is shorter.
- **Requests from another site.** A request of any method but `GET`,
  `HEAD`, `OPTIONS` and `TRACE` passes where its `Sec-Fetch-Site` is
  `same-origin` or `none`, and else where its `Origin` is one of the
  application's origins. An `Origin` of another, `null`, one sent twice,
  or a `Sec-Fetch-Site` with no `Origin` is `cross_origin`, `403`. A
  request that says neither passes where it carries no session's cookie;
  one that carries a session carries its form's token, in `x-csrf-token`
  or in a form's `_csrf` field unless the application names others, or
  is `csrf_token`, `403`.
- **Sign-in at a provider.** A sign-in draws a state, a PKCE verifier,
  whose `S256` challenge is sent, and, for `OpenID` Connect, a nonce, and
  keeps them in the store, never in the browser, under a random token
  that the cookie `__Host-sign-in` names, for ten minutes unless the
  application says. The browser's answer takes them, so a sign-in is
  answered once and in the browser that began it alone: a replayed
  answer, or one taken to another browser, is `no_flow`. Its state is
  held to the one kept, and its issuer to the provider's where the
  application names it (RFC 9207); its code is exchanged with the
  verifier; and an `OpenID` provider's ID token is checked by `webhook`'s
  rules, held to the nonce kept and to the access token and the code its
  hashes name. A sign-in at an `OpenID` provider asks for the scope
  `openid` beside the application's.
- **A device's sign-in.** On a device with no browser of its own (RFC
  8628) the device code is kept in the store under a token the cookie
  `__Host-device` names for as long as the provider's codes last, and its
  page is shown the user code alone. The page asks whether the person
  has answered as often as it likes, and the provider is asked no more
  often than its interval allows, longer after it asks the device to
  slow down or is busy; its answer, a token or a refusal, takes the flow.
  A page claims its turn in the store before it asks, so that of two
  that ask at once only one asks the provider.
- **Revocation.** A token the application keeps, such as a refresh token,
  is revoked at the provider as the person signs out (RFC 7009).
- **Passkeys.** Each ceremony of `webauthn`'s, a registration or a
  sign-in, is kept in the store under a token the cookie
  `__Host-passkey` names, and the browser's answer takes it, whether the
  answer holds or not.
- **What is kept.** Every record is kept below `auth` unless the
  application names another prefix, under the SHA-256 of the token that
  names it. The store's `Kv` keeps a record until it is removed, so a
  session or a flow whose time is up is removed when it is next
  presented.
- **In an application.** An extractor does not wait, so the session and
  the bearer token a request carries are found before it is answered and
  put beside it; a handler takes them as arguments, and a request whose
  session or token was refused is answered with the refusal in its place.

## Observing

- **Health and `doctor`.** A liveness and a readiness answer, and
  `doctor`'s report of the application's config and ports, behind an auth
  guard.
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
- **Metrics.** Counters and histograms, as Prometheus text natively and
  through Analytics Engine on Workers.
- **An audit log.** Who did what to what, kept in the store.

## The contract

`moth-contract` reads each route's request and response types as a
contract in the JSON Schema subset `schema` reads (P9.74), and writes from
it an OpenAPI 3.1 document, a diff against the contract last released that
fails a change that would break a client, and a client in Rust,
TypeScript, PHP and Python through `codegen`'s emitters (P9.93).

A type a route reads or answers with implements `Typed`: its name, its
JSON Schema in `schema`'s subset, and the types it names. The core keeps
no word of a handler's types, so an application describes each route a
client calls with `describe`, after it adds the route, and an operation
that names no route of the application is refused. The contract is one
document of those types, which `schema` reads into its model. A type's
name is a type's name in all four languages, and a body or an answer is
an object, so that a client names each type it sends and a body can gain
a field without breaking one. An operation answers with one success
status, and a client takes any status from 200 to 299 as one. Two names
whose words, each in lower case, join to one text are one name, as camel
case and PHP's methods read them; a route's parameters keep one set of
names across its operations, as OpenAPI holds each path once; and no
body is read by `GET`, `HEAD` or `TRACE`, nor answered to `HEAD` or with
`204` or `205`, which carry none.

The contract is written as an OpenAPI 3.1 document of paths, JSON bodies,
the one success status, an RFC 9457 problem as every other answer, and
the types as its components. It reads back the documents it writes, so
the contract released is kept as that file.

`diff` fails a change that breaks a client: an operation removed, a body
newly read or of another type, an answer gone or of another type, a query
newly required, or a change of a type that breaks a client writing it
in a body or reading it in an answer.

A client in Rust, TypeScript, PHP and Python takes its types from
`codegen` and sends each operation through a transport its caller hands
in.

## Testing

A test host runs the whole application in the test's own process, with
`testkit`'s fakes and `cassette`'s recordings for its ports. The same
suite runs in CI against each real host, natively, in `workerd`, in Spin,
and in Fastly's and Lambda's local runtimes, so that an application
running on every host is a thing tested, not hoped for. That suite stands
where the kit's vectors stand: Moth has one language, and its promise is
one answer on every host.

## Quality

Moth is held to the kit's whole bar (SPEC 4): every line covered, no
mutant surviving and none passed over, the architecture tests, nothing
that can print a secret, and no `unwrap`, `panic!` or `#[allow]` outside
tests.

## Versions

Each crate of Moth has a version and a changelog of its own, as each
component of the kit has, and is released on the same train.
