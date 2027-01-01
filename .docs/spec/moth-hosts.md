# Lunarlight — specification, Moth's hosts

Part of [Moth's specification](moth.md), which says what an application
is made of; this part says each host it runs on, and what each gives it.

| Host | Crate | A request arrives through | Store | SQL | Queue | Scheduled job | Connection held |
|------|-------|---------------------------|-------|-----|-------|---------------|-----------------|
| A native process | `moth-tokio` | `hyper` | `store-postgres`, `store-sqlite` | postgres, sqlite | a table in the SQL store | a timer | yes |
| Fetch: Workers, Deno, Node, Bun | `moth-fetch` | a `Request` of Fetch, handed in from JavaScript | what the JavaScript hands in | what the JavaScript hands in | none | the JavaScript's timer, by `run(job, at)` | no |
| Cloudflare Workers | `moth-workers` | `worker` | `store-d1`, `store-durable-object` | D1 | Workers Queues | a cron trigger | in the isolate, and in a Durable Object |
| Any host of `wasi:http` | `moth-wasi` | `wasip2`'s wasi-http | none | none | none | none | no |
| Spin | `moth-spin` | `wasip2`'s wasi-http | `store-spin` | Spin's SQLite, or a Postgres server Spin reaches | a table in the SQL store, polled at each tick of the cron trigger | Spin's cron trigger | no |
| Fastly Compute | `moth-fastly` | `fastly` | `store-fastly-kv` | none | one it keeps in its store, polled after each answer | none | no |
| AWS Lambda | `moth-lambda` | `aws-lambda`'s runtime | `store-dynamodb` | none | SQS | an EventBridge rule or schedule | no |

A host answers a request itself only where the application cannot, and
answers each such case alike, with its status alone, as the core's
`Unserved` says: `503` where the application could not be built or did
not start, or where its answer would hold one connection more open than
the host may, `400` where the request cannot be handed to it, and `500`
where its start or its answer waited for what nothing on the host wakes.

Every host hands a request over with `App::answer_from`, its head and its
body as a `HostBody` that says how the runtime reads one. The application
reads the body whole or hands it to its handler piece by piece.

A request whose head was read and whose body broke off is one the
application answers: a body the `HostBody` could not read is refused. The
refusal, `broken` (400), carries the request's id and its CORS as any other
does, as [Moth's requests](moth-requests.md#a-body-that-was-not-read) say.

A native process, a host of `wasi:http` and one over Fetch wait a bounded
time for a body too, the time of `Limits::reading`, and a late one is
`late` (408).

How connections are bounded is a native process's own to say, as it owns
its sockets: the number of them, their times and the version of HTTP. On
every other host the platform holds the connection, and none of these
settings is there to be given and ignored.

A host gives the application what it has and says what it has not: an
application that asks for a SQL database on Fastly fails to build, by a
missing implementation of the port, not at its first query. So does one that
holds a connection, an `App<C, Held>`, on a host that holds none, which
takes an `App<C>` alone. One that keeps a consumer, a workflow or a job no
host of its kind runs [does not start](moth-wiring.md#what-a-host-runs).

A host with no queue of its own polls one the application keeps itself, a
`Backlog` of [`queue`](l3-work.md), in a table or in a key-value store. One
in a process's memory, which a stop empties, is a native process's alone: it
writes a line at `warning` as it starts. Workers and Fastly refuse it at the
start, as the next event may reach another process.

Each host turns its own request into an `http` crate `Request` and a `Response` back into its
own, through `lunarlight-http`'s conversion (P9.94), and does nothing else
to it.

So every host admits a request alike: the application's admissions, a
bearer token or a session of `moth-auth`'s among them, run inside
`App::answer` once its guards let the request past and a route is found
for it that reads what they find, and a host admits nothing of its own.

Each host's conformance serves doctor's report behind a bearer token of
`moth-auth`'s, signed in HMAC under a key the test holds. It is refused
`401` with no token, with one under another key, of another purpose or
past its time, and answered to the operator's. On Workers, a session kept
in D1 is answered until its lifetime is up, and a Durable Object's socket
opens to a bearer token alone.

CI builds each host crate for the target it runs on, which the
architecture table names beside it: a native process and Lambda on the
machine's own, Workers on `wasm32-unknown-unknown`, a host of `wasi:http`
and Spin on `wasm32-wasip2`, and Fastly Compute on `wasm32-wasip1`.

## What packs an answer

| Host | An answer is packed by |
|---|---|
| A native process | the application |
| Cloudflare Workers | Cloudflare's edge, by its own rules, so the application packs none |
| A runtime of Fetch, `moth-fetch` | the application, unless the runtime says it `packs` |
| A host of `wasi:http` | the application |
| Spin | the application |
| Fastly Compute | the application: Fastly packs what a service sends only where it asks, with `X-Compress-Hint` |
| AWS Lambda | the application: neither a function URL nor an HTTP API packs |

The edge of Cloudflare knows nothing of what an answer holds. A page that
holds a secret beside what a client sent says `Cache-Control: no-transform`
there, which the edge leaves as it is. An answer its handler packed is sent
as it is on every host.

A proxy or a cache in front of any host that packs on its own is the
application's to know, which takes the part `compression` out.

## What streams a body

| Host | A body is read, and an answer sent, piece by piece |
|---|---|
| A native process | yes |
| Cloudflare Workers | yes, in the isolate and in a Durable Object |
| A host of `wasi:http` | yes: each read and each write waits in the host |
| Spin | yes, as on any host of `wasi:http` |
| Fastly Compute | yes, as on Spin |
| AWS Lambda | no: an invocation is handed over and answered whole |

A host that streams says `Runs::streams`. On any other, an application
with a route that takes a `BodyStream` or an `AnswerStream` does not start.

No host of `wasi:http`, Spin among them, has a timer, nor has Fastly. On a
host of `wasi:http` a wait for a client ends at the time of `Limits::reading`
or `Limits::writing`, which hold a body read or an answer sent whole as
well. On Fastly the time is asked of the clock at each piece, so a body whose
client sends nothing more is ended by the platform.

Fastly has no setting for that. What bounds it is the longest a request may run,
[two minutes, and one on a trial
account](https://docs.fastly.com/products/compute-resource-limits), whatever
`Limits::reading` says. A client that sends a little at a time is held to both.

An answer that broke off is an error of `hyper`'s body on a native
process, an aborted stream on Workers, and a body dropped unfinished on a
host of `wasi:http` and on Fastly.

An answer that says its length arrives with that `Content-Length` on every
host that streams. A client that takes nothing of one is let go of at the time
of `Limits::writing`: a native process ends its connection in HTTP/1.1, and
leaves it to the connection's life in HTTP/2, where others share it. On Fastly
such a client is the platform's to end.

## Where files are kept

| Host | `Files`, `StagedFiles` and `OpenedFiles` | A link to one file |
|---|---|---|
| A native process | `Host::files`, a directory of the machine | `GrantedLinks`, which `moth-files` serves |
| Cloudflare Workers | `Env::r2`, an R2 bucket | `R2Links`, or `GrantedLinks` where an upload is held to a size |
| A host of `wasi:http` | `Host::files`, a bucket of S3's | `S3Links` |
| Spin | `Host::files`, a bucket of S3's | `S3Links` |
| Fastly Compute | `files-s3` over `egress-fastly`, a bucket of S3's | `S3Links` |
| AWS Lambda | `Host::files`, a bucket of S3's | `S3Links` |

Each is a value the application's builder is handed and puts in its context.
A handler takes it by its type, so one the context does not hold fails to
build. `S3Links` signs nothing for a service that is not S3's own.

A file in pieces that nobody finished is swept from a scheduled job. On Fastly
Compute, which has none, a lifecycle rule of the bucket does it.

## When a job is missed

A job by a cron expression and one by an interval are dealt with alike, and
each run is handed the instant it was due at.

| Host | A run outlasts the next instant | The host slept or was down | Two processes at once |
|---|---|---|---|
| A native process | the instants it covered are passed over; two runs never overlap | slept: one run, for the last instant missed, and with no database for the instant it waited for; down: none | one of them runs it, by the ledger of their database; with none, each runs it |
| Cloudflare Workers | the next firing runs beside it | none for a firing that never came | one firing, one run |
| Spin | the next tick runs beside it | one run, for the last instant missed | one of the ticks runs it |
| AWS Lambda | the rule fires beside it | EventBridge's to say | one event, one run |

A native process reads its clock again each minute while it waits. Where the
clock leaps ahead and a job fires by it, the job's next instant is after that
one, even once the clock is set right: a job never runs twice for an instant,
and so may wait as long as the clock was ahead. A restart ends the wait.

On Lambda the EventBridge rule of the job's name has the schedule, and the
application's own is not read: an interval is written there as a rate, whose
instants EventBridge counts from the rule and not from the epoch.

## A job of a moment

A job of `App::schedule_at` runs at the moment the application names, which
the host asks for each time it looks: `App::moment` for one job, or
`App::moments_due` for each whose moment has come. Where the moment named
has come, the job runs for it, and `Fired::due` is that moment. A moment a run
left where it was runs again at the next look. A host that runs no job
refuses to start the application, as it refuses one of a schedule.

| Host | It looks | Two processes at once |
|---|---|---|
| A native process | once it starts, once a run ended, and once a minute; it waits for a moment sooner than that | one of them runs it, by the ledger of their database; with none, each runs it |
| Fetch, `moth-fetch` | `next()` names the job at its moment, or a minute from now where that is sooner; `run` runs it where its moment came | each runs it |
| Cloudflare Workers | at each firing of the trigger of every job | one firing, one run |
| Spin | at each tick | one of the ticks runs it |
| AWS Lambda | at each event of the rule of its name | one event, one run |
| Azure Functions | at each invocation of its timer's function | one invocation, one run |
| Any host of `wasi:http`, Fastly Compute | never: the application does not start | |

The core's `next_look` is the rule a host that keeps a timer looks by, so the
native process and the timer of `fetch.js` look alike. A moment named sooner
meanwhile runs within a minute of it, or at it where a `Wake` of the job names
it, and one a run left where it was runs a minute later, not over and over.

## A job an answer wakes

A handler's answer may carry a `Wake`, the name of a job and the instant it is
to run at, a job that is done may answer one, and so may the work a handler, a
job or a chat session left. The host takes it and fires
the job then, where it can wait; one that cannot runs nothing, has the
application log a warning that names the job, and says so in its documentation.

| Host | A `Wake` | It is lost |
|---|---|---|
| A native process, `Host` | held in the ledger's `lunarlight_wakes` before the answer is sent; at its instant one of the processes that share the database runs it | where it could not be written, or a run that took it is cut |
| A native process, `Server` | kept in memory, run at its instant | as the process ends, and named in its notes at a stop |
| Azure Functions | as `Server`, in the handler's process | as the platform ends the process |
| Fetch, `moth-fetch` | handed to `wake(job, at)`, whose promise is waited for before the answer is sent; where none is, run at its instant within `waitUntil` | where `wake` could not keep it; where none is, as the runtime ends |
| Fetch, a Durable Object of `object.js` | kept in the object's storage before the answer is sent, and run by its alarm | where it could not be written, or failed seven times |
| Cloudflare Workers | run at its instant within the event's `waitUntil` | as the isolate ends |
| Spin | held in the ledger before the answer is sent; run at the first tick at or after its instant | where it could not be written, or the component has no cron trigger |
| Any host of `wasi:http` | not run: the component waits for no instant past its answer | always |
| Fastly Compute | not run: a program ends once its answer is sent | always |
| AWS Lambda | not run: the function is frozen once it answered | always |

- **Every instant is kept.** Two wakes of one job are each run, and a later one
  takes no earlier one's place. Two of one instant are one where a host keeps
  them, in a native process, on Spin and in a Durable Object of `object.js`.
- **An instant that has passed** is run at once, for the instant it was left at;
  one far ahead is waited for, the clock read again on the way.
- **A run does what each wake that has come asks for**, where a host keeps them,
  as a wake says no more than a job and an instant. Those that came meanwhile
  are one run, for the last. A job due by its schedule or its moment as well
  runs once, for that. So a job of a moment woken at that moment runs at it and
  once, and two processes that share a database run it once between them: the
  claim of either takes the other away in one transaction.
- **Left work** has its wake kept before it counts as done, by a host that runs
  one. Work that was cut, panicked or was stopped leaves none.
- **At most once.** A run that fails, or is cut as its process ends, is not run
  again for its wake, and wakes nothing. A job of a moment is run again at the
  next look, for as long as its moment stays where it was.
- **Again, in a Durable Object** of `object.js`: a job that fails, or whose
  object was let go of as it ran, is run again after two seconds and then after
  waits that double, six times at most, as the platform fires an alarm whose work
  failed. So it runs at least once, and may run twice.
- **So many.** A job has at most 1,024 wakes waiting in a ledger, a native
  process or a Durable Object of `object.js`, and one more is not kept, which the host logs. A host with a ledger
  lets go of those of a job the application has not, a day after they came.
- **A stop** begins no run. The wakes `Host` holds wait for the next process.

A runtime of Fetch keeps an isolate going for a bounded time after its answer,
so a job whose instant is further off than that is cut with no word, and each
wake is a run of its own. One that must run then is set where the platform keeps
it: a Durable Object's alarm, which `object.js` of `moth-fetch` keeps every wake
by, the earliest first, or a job of the schedule.

The shared suite asks it of each host that runs one at its instant, through
`conformance::waking` and the suite's `waking`, and `wakingLeft` for left work.

## Work a handler leaves

A handler that takes a `Leave` holds a place, and leaves a piece of work in
it to be done once its answer is written. `App::later` bounds how many
pieces may be left and not yet done. A request past the bound is answered
`503`, of the kind `busy`, with a `Retry-After`. The shared suite asks it of
every host, through `conformance::later`.

Each piece is started among the work after the answer, `App::afterwards`, and
cut at its deadline by the timer the host handed the request over with, as
`App::answer_from` takes one. Its last argument is told `Undone::Late` where
the deadline cut it, `Undone::Panicked` where it panicked, and
`Undone::Stopped` where its host stopped first. Once it stopped, no place is
taken, in a request or outside one.

- **As many at once as the application says.** `Later::at_once` bounds how many
  run beside each other, in one process or isolate. The others wait in the order
  they were left, hold their places, and have their deadlines counted from their
  turns.
- **Each ends alone.** However a piece ends, its place is let go of and the
  pieces beside it go on. What a panic said is a line of the application's log.
  The shared suite asks it of each host whose process unwinds, by
  `panickedLater`.
- **A WebAssembly build unwinds nothing.** On Workers, a host of `wasi:http`,
  Spin and Fastly a panic ends the instance, so no piece is told and none beside
  it goes on. A Workers isolate that goes on after one keeps the place taken.
- **Outside a request**, a job or a chat session leaves work through a
  `Leave::new` that `App::leaving` handed the application, in the same places.
  Its host starts it with the work after the answers.

| Host | It starts | A stop |
|---|---|---|
| A native process | as soon as it is left, through `App::left` and `App::leftover` | after the grace and the last work after the answers, each piece is named in the notes and told, within five seconds |
| Fetch, Cloudflare Workers | within `waitUntil`, after the answer | none is told: the deadline, below the thirty seconds a Worker is let run, ends it |
| Any host of `wasi:http`, Spin, Fastly Compute | after the answer is sent | where the work waited for what nothing wakes, each piece is named in a line and told, before the instance ends |
| AWS Lambda | after the answer, before the next invocation | none: the function waits for each piece |

A request a host hands over by `App::answer`, as a test may, carries no
timer, and a handler that takes a `Leave` is refused as unwired. An
application with such a route that was handed no `Later` does not start.

## A host of an application's own

The kit has a host for the seven platforms above and no other. On another
runtime an application serves itself, through the core's `handover`, which
`moth-workers`, `moth-wasi`, `moth-spin` and `moth-lambda` are written over
too. `hyper` and Fastly hand over the `http` crate's own types, and need none
of it.

On a runtime of `wasi:http`, the shared host crate `moth-wasi-http` does what
every host of components does alike: a request of the incoming handler
answered by the application, its answer sent and finished, and then the work
after it, before the handler returns. A host there is that crate and what its
platform gives beside it, so no host names another.

On a runtime of Fetch, the shared host crate `moth-fetch-handler` does what
every host there does alike: the application started once for an isolate or
a process, a `Request` read into it and its answer written back as a
`Response`, whole, as events or piece by piece, the host's own answer and its
lines, and the ports JavaScript hands in. A host there is that crate and what
its runtime gives beside it, so no host names another.

- `Received` is a request as plain values: a method, a whole URL or the parts of
  one, and headers as bytes or as Fetch's texts. A request with no `Host` gains
  one of the authority it was sent to, without a login. What is no request is
  `method`, `target` or `field`, and is answered `400`.
- `TrustedHeaders` names the header a runtime says a request's client in, and
  its scheme. It names none by default. A client that can write a header named
  there chooses its own address or scheme.
- `Sent` is an answer as plain values. It has no body where its status has none.

An answer with no body announces no length: that of a `HEAD`, and a `204`, `205`
or `304`. A host of `wasi:http`, Spin among them, holds a body to a
`Content-Length` and fails such an answer.
Workers, `hyper` and Lambda are handed the length as the application wrote it.

The test host's cases are asked of such a host too, in the core's own tests.
The guide is [A host of your own](../moth/own-host.md).

## The client of a request

| Host | Its client is |
|---|---|
| A native process | the address that connected |
| Cloudflare Workers | `CF-Connecting-IP`, which the edge writes over a client's own |
| A host of `wasi:http` | nobody: `wasi:http` names none beside a request |
| Spin | `spin-client-addr`, which Spin writes over a client's own |
| Fastly Compute | the address Fastly says connected to its edge |
| AWS Lambda | the `sourceIp` of the event |

Where a proxy the application runs stands in front, every client is that
proxy. The application names it with
[`App::trusting`](moth-requests.md#the-client-behind-a-proxy), on whichever
host it is served. A native process is also told by its environment, in
`TRUSTED_PROXIES` and `FORWARDED_HEADER`: one without the other is refused.

One connection of a proxy's carries the requests of many clients, so the
client of each request is read anew.

On Workers, a request another Worker sends over a service binding does not
pass the edge, and carries what that Worker put in it.

## A native process

`moth-tokio` serves an application from a process that keeps running,
over `hyper` on `tokio`.

- **Its database, by configuration.** An address names it, read from
  `DATABASE_URL` where the process reads its settings, as `store`'s
  `Address` reads one: `postgres://` or `postgresql://` for
  `store-postgres`, `sqlite:` or `sqlite://` and a path for a file of
  `store-sqlite`'s, and `sqlite::memory:` for a database in memory. A
  SQLite address with options after a `?` is refused, as a file opened
  otherwise than it says would be a surprise found later. The
  application names the host's store and not the backend, so one build
  runs over either, chosen where it is deployed. The address is a
  secret: an error names it, and never quotes it.
- **Its settings beside the application's.** `Config::read` asks for each
  through the `Reader` of [`settings`](l1.md) that the application asks for
  its own, so one error tells of every one that is missing or wrong.
- **Where it listens.** `LISTEN`, a whole address, or else `PORT`, at
  every address of the machine; `127.0.0.1:8080` without either.
- **Listeners beside it.** `beside` takes a `Beside` for each: the
  application on another address, `Beside::app`; a redirect of plain text,
  `Beside::redirect`, `308` to an origin of `ToTls` and never to a host the
  request names but none of them; or an application of its own,
  `Beside::other`, such as the health routes alone. The first two share the
  places of the process's connections. The last has sixteen of its own, so
  that a probe is answered in a full process. One that cannot be listened on
  ends the start.
- **TLS of its own.** Behind the `tls` feature, off by default, for a process
  with no proxy in front: `Tls`, over `native`'s server and its aws-lc. The
  certificate and its key are read from two files, again each minute, or
  handed over, and another is shown from the next handshake on. Files that
  changed are shown once two readings a second apart agree. One that cannot
  be read leaves the one there is, and a warning says so.
- **A handshake is bounded as a head is.** It has the time of `head`, in its
  connection's place, and a stop does not wait for it. A client is offered
  HTTP/1.1, and HTTP/2 only where `Protocols` names it.
- **A client's certificate.** `Tls::clients` asks for one, needed or not, by
  the application's own authorities alone. A handler takes it as a
  `ClientCertificate`, and a client that showed none is answered `403`.
- **What it gives.** The database behind `store`'s `Sql` port and a `Kv`
  over it, `egress-reqwest`'s client for requests and `egress-tokio`'s
  for connections, both held to one egress policy, the files below a
  directory through `files-std`, each call done on `tokio`'s threads for
  blocking work, the system's clock and its random bytes, which each
  request's id is drawn from, and a timer on `tokio`'s.
- **Its connections.** Each is served in HTTP/1.1, in plain text where a
  proxy in front of the process ends TLS. HTTP/2 is spoken on the same port
  where `Protocols` names it, with how many requests one connection may
  have under way. A connection may be let go of after one request.
- **The body.** As `App::taken` reads one: none where its
  `Content-Length` announces more than the limit, and one byte past the
  limit otherwise. A body that breaks off, or is not written as HTTP
  writes one, is the application's to refuse, as `broken`, and one not
  whole in its time, as `late`, after which a connection of HTTP/1.1
  closes.
- **Held connections.** A stream of events is written as it is
  published, chunked, its heartbeat on `tokio`'s timer, and ends when the
  process stops. A WebSocket is upgraded to in HTTP/1.1, as RFC 8441's
  over HTTP/2 is not offered, and served by the host on the upgraded
  connection: it reads a frame only when the work asks for one, so the
  client's own connection holds it back, pings a socket gone silent and
  lets go of one that answers none, and closes each `1001` when the
  process stops, within its grace.
- **Jobs.** Each of the application's jobs is fired by a timer at each
  instant its schedule fires, the wall clock read again once a minute at
  least, so that a clock set right or a machine that slept moves a run by
  no more than that. Two runs of one job never overlap: a run that
  outlasts the time to the next instant passes over those it missed. A
  start step lays out `ledger`'s tables, `lunarlight_cron` among them, and writes in
  each job it does not know, so that a table that cannot be is a start
  that failed. At each instant the process takes the job in the ledger,
  and runs it where it claims the run, for the last instant the job
  missed; where the ledger cannot be read or written that is noted, and
  the run falls to the next instant. A job of a moment is taken in the
  ledger as its moment comes, and where a run left the moment where it
  was, a minute later again.
- **Queues.** Where the application consumes a queue, or was handed one
  to send to, the queues' table is laid out by the last of its start
  steps, so that a table that cannot be is a start that failed. A queue
  it consumes is polled for as long as it serves: at once
  again where a poll claimed a whole batch of a queue, and after a pause,
  a second unless it is set, otherwise.
- **With no database.** `Server` serves an application and opens nothing:
  the same connections, bounds and scheduled jobs, each run by each
  process that serves it. It polls the queue it
  is handed with `Server::queue`, in a key-value store or in its memory.
  Handed none, an application that consumes a queue does not start.
  Without the crate's `host` feature, on by default, neither SQLite,
  Postgres nor the outgoing clients is compiled.
- **Stopping.** On `SIGTERM` or `SIGINT` it accepts no connection, begins
  no job and no poll, and gives the requests, the jobs and the poll under
  way a grace, twenty seconds unless it is set, before it cuts them. What
  the application keeps to do once it has answered, such as a mail or
  spans to send, is done after, for what is left of the grace and five
  seconds more: a process takes up to its grace and five seconds to stop,
  which an orchestrator's wait before it kills it is to cover.
- **What it says.** A line of its own where it listens, where a job or a
  poll panicked, a poll failed or a claim ran out before its verdict, and
  where it stopped, each through a redactor, on the standard error unless
  it is given a sink. A run or a poll that panics ends itself alone. The
  application's own lines go where the application names.
- **A panic.** The application answers it `500`, and its connection goes
  on. A build with `panic = "abort"` ends the process instead.
- **A bot's session beside it.** Behind the `gateway` feature, off by
  default, `gateway::serve_discord` and `gateway::serve_slack` serve a
  driven session of `gateway`'s to its handler until a stop the process
  hands them is done, or the handler stops it. Discord's is then
  suspended, and the place another session takes it up from answered;
  Slack's is ended, every socket closed. A stop while the session waits
  loses nothing; one while the handler works cuts that work short.

Its tests serve it on a listener of the machine and ask it with clients
of HTTP/1.1 and HTTP/2. CI runs its queues against a Postgres server of
the job's own, as `store-postgres`'s suite.

### Its bounds

`Connections` holds how a native process keeps its clients' connections.
Each number has a default, so a server nobody tuned is a bounded one, and
each is the application's code to set and no variable of the environment.

| Setting | Default | At the bound |
|---|---|---|
| `most` | 512 connections | the next one waits to be accepted, or is closed, as `full` says |
| `full` | `Full::Waits` | `Full::Closes` closes what finds no place, and keeps `loopback` places |
| `held` | 256 streams and WebSockets | one more is answered `503`, `crowded` |
| `per_client` | none | a connection more is closed, a proxy's request answered `429`, `crowding` |
| `head` | 30 seconds to send a head, or idle between two requests | closed, with no answer |
| `body` | 30 seconds for the whole body | `408`, `late`, then closed |
| `stalled` | 30 seconds in which a write makes no progress | closed |
| `life` | 5 minutes | the request under way is answered, then closed |
| `rest` | 100 milliseconds after an accept that failed | the next accept |

- **One place each.** A connection takes its place before it is accepted
  and gives it back however it ends: by its answer, an error, a panic or
  a cut. A WebSocket keeps the one its request had.
- **A full process makes newcomers wait.** The operating system holds
  them, so a burst is answered late and not refused. A stream or a
  WebSocket is refused, as nobody can say when one will end.
- **Or it closes them, where it says so.** With `Full::Closes` a connection is
  accepted first and closed where no place is free, before a byte is read: one
  that waited would hold up every one behind it, whoever made it.
- **Places kept for the machine itself**, `loopback` of them beside `most`, and
  as many again for an application aside. They are for a peer in `127.0.0.0/8`
  or `::1`, as the socket says it and never a header. Such a connection takes
  another place where those are taken, and is held to neither `per_client` nor
  `held`.
- **A proxy on the same machine has the machine's address.** One
  `App::trusting` names has none of the places kept. One it does not name takes
  them for each of its clients, so such a process keeps none.
- **What is held open outlives `life`.** Both the end and the cut that
  follows a grace wait until the connection holds no stream. A client
  that is gone is found by `stalled`, the heartbeat and the pings.
- **A line for each bound, once a minute at most.** Accepts that failed,
  a full process and streams refused are each said with a count where it
  tells more, as a client could otherwise fill the log.
- **A limit for each client, off by default.** `PerClient`, `places`'s, says
  how many places one may hold. A client is an IPv4 address, or a network of IPv6, a
  `/64` unless its length is set. What it holds is its connections, those of
  a stream and a WebSocket among them. One more is closed as it is accepted,
  before a byte is read or TLS begins.
- **Behind a trusted proxy a request takes the place.** A connection of a
  proxy the application trusts is not counted. Each request on it is, for
  the client the proxy names, until it is answered, or what it is answered
  piece by piece, its stream or its WebSocket ends. One more is answered
  `429` before its body is read.
- **What a proxy asks for itself takes no place**: a request without the
  header it names clients in. One that has the header, and names nobody that
  can be read, counts for the proxy, as its client may have broken it.
- **The log names who was refused.** A line at `warning`, once a while,
  holds the last one's address, or the network of an IPv6 one, as an
  operator cannot block a client it is not told.
- **The clients remembered are bounded too**, 16,384 unless it is set,
  before one is added. Only a client that holds a place is remembered, and
  one past the bound is refused.
- **Which of the two to use.** A process that clients reach themselves sets
  `PerClient`, as nothing else stops one that keeps connecting from taking
  each place. Behind a proxy the proxy's own limit comes first: it refuses
  before a request costs this process anything, and it alone bounds how
  slowly a client reads. An address the application does not know for a
  proxy's would hold all of its clients to one's places.

## Fetch

`moth-fetch` runs an application as one module of
`wasm32-unknown-unknown` that Cloudflare Workers, Deno, Node and Bun each
serve, through `web-sys`'s `Request`, `Response` and streams. It names
nothing of any runtime's, and is `moth-fetch-handler` with every port handed
in from JavaScript.

- **Ports handed in.** The JavaScript hands in one object of ports, and
  the module reads each by a member: `fetch` and `connect` for egress,
  held to a policy; `vars`, and `secret(name)`, whose answer is waited
  for where it is a promise; `sql(kind)` and `kv(kind)`, of which the
  application makes the adapter of that kind; `ai`, `streams` and any
  other by its name. A port that is not handed in is `Unbound`, which
  names it and no value.
- **Sockets of Node, Bun and Deno.** `sockets.js` holds `connect`, in the
  shape of `cloudflare:sockets`', over `node:net` and `node:tls`. Turned to
  TLS in place, it goes on over TLS with a trusted certificate that names
  the host, or the connection is ended: bytes received and not read, a read
  that waits and a handshake that fails each end it. `outward(app)` is a
  `connect`, and a `fetch` for Node and Deno, that reach addresses out on
  the internet alone, by `egress`'s rules, which the module exports as
  `mothPublic`. A host is looked up once, refused where any of its
  addresses is internal, and connected to at one of those, which is judged
  again once connected; `fetch` does so at each redirect. In Bun that
  `fetch` refuses every request by name, as it is not known that Bun's
  `node:http` sends over the connection it is handed. An application takes
  both `fetch`es as ports of their own names, by `Ports::http` and
  `Ports::http_named`.
- **A request sent again** waits for the first by the runtime's `setTimeout`,
  and work that is `finishing` goes on with the promise of its answer. It alone is
  handed to `given.waitUntil` before it begins, by the `Lasting` beside its
  request, as a Worker cuts a request whose client hung up. A Worker that hands
  in no `waitUntil` is told so once, by an error on the console.
- **An object's one alarm.** A class that extends the one of `object.js` may
  use the alarm too. The wakes set it only for sooner than it is, and never
  clear it, and its `alarm` answers the jobs it ran and when the next wake is
  due.
- **One application for each set of ports.** `host(app, ports)` of
  `fetch.js` is one, made by the class `Moth` the module exports, and the
  JavaScript keeps it: a Worker calls it once for its isolate, and a
  Durable Object with a database of its own once for itself. The first
  event builds the application from the ports and starts it; the events
  that arrive while it starts wait for that start, and one that fails
  leaves nothing started, so that the next event tries again.
- **Requests.** As on a Worker: a request's method, URL and headers become
  an `http` crate `Request`, and a body is read as far as the application
  reads one, one byte past its limit at most. `given.client` is who sent
  it, where the runtime says; a Worker trusts `CF-Connecting-IP` instead.
  A WebSocket is answered `500`, `Unserved::Unheld`, as Fetch has no way
  to hold one.
- **How the runtime serves.** An edge that does more than Fetch asks says
  so by two more members of the ports. `packs: true` is one that packs
  what it sends by the client's `Accept-Encoding` and rewrites that header
  first, as workerd does, so the application packs nothing. `pipe(length)`
  makes a pipe that sends a body of that length with its `Content-Length`,
  as workerd's `FixedLengthStream` does, for an edge that sends a stream
  of no length of its own in chunks. Without either, the application
  packs its own answers and a body goes through Fetch's `TransformStream`.
- **Work after an answer.** It is handed to `given.waitUntil`, and where
  none is handed in to one that writes what the work threw to the
  console.
- **A job an answer or a job wakes.** It leaves a `Wake`, a job's
  name and an instant. It is handed to `given.wake(job, at)`, and where
  none is handed in the job runs at its instant within `waitUntil`.
- **Scheduled jobs.** `jobs()` names each job with its period in
  milliseconds where it has one, `next(after)` the one due first,
  `run(job, at)` runs one for its instant and then the work after it,
  and `every()` of `fetch.js` runs each at its instant by `setTimeout`.
- **Limits.** `limits()` answers `{ body, connections, read, held }`, the
  body limit in bytes and the times in milliseconds, which the
  JavaScript keeps to as `node.js` does. A request has thirty seconds to
  arrive and a connection is held five minutes at most unless the host is
  told otherwise, as a native process gives each and as `StreamBounds`
  holds a body that goes by in pieces, so no client holds one for ever.
- **A panic.** It traps, and the runtime throws. What it said is a line on
  the console first, through the rules of every application the module
  started, as [the core has it](moth-requests.md).

## Cloudflare Workers

`moth-workers` runs an application as a Worker on
`wasm32-unknown-unknown`, through the `worker` crate's bindings to the
runtime and the kit's Workers adapters.

- **One application for each isolate.** The Worker's crate hands
  `serve!` the function that builds the application from the Worker's
  `env`, and the crate's `worker.js` is the Worker's main module. The
  first event an isolate takes builds the application and awaits its
  start; the events that arrive while it starts wait for that start, and
  one that fails leaves nothing started, so that the next event tries
  again. The runtime hands each event to an exported function and nothing
  from one to the next, so the started application is kept by the module:
  the one state of the process in Moth, read in one place.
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
- **A trigger of a job's own.** `Worker::cron` names the job a trigger fires
  by the text the deployment writes the trigger with. That trigger runs that
  job for its own instant, and the trigger of the rest passes the job over,
  so no job is run by two. A name that is no job's, or that has a trigger
  already, is refused as the Worker is built.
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
  the first error after. A body that is no event is set aside at once,
  kept as its letter's data, and a batch of a queue no consumer reads is
  retried whole.
- **A queue it keeps itself.** `Worker::polling` names one, in D1 or in a
  key-value store, for a Worker without Workers Queues. Each firing of the
  cron trigger polls it once the jobs ran, as many rounds as it is given. A
  poll that fails has the firing throw.
- **Workflows.** The application's workflows run on Cloudflare's
  Workflows, one Workflow of the class `Flow` for them all: each try of
  a step a `step.do`, tried once by the platform, and each wait a
  `step.sleep`, as [Workflows](moth.md#workflows) says. A run that
  stops throws, and the platform ends its instance as errored; one
  stopped by a `step.do` or a `step.sleep` that threw throws the
  platform's own error again, which the platform deals with as it deals
  with any of its own. What a run cannot read it waits for, and so does an
  instance of a workflow the Worker has not, each wait a `step.sleep`, with a
  line on the console written in a `step.do`, so once. The
  platform's retry of a step is not used for it, as it calls the same version's
  work again.
- **Held routes.** A route of `App::events` or `App::socket` is held in
  the isolate that answered it, for as long as the runtime keeps the
  request: a stream through a `TransformStream` whose writer is fed as
  the events are published, its heartbeat on the runtime's timer, and a
  socket through a `WebSocketPair` whose server end the work is handed,
  its messages held in an inbox of the route's most bytes in all, which
  closes it `1009` where more than that waits for the work. The isolate holds no hibernation for them; a room
  that outlives a request is a Durable Object's.
- **Connections.** A request the Worker names a Durable Object for is
  sent on to that object of the class `Held`, where the application's
  connections open a WebSocket, held through the runtime's hibernation
  API and found again by its tags, or a stream of events, or leave it to
  the application to answer. A stream is the one the application's route
  of `App::events` answers, through its router, so an application
  writes a stream the same way in the isolate and in the object: the
  object keeps a `Publisher` of it, found again by its tags, and holds it
  open until its client goes or the object lets go of it. A socket's
  messages and its close are handed to the connections with the object,
  which finds the sockets of a tag and the publishers of its streams.
  A socket is opened past the router, so it runs the application's
  guards first, and the admissions `Connections::wiring` names, through
  `App::admit`, and is answered by the refusal where a guard refuses it;
  the connections' `admits` then says whether the request, with who
  opened it beside it, may open the socket, `Ok` unless the application
  says, and a refusal of theirs is answered through the pipeline by
  `App::refuse`. A stream and an answer pass the guards and the admissions
  in the router.
  The class answers the transactions
  of `store-durable-object`, so that a Worker reaches the object's
  database.
- **Calls to an object.** A `Calls` names what an object is asked and what
  it is answered, each a message of `queue`'s, and what the object does.
  `Env::calls` and `Worker::calls` are its two ends, held to the one type.
  A call is made once, and `Uncalled` says where it stopped: not reached, so
  that it may have been done, failed as the application said, or for a
  failure of a later version the caller does not know, refused, or answered
  with what is no reply.
- **Two versions of a Worker.** While one is rolled out, a Worker and an
  object of two versions call each other. An answer only gains members and
  kinds of failure, and a test keeps the answers of the first version. A
  reason crosses cut short, so that a failure is never too long to be read,
  and taken for a reply that was. An application reads a new call or reply in one deployment and
  writes it in the next.
- **An object's alarm.** An object has one, set or moved by
  `Object::wake_at` or `wake_after`, a millisecond from now at the least,
  read by `wakes_at` and cleared by `wake_never`. It outlives the object's
  stay in memory, and never fires before its instant.
  Its work is an `Alarm`'s, done at least once. A failure that may pass has
  the platform fire it again, two seconds later and then twice as long each
  time, six times at most; one that names its wait sets the alarm anew; and
  one that will never pass ends it. After the last retry no alarm is left,
  which a line on the console says.
- **A bot's session in an object.** Behind the `gateway` feature, off by
  default, `DiscordGateway` is an `Alarm` that holds a Discord bot's
  session in the object. Each time it fires it sets the next for
  `GATEWAY_EVERY` from then, a minute unless told, before anything else.
  Where the object holds a serving that runs, that is all; where it holds
  none, as one let go of and made again holds none, it begins one beside
  the object's other work, from the place kept in the object's storage
  or afresh. So it holds whether or not an object with only an outbound
  socket stays in memory.
- **What a serving keeps.** Each place a handled dispatch moves the
  session on to is kept under `lunarlight-gateway/discord`, a line for
  its version, its sequence number, its address and its id. A serving
  whose driver asked for no wait that ends within a minute of now is
  taken as cut off, and one begun since stops at its next event and keeps
  nothing. A session the handler stopped is suspended and kept; one that
  stopped, as where Discord refused the token, forgets its place and is
  said on the console.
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
  `400` where the request is no `http` request;
  `426` where a WebSocket is opened for a request that asks for no
  upgrade; and `500` where a binding the request is sent on through is
  missing, or where the application answered with a connection the host
  was not handed to hold. A body that broke off is the application's to
  refuse, and a line on the console says so.
- **A panic.** It traps, and the platform answers the request with an
  error page of its own, a `500`. What the panic said is a redacted line on
  the console first. An isolate that goes on holds what the panic left in
  its memory.

Its mappings are tested off the target. CI builds an example Worker,
serves it in workerd under Miniflare over D1, two queues and a Durable
Object, fires its cron trigger, and asks it over HTTP and over a
WebSocket:

- a stream and a socket in the isolate, and the same stream in the object;
- a socket's page of another site, refused;
- a tally of the object's, asked by typed calls, whose alarm is set, moved
  and cleared, and fires again once its work failed;
- a room of the object's, whose socket's text reaches its streams until it
  lets go of them.

## Any host of `wasi:http`

`moth-wasi` runs an application as a component of `wasi:http`'s proxy world,
over `wasip2`, with nothing of a platform's own, as `wasmtime serve` runs
one.

- **What it imports.** The incoming handler it exports, the outgoing handler,
  `wasi:cli`'s environment, and what the standard library takes beside them:
  the clocks, randomness, the standard streams and `wasi:filesystem`'s
  preopened directories, where a configuration and its files are read. No
  database, key-value store or trigger.
- **One instance, one request.** The host makes an instance of the component
  for each request, so `export!` builds the application from the component's
  function each time, awaits its start and answers the request.
- **Requests.** As on Spin: a request's method, scheme, authority, target and
  fields become an `http` crate `Request`, with a `Host` field of its
  authority where it has none. A body is read one byte past the limit at
  most, and not at all where its `Content-Length` announces more. One that
  cannot be read is answered `400`.
- **No client.** `wasi:http` names none beside a request, and no header's
  word is taken, so no `Peer` is there.
- **After the answer.** The answer is sent and its body finished. Then the
  work the application does once it has answered is done, before the handler
  returns, and a line says where it was cut.
- **What it runs.** The work after an answer, and bodies read and answers
  written piece by piece. An application with a job, a queue's consumer or
  a workflow does not start.
- **What it gives.** The component's environment as secrets, `egress-wasi`'s
  client over the outgoing handler, the files port in a bucket of S3's over
  that client through `files-s3`, the system's clock and its random bytes.
- **What it answers itself.** As on Spin, with no configuration to read.
- **A panic.** It traps, the instance ends, and the host answers `500`. What
  the panic said is a redacted line on the standard error first.
- **What it stands on.** What it does with a request is `moth-wasi-http`'s:
  `noting_panics`, `started`, `answer`, the `Exchange` it makes and `send`s,
  `worked`, and the lines it writes. What it hands the application and what
  it runs are its own.

Its lines, how much of a body is asked for, and what it runs are tested off
the target. CI builds the application every host is held to as a component,
serves it with `wasmtime serve`, and asks it the hosts' suite as a host that
names no client.

## Spin

`moth-spin` runs an application as a Spin component, over `wasip2`'s
`wasi:http` and the world of Spin's cron trigger, which it binds with
`wit-bindgen` as the kit's Spin adapters bind their host's.

A request is answered through `moth-wasi-http`, as on any host of
`wasi:http`: what follows of requests, answers, the work after them and
panics is that crate's, with Spin's header on the client beside it.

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
- **No connection held.** The instance ends when its entry returns and
  `wasi:http` upgrades no request, so `export!` takes an `App<C>`.
- **No executor.** Spin answers each call of the component before it
  runs on, so the start, the answer and a tick are each polled until they
  are done, and one that waits for what nothing in the component wakes is
  a fault rather than a wait.
- **Its configuration.** The host reads no environment: `export!` names a
  function of the component's own beside the one that builds it, whose
  future answers the `Config` the host is opened with, as a native process
  is handed one. It says how long SQLite is waited for, the certificate
  authority of the Postgres server, and how the queues are polled.
- **Its settings.** The component's environment, or Spin's variables, which
  a vault may keep: `Variables` is `secret`'s port over them. Spin names a
  variable in lower case, so the setting `DATABASE_URL` is `database_url`,
  and a name no variable has is a fault told with the rest.
- **Its database.** `Config::read` asks for `DATABASE_URL` through the
  `Reader` that reads the application's own settings: a Postgres server, `postgres://…`, or a SQLite
  database of Spin's, `sqlite:` and its label. One that is not set is
  refused, and Spin's own SQLite is named as any other, `sqlite:default`,
  there or by the application.
- **Scheduled jobs and queues.** Spin's cron trigger calls the component
  on the manifest's schedule, on every instance of Spin that runs it. A
  tick runs each job whose schedule fired after the instant `ledger`'s
  table `lunarlight_cron` holds for it: the tick that moves that instant on, in
  one `UPDATE` held to the instant it read, runs the job, once, for the
  last instant it missed; a job the table does not know yet runs from its
  next instant on. The tick then polls the queues the application
  consumes from `queue`'s table, a batch at a time, again while a
  whole batch was due, as many rounds as its configuration allows. A
  component handed a queue in a key-value store of Spin's, by
  `Host::kv_queue`, has that polled in the table's place. The
  trigger is told what broke, each by its name alone.
- **What it gives.** The database through `store-spin`, a queue of
  `queue`'s in its table, `egress-wasi`'s client, Spin's key-value
  stores through `store-spin`, the files port in a bucket of S3's over
  that client through `files-s3`, the system's clock and its random bytes,
  which each request's id is drawn from as well.
- **What it answers itself.** A status alone, and a line on the standard
  error, through the application's redactor or, where there is no
  application, one of the rules that ship: `503` where the configuration
  could not be read, or the application could not be built or did not
  start; `400` where the request is no `http` request; and `500` where
  the start or the answer waited. A body that broke off is the
  application's to refuse, with such a line as well.
- **A panic.** It traps, the instance ends, and Spin answers `500`. What
  the panic said is a redacted line on the standard error first.

Its mapping and its tick are tested off the target, the tick over SQLite
in memory. CI builds an example component, serves it with two instances
of Spin at once and their cron triggers, over Spin's SQLite and over a
Postgres server, and asks it over HTTP.

## Fastly Compute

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
  so nothing waits: the start and the answer are each polled once. For
  the same reason it holds no connection, and `serve` takes an `App<C>`.
- **Its settings.** `Stores` is `secret`'s port over a Config Store and a
  Secret Store the service is linked to, read through the one `Reader`. A
  setting in both is refused, a store that does not answer is not made up
  for by the other, and a name neither can hold, of more than 255 characters
  or of others than letters, digits, `.`, `_` and `-`, is told with the rest.
- **Its queue.** Compute has no queue and no timer. A `Service` made with
  `Service::polling` hands a batch of the queue it keeps in its KV store to
  the application's consumers once each answer is sent, so a message waits
  for the next request. Fastly does not promise that one writer wins, so the
  queue is a `KvQueue::shared`, and two requests may be handed one message.
- **What it gives.** `store-fastly-kv`'s store over a KV store the service
  is linked to, `egress-fastly`'s client, the files port in a bucket of
  S3's, such as Fastly's Object Storage, over that client through
  `files-s3`, the system's clock, and its random bytes, which each
  request's id is drawn from as well.
- **What it answers itself.** A status alone, and a line on the standard
  error that names no value of the request, through the application's
  redactor or, where none was started, one of the rules that ship: `503`
  where the application could not be built or did not start, its step
  named and its error withheld; `400` where the request's URL is no URI;
  and `500` where the start or the answer waited. A body that broke off
  is the application's to refuse, with such a line as well.
- **A panic.** It traps, the run ends, and Fastly answers `500`. What the
  panic said is a redacted line on the standard error first.

Its mapping is tested off the target. CI builds an example service,
serves it in Viceroy over an empty KV store, and asks it over HTTP.

## AWS Lambda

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
  request the `http` crate cannot hold is answered `400`. Lambda answers
  an invocation whole, so `Lambda::new` takes an `App<C>`, and no
  connection is held.
- **Queues.** A Moth queue is the SQS queue of its name, after a prefix,
  and a message is sent as the event `queue` writes; on a FIFO queue its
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
  later message of a failed message's group is named as failed too,
  unhandled, and those of other groups go on. The
  event source mapping lists `ReportBatchItemFailures`.
- **Scheduled jobs.** A job is fired by the EventBridge rule of its name,
  after a prefix, for the instant the rule's event says it fired at. A
  job that fails fails its invocation as `Moth.JobFailed`, which Lambda
  tries again; a rule that names no job fails as `Moth.UnknownJob`.
- **Scheduler's schedules.** A job is fired alike by the schedule of its name
  in EventBridge Scheduler, whichever group it is in, by the event Scheduler
  sends where its target names no input: one from `aws.scheduler`. One that
  names an input sends that instead, which is no scheduled event.
- **An event of the program's own.** One that is none of these goes to the
  function `Lambda::otherwise` names, and the work after the answers is done
  after it too. Where none is named it fails as `Runtime.UnhandledEvent`.
- **What it gives.** `store-dynamodb`'s store in a table, SQS as
  `queue`'s sender, the files port in an S3 bucket through
  `files-s3`, each directory a marker, `egress-reqwest`'s client, the
  system's clock and its random bytes, which each request's id is drawn
  from as well.
- **A panic.** One of a handler is answered `500` by the application, and
  the process goes on. One of a job or a consumer ends the process, and
  Lambda starts it again.

Its mapping is tested off the target, by stepping `aws-lambda`'s runtime
through answers a test scripted. CI builds it for the machine's own
target, and calls no AWS service.

## Azure Functions

`moth-azure` runs an application as the custom handler of a Function
app. A custom handler is a native process the Functions host starts and
forwards to, on the port `FUNCTIONS_CUSTOMHANDLER_PORT` names. It is
served over `moth-hyper`, as a native process is, and opens nothing.

- **Requests.** `host.json` sets `enableForwardingHttpRequest`, so a
  client's request reaches the handler as it was sent, under the route
  prefix, `/api` unless `host.json` says otherwise. The application
  answers it whole, as the Functions host sends an answer whole, so the
  handler starts no application that streams.
- **Invocations.** Every other trigger is a `POST` to the path of its
  function's name, `/<name>`, of a JSON object of `Data` and `Metadata`.
  It is answered with `Outputs`, `Logs` and `ReturnValue`, a status other
  than `200` failing it. The route prefix alone keeps a client off that
  path, so an application with a job or a queue is not served where the
  prefix is empty, a parameter, or the name of one of them, and the error
  says what to change. An application with neither is served under any.
- **The route prefix.** No trigger and no header names it to a handler. It is
  read where the Functions host reads it: the setting
  `AzureFunctionsJobHost__extensions__http__routePrefix`
  [over](https://learn.microsoft.com/en-us/azure/azure-functions/functions-host-json#override-hostjson-values)
  `host.json`, in `AzureWebJobsScriptRoot` or the directory the handler is
  started in, and `api`
  [where neither names one](https://learn.microsoft.com/en-us/azure/azure-functions/functions-bindings-http-webhook#hostjson-settings).
  A `configurationProfile` of a custom handler takes that default away. A
  setting's name is read whatever its case, with `__` or `:` between its parts.
- **A prefix that is not known.** Where `host.json` is there and cannot be
  read, is no JSON, comments aside, or is not found and nothing says where it is, the
  handler does not serve unless `Azure::route_prefix` names the prefix.
- **Scheduled jobs.** A timer's function fires the job of its name. The
  job is handed the last instant of its own schedule from an hour before
  `Metadata.sys.UtcNow` to a second after it, or that instant itself
  where it names none there. A job that fails is answered `500`, its
  words naming the job and not the fault. The timer of a job of a moment is
  a look: the job runs for its moment where that has come by `UtcNow`.
- **Queues.** A queue's function hands `Data.message` to the consumer of
  the queue of its name, its try `Metadata.DequeueCount`. A message done
  is answered `200`, and the Functions host deletes it. One tried again
  is answered `500`, and is handed over again once its visibility
  timeout is over: a handler cannot set the wait.
- **Set aside.** A message set aside is answered `200` with its dead
  letter in the output `aside`, a queue binding to `<queue>-poison`, where
  the Functions host also puts one it gave up on. One that is no event is
  set aside at once under `Metadata.Id`. `maxDequeueCount` is as many
  tries as the consumer gives.
- **What it gives.** The system's clock and its random bytes, which each
  request's id is drawn from. The application brings its own store.
- **A panic.** One of a handler is answered `500` by the application,
  and the process goes on, as a native process's does.

Its invocations are tested off Azure, in-process. CI builds it for the
machine's own target, and asks it the shared suite over HTTP, as the
Functions host forwards a request. `deploy/` holds a Function app's
`host.json` and a `function.json` of each kind of trigger.
