# The hosts

A host crate runs the application. It turns its own request into an
`http::Request`, hands it to `App::answer`, and gives the application
what the platform has. The application names none of it.

On any other runtime, write [a host of your own](own-host.md).

## What each host gives

| Host | Store | SQL | Queue | Scheduled job | Connection held |
|---|---|---|---|---|---|
| a native process, `moth-tokio` | Postgres or SQLite | Postgres, SQLite | a table in the database | a timer | yes |
| Fetch, `moth-fetch`: Workers, Deno, Node, Bun | what the JavaScript hands in | what the JavaScript hands in | none | the JavaScript's timer, or a Worker's cron trigger | no |
| Cloudflare Workers, `moth-workers` | D1, a Durable Object | D1 | Workers Queues | a cron trigger | in the isolate, and in a Durable Object |
| any host of `wasi:http`, `moth-wasi` | none | none | none | none | no |
| Spin, `moth-spin` | Spin's key-value store | Spin's SQLite, or Postgres | a table, polled at each cron tick | Spin's cron trigger | no |
| Fastly Compute, `moth-fastly` | a Fastly KV store, not for sign-in | none | [one it keeps itself](queues.md#a-queue-without-a-database) | none | no |
| AWS Lambda, `moth-lambda` | DynamoDB | none | SQS | an EventBridge rule or schedule | no |
| Azure Functions, `moth-azure` | none | none | Azure Storage queues, through a queue trigger | a timer trigger | no |

What a host does not have fails the build, not the first request. An
application that asks for a SQL database on Fastly does not compile there,
and neither does one with a stream or a socket on a host that holds no
connection: that is an `App<C, Held>`, and such a host takes an `App<C>`.

What a type cannot say, the start does. An application that keeps the
consumers of its queues, its workflows or a job on a host that runs none
does not start: it is refused `unrun`, with what the host leaves undone.
[What a host runs](../spec/moth-wiring.md#what-a-host-runs) lists each.

A host answers in the application's place only where the application
cannot, with its status alone: `503` where it did not start or the host
holds as many streams and sockets as it may, `400` where the request
cannot be handed to it. A body that breaks off is the application's own
refusal, `broken`, and on a native process one that is late, `late`.

## A native process

[`lunarlight-moth-tokio`](../../crates/lunarlight-moth-tokio/README.md)
serves HTTP/1.1 with `hyper`, keeps its data in Postgres or a SQLite
file, fires jobs on a timer and polls queues from a table.
[Getting started](getting-started.md) runs one.

It stops on `SIGTERM` or ctrl-c: no new connection, and the requests
under way get the configured grace before they are cut.

### Its settings and yours

`Config::read` takes the `Reader` that reads your own settings, so every one
that is missing or wrong, the host's or yours, is told in one error as the
process starts:

<!-- from: crates/lunarlight-moth-tokio/src/config.rs -->

```rust
let mut from = Reader::new(secrets);
let host = Config::read(&mut from).await;
let key = from.needed("API_KEY").await;
from.finish(|| Ok(Self { host: host?, key: key? }))
```

Spin's `Config::read` does the same.

### Without a database

`Server` serves an application and opens nothing for it. Scheduled jobs
run; a job an answer wakes is kept in memory, and lost where the process ends
before its instant. An application that consumes a queue does not start:

<!-- from: crates/lunarlight-moth-tokio/src/listen.rs -->

```rust
use lunarlight_moth::App;
use lunarlight_moth_tokio::{Server, listen_address};
use lunarlight_secret::EnvSecrets;
use lunarlight_settings::Reader;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secrets = EnvSecrets::from_env();
    let mut from = Reader::new(&secrets);
    let listen = listen_address(&mut from).await;
    let listen = from.finish(|| listen)?;
    let app = App::new(()).get("/hello", || async { "hello" })?;
    Server::new().serve(app, listen).await?;
    Ok(())
}
```

A command that serves this machine opens its page with
[`lunarlight-open`](../components/web.md#open), once it listens.

Take the crate with `default-features = false` to leave SQLite, Postgres
and the outgoing clients out of the build.

### Its bounds

The server is bounded before you tune it. `Connections` holds the
numbers, on `Config::connections` or given to a `Server`:

<!-- from: crates/lunarlight-moth-hyper/src/connections.rs -->

```rust
let mut connections = Connections::new();
connections.held = 400;
connections.body = Duration::from_secs(120);
let server = Server::new().connections(connections);
```

| Setting | Default | Change it when |
|---|---|---|
| `most` | 512 connections at a time | the process may open more than 1,024 files |
| `full` | one that finds no place waits | whoever runs the process reaches it beside its clients |
| `held` | 256 streams and WebSockets | the application is mostly these; raise `most` too |
| `per_client` | no limit | clients reach the process with no proxy in front |
| `head` | 30 s to send a head, or idle | your proxy keeps idle connections longer |
| `body` | 30 s for a whole body | you raise `Limits::body`; a body [read in pieces](large-bodies.md) has bounds of its own |
| `stalled` | 30 s with nothing read | clients pause for longer |
| `message` | 2 min to write one of a WebSocket's | you send more than a mebibyte at once to slow clients |
| `life` | 5 min | a handler runs for longer |
| `rest` | 100 ms after a failed accept | rarely |
| `kept` | `true` | each connection should carry one request |
| `protocols` | HTTP/1.1 alone | your proxy speaks HTTP/2 to the process |

When every place is taken, the next connection waits, unless `full` says it is
closed. One stream or
WebSocket more than `held` is answered `503`. The host's log says both.

Without `per_client`, one client that keeps connecting can take every
place. Set it where clients reach the process themselves:

<!-- from: crates/lunarlight-moth-hyper/src/connections.rs -->

```rust
let mut connections = Connections::new();
connections.per_client = Some(PerClient::new(twenty));
let server = Server::new().connections(connections);
```

A client is an IPv4 address or a `/64` of IPv6, and what it opens past its
places is closed at once. Many people may share one address, so leave room.
The log says that a client was refused, and names its address or its network,
so that you can block it: treat the log as holding who visited.

Behind a proxy, use the proxy's own limit, which costs the process nothing.
`per_client` works there too, once `App::trusting` names the proxy: each
request then counts for the client the proxy names, and one more is
answered `429`. Leave it off behind a proxy you have not named, as every
client would share one's places.

Keep places for yourself where a few clients could take every one. What does
not fit is then closed at once, so nobody waits behind them:

<!-- from: crates/lunarlight-moth-hyper/src/connections.rs -->

```rust
connections.full = Full::Closes { loopback: 8 };
```

The eight are for connections from the machine itself, beside `most`, told by
the address that connects and by no header. More than eight take places of
anybody's while there is room. `per_client` and `held` do not hold
these.

A proxy on the same machine connects from it too. Name it with `App::trusting`
and it has none of these places. One you do not name takes them for all its
clients: keep none then.

### More than one listener

`Beside` adds a listener with a task of its own, to a `Server` or a `Host`:

<!-- from: crates/lunarlight-moth-hyper/src/doors.rs -->

```rust
let health = App::new(()).liveness("/livez")?;
let probes: SocketAddr = "127.0.0.1:9000".parse()?;
// Whoever comes in plain text is sent on to TLS.
let plain: SocketAddr = "0.0.0.0:80".parse()?;
let server = Server::new()
    .beside(Beside::redirect(plain, ToTls::to("https://notes.example")?))
    .beside(Beside::other(probes, health));
```

`Beside::other` serves an application of its own, with none of your guards
and routes. It has places of its own, so a probe is answered while clients
hold every other one. `Beside::app` serves your application on a second
address.

### TLS without a proxy

Let the proxy in front end TLS where there is one. A process with none
ends it itself, with the crate's `tls` feature:

<!-- from: crates/lunarlight-moth-hyper/src/tls.rs -->

```rust
let tls = Tls::from_files("/etc/notes/chain.pem", "/etc/notes/key.pem").await?;
let plain: SocketAddr = "[::]:80".parse()?;
let app = App::new(()).get("/hello", || async { "hello" })?;
Server::new()
    .tls(tls)
    .beside(Beside::redirect(plain, ToTls::to("https://notes.example")?))
    .serve(app, "[::]:443".parse()?)
    .await?;
```

Both files are read again each minute, so whatever renews the certificate
only writes them. `Tls::new` and `Tls::show` take one from elsewhere.
Browsers speak HTTP/2 once `Connections::protocols` names it.

`Tls::clients` asks for a client's certificate, signed by an authority you
name, and a handler takes it as a `ClientCertificate`. Set `per_client` as
well, as nothing in front limits a client.

### A bot's session beside it

With the `gateway` feature, `gateway::serve_discord` serves a bot's
session beside the application, and stops it on the same signal:

<!-- from: crates/lunarlight-moth-tokio/src/gateway.rs -->

```rust
let stop = lunarlight_stop_tokio::signalled()?;
let driven = discord::Driven::new(session, host.sockets(), SystemClock, TokioTimer);
let (served, kept) = tokio::join!(host.serve(app), serve_discord(driven, &Bot, stop));
```

Discord's session is suspended as the process stops, and `kept` is the
place the next process takes it up from with `Session::resume_from`.
Keep it as you keep the token. `serve_slack` does the same for a Slack
app, whose session is ended instead.

### Behind a proxy

Behind a proxy, every request arrives from the proxy's address, and a rate
limit for each client would hold everybody to one. Name the proxies you
run and the header they write, and `Peer` is the client they name:

```bash
TRUSTED_PROXIES="10.0.0.0/8, 192.0.2.1"
FORWARDED_HEADER="X-Forwarded-For"   # or Forwarded
```

`Config::from_secrets` reads both, and neither is needed where no proxy
stands in front. On every host, `App::trusting` names them in code,
as [Guards](routing.md#guards) shows, and `trusted_proxies` answers what
a `Server`'s application hands it.

A header from any other address is never read. The proxy must add to the
header or replace it, and pass the client's `Host` on: the host it names is
not taken, so tell `App::listening`, `Csrf` and your callbacks the address
your clients reach.

## Fetch: Workers, Deno, Node and Bun

[`lunarlight-moth-fetch`](../../crates/lunarlight-moth-fetch/README.md)
builds one wasm module that each runtime of Fetch serves. It imports
nothing of any runtime's: every port is a member of the object the
JavaScript hands in, `fetch`, `secret(name)`, `vars`, `sql(kind)`,
`kv(kind)`, `ai`, `streams` and `connect`.

<!-- from: crates/lunarlight-moth-fetch/src/lib.rs -->

```rust
use std::error::Error;

use lunarlight_moth::App;
use lunarlight_moth_fetch::{Console, Fetch, Ports, serve};

/// What the application's handlers use, as this host gives it.
struct Context {
    region: String,
}

async fn home() -> &'static str {
    "hello"
}

fn build(ports: &Ports) -> Result<Fetch<Context>, Box<dyn Error>> {
    let context = Context { region: ports.var("REGION")? };
    let app = App::new(context).log(Console).get("/", home)?;
    Ok(Fetch::new(app))
}

serve!(build);
```

The crate's `fetch.js` is imported by the runtime's main module, and its
`node.js` serves the module in Node. `host(app, ports)` is one application:
call it once for each set of ports, and keep what it answers:

```text
import { readFileSync } from "node:fs";

import * as app from "./app.js";
import { host, every } from "./fetch.js";
import { listen } from "./node.js";

app.initSync({ module: readFileSync("./app_bg.wasm") });
const served = host(app, { vars: process.env, secret: (name) => process.env[name], fetch });
await listen(served, { port: 8080 });
every(served);
```

In Node, Bun and Deno, `sockets.js` holds a `connect` to hand in, which a mail
server or a database is spoken to through and which turns to TLS in place.
Where anybody else may name the place, a webhook's or a feed's, hand in
`outward(app)`'s: a `connect`, and a `fetch` for Node and Deno, that look a
name up once and reach addresses out on the internet alone.

Hand both in side by side, `{ fetch, connect, checked: outward(app).fetch }`,
and take the second with `ports.http_named("checked", policy)`.

Each request is handed in with `given`: `client`, who sent it,
`waitUntil(promise)`, which the work after its answer is handed to, and
`wake(job, at)`, which a job the answer or a job wakes is handed to. Where no
`waitUntil` is handed in, one that logs what the work threw is; where no `wake`
is, the job runs at its instant within `waitUntil`.

On a Worker, hand in `waitUntil` always: work that is `finishing` is kept going
by it where its client hangs up.

On a Worker, set a compatibility date of 2024-10-14 or later: several requests
of an isolate wait for one another, at its start and at every lock they share,
and the runtime lets them only from then on.

On a Worker, `object.js` is the class of a Durable Object that keeps the
jobs that were woken and runs each by its alarm, and `waker(env.WAKES)` the
`wake` that leaves one with it. A job that fails is run again, six times at
most, so it is one that may run twice. Your own class may extend it and share
its one alarm: `super.alarm(info)` answers when the next wake is due.

The runtime has no cron of the application's own: `jobs()` names each
job with its period, `run(job, at)` runs one, and `every(served)` runs
them all by `setTimeout`. `limits()` reads the body limit, the
connections, the time a request has to arrive and the time a connection
is held, which `node.js` keeps to: thirty seconds and five minutes
unless you set them, as a native host gives a request and a connection.

## Cloudflare Workers

[`lunarlight-moth-workers`](../../crates/lunarlight-moth-workers/README.md)
builds the application once per isolate from the Worker's `env`. The
context takes its bindings from `env`, each by its name:

<!-- from: crates/lunarlight-moth-workers/src/lib.rs -->

```rust
use std::error::Error;

use lunarlight_moth::App;
use lunarlight_moth_workers::d1::D1Sql;
use lunarlight_moth_workers::{Console, Env, Worker, serve};

/// What the application's handlers use, as this host gives it.
struct Context {
    notes: D1Sql,
}

async fn home() -> &'static str {
    "hello"
}

fn build(env: &Env) -> Result<Worker<Context>, Box<dyn Error>> {
    let context = Context { notes: env.d1("NOTES")? };
    let app = App::new(context).log(Console).get("/", home)?;
    Ok(Worker::new(app))
}

serve!(build);
```

A build that has to ask before it answers, as one that reads an OpenID
provider's metadata first, is an `async fn`. `serve!` takes it as it
takes one that answers at once, on this host and over Fetch alike.

A build that fails says why on the console only where its error is a
`Told`, whose words are written in the application's source. Any other
error may quote what was answered, and is not written.

Build it for `wasm32-unknown-unknown` and run `wasm-bindgen` over it; the
crate's `worker.js` is the Worker's main module:

```bash
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir build --out-name app target/wasm32-unknown-unknown/release/notes.wasm
```

A fuller Worker, with D1, R2, Queues, Workflows, a Durable Object's
rooms of sockets, sessions and health, is
[`examples/moth_worker.rs`](../../crates/lunarlight-moth-workers/examples/moth_worker.rs),
which CI runs inside workerd.

### A Durable Object's calls and its alarm

`Calls` names what a Worker asks an object of its own, what it is answered
and what the object does; both ends are held to it:

<!-- from: crates/lunarlight-moth-workers/examples/held/object.rs -->

```rust
impl Calls for Tallies {
    type Call = Ask;
    type Reply = Told;
```

`Env::calls` asks, and `Worker::calls` answers. `Object::wake_after` sets the
object's one alarm, or moves it, and `Worker::alarm` does its work, at least
once: an alarm whose work failed fires again.

While Cloudflare rolls a Worker out, a Worker and an object of two versions
call each other. So deploy what reads a new call or a new reply first, and
what writes it next. A reply the Worker cannot read is `CallError::Unread`: the
object did the work, so asking again may do it twice. A failure the Worker does
not know is `CallError::Unknown`: the object did not do the work.

### A bot's session in an object

With the `gateway` feature, `DiscordGateway` holds a Discord bot's session
in a Durable Object as the work of its alarm:

<!-- from: crates/lunarlight-moth-workers/examples/gateway_worker.rs -->

```rust
let sockets = lunarlight_moth_workers::sockets(policy)?;
let token = env.secret("DISCORD_TOKEN")?;
let gateway = DiscordGateway::new(token, Identify::new(intents), sockets, Bot);
Ok(Worker::new(app).alarm(gateway))
```

The alarm comes round each minute, and is set again first each time. It
finds the session served where the object stayed in memory, and takes it
up from the place it kept where the object was let go of. Discord
replays what it dispatched in between. Set the first alarm with
`Object::wake_after` from a call or a request, and clear it with
`wake_never` to stop it coming round.

The session reads nothing while your bot works on a dispatch, so **one that
takes longer than a minute may come twice**. After fifteen minutes,
unless `work_within` says otherwise, the work is dropped, a line on the
console says so, and the dispatch counts as handled. Hand longer work to a
queue or a workflow.

`SlackGateway` holds a Slack app's session in Socket Mode the same way:

<!-- from: crates/lunarlight-moth-workers/examples/slack_probe.rs -->

```rust
let app = SlackGateway::new(token, http, sockets.clone(), Desk)?
    .every(HALF)
    .work_within(MOST);
```

Hand `Worker::alarm` the one, or both as `(bot, app)`: a pair of works is
one alarm's, so one object may hold two sessions.

Each envelope is acknowledged within Slack's three seconds, and your
handler's work goes on beside the session where it takes longer. Each is
handed over once, even after the object was let go of, by a mark in its
SQLite database. So work that was cut off is not taken up again: write
down what must be done before you begin it.

Your handler has fifteen minutes for a piece of work, unless `work_within`
says otherwise. Past it the work is dropped and a line on the console says
so, as 32 pieces that never end would keep the session from reading on.

A Worker cannot ping, so a connection that died without a word goes
unnoticed until it is replaced: within the hour, or sooner with
`Settings::lasts_at_most`.

## Any host of `wasi:http`

[`lunarlight-moth-wasi`](../../crates/lunarlight-moth-wasi/README.md)
runs the application as a component of `wasi:http` and nothing more, as
`wasmtime serve` runs one. The host makes an instance for each request, so
`export!` builds the application each time:

<!-- from: crates/lunarlight-moth-wasi/src/lib.rs -->

```rust
use lunarlight_moth::{App, RouteError};
use lunarlight_moth_wasi::Host;

fn app(host: &Host) -> Result<App<()>, RouteError> {
    App::new(()).log(host.log()).get("/hello", || async { "hello" })
}

lunarlight_moth_wasi::export!(app);
```

It has no database, no key-value store and no trigger, so an application
with a job, a queue's consumer or a workflow does not start. It reads its
environment through `Host::environment`, and a configuration where the host
preopened it, as `wasmtime serve --dir` does. Outbound HTTP and files in a
bucket of S3's go through the outgoing handler.

The host names no client, so a rate limit by the client holds nobody. Once
the answer is sent and its body finished, the work after it is done before
the handler returns.

## Spin

[`lunarlight-moth-spin`](../../crates/lunarlight-moth-spin/README.md)
runs the application as a Spin component. Spin makes an instance for each
request and each tick, so `export!` builds the application each time:

<!-- from: crates/lunarlight-moth-spin/src/lib.rs -->

```rust
use lunarlight_moth::{App, RouteError};
use lunarlight_moth_spin::{Config, Host};
use lunarlight_secret::EnvSecrets;
use lunarlight_settings::Error;

async fn config() -> Result<Config, Error> {
    Config::from_secrets(&EnvSecrets::from_env()).await
}

fn app(host: &Host) -> Result<App<()>, RouteError> {
    App::new(()).log(host.log()).get("/hello", || async { "hello" })
}

lunarlight_moth_spin::export!(app, config);
```

The host reads no environment of its own. `DATABASE_URL` names the
database, `sqlite:default` for Spin's own, and one that is not set keeps
the component from starting. An application that names its database itself
answers `Config::new(Backend::sqlite("default"))`.

Settings kept in Spin's variables, which a vault may keep, are read with
`Reader::new(&Variables)`. Spin names a variable in lower case, so
`DATABASE_URL` is the variable `database_url`.

Jobs and queues run on Spin's cron trigger, which `spin.toml` binds to the
component:

```toml
[[trigger.cron]]
component = "app"
cron_expression = "0 * * * * *"
```

A job an answer wakes is kept in the database, and runs at the first tick at or
after its instant.

## Fastly Compute

[`lunarlight-moth-fastly`](../../standalone/lunarlight-moth-fastly/README.md)
is a workspace of its own. Fastly starts the program for each request, so
`serve` builds the application, answers the one request and ends:

<!-- from: standalone/lunarlight-moth-fastly/src/lib.rs -->

```rust
fn application() -> Result<App<Context>, Box<dyn std::error::Error>> {
    let store = Fastly::open("pages")?;
    let pages = FastlyKv::overwrite_protection_unproven(store, SystemRandom);
    let http = egress::client(Policy::STANDARD.outward(Outward::NamesUnchecked))?;
    let context = Context { pages, http, clock: SystemClock };
    Ok(App::new(context).get("/", home)?)
}

fn main() {
    serve(application);
}
```

**Moth's sign-in and its workflows need a store that Fastly does not give.** A
Fastly KV store may answer a read with what was there before the last write,
so a person who signed out could still be let in. Keep pages and settings in
it, and no session.

[Sign-in with no store](sign-in.md#with-no-store) keeps the session in its
cookie. Nothing can end such a session before its time is up, so read what that
costs first.

Sessions fit in a DynamoDB table that every host reaches in one region, through
[`lunarlight-store-dynamodb`](../../crates/lunarlight-store-dynamodb/README.md)
and the client `egress` gives, made by `DynamoDbKv::one_region_or_mrsc`. A
Fastly KV store in its place does not compile. The adapter takes any client by
its types, and no test runs it on Compute yet.

The service's settings are in a Config Store and a Secret Store, read through
the same `Reader`. One that is in both is refused:

<!-- from: standalone/lunarlight-moth-fastly/examples/service.rs -->

```rust
fn stores() -> Result<Stores, Unopened> {
    Stores::new().config("moth-config")?.secrets("moth-secrets")
}
```

## AWS Lambda

[`lunarlight-moth-lambda`](../../crates/lunarlight-moth-lambda/README.md)
answers a function URL's or an HTTP API's requests, and SQS and
EventBridge events, one invocation at a time. `serve` returns only when
Lambda can no longer be reached:

<!-- from: crates/lunarlight-moth-lambda/src/lib.rs -->

```rust
use std::process::ExitCode;

use lunarlight_egress::Policy;
use lunarlight_moth::App;
use lunarlight_moth_lambda::{Lambda, serve};

async fn hello() -> &'static str {
    "hello"
}

fn main() -> ExitCode {
    let ended = serve(|name| std::env::var(name).ok(), Policy::STANDARD, |host| async move {
        let app = App::new(()).log(host.log()).get("/hello", hello)?;
        Ok::<_, Box<dyn std::error::Error>>(Lambda::new(app)?.rules("notes-")?)
    });
    eprintln!("{ended}");
    ExitCode::FAILURE
}
```

An event of your own, such as work the function hands itself, goes to the
function you give `Lambda::otherwise`.

## Azure Functions

[`lunarlight-moth-azure`](../../crates/lunarlight-moth-azure/README.md)
is a Function app's custom handler. The Functions host forwards each
client's request to it as it was sent, and invokes it for each timer and
queue trigger. It listens where `FUNCTIONS_CUSTOMHANDLER_PORT` says:

<!-- from: crates/lunarlight-moth-azure/src/azure.rs -->

```rust
use lunarlight_moth::App;
use lunarlight_moth_azure::{Azure, handler_address};
use lunarlight_secret::EnvSecrets;
use lunarlight_settings::Reader;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secrets = EnvSecrets::from_env();
    let mut from = Reader::new(&secrets);
    let listen = handler_address(&mut from).await;
    let listen = from.finish(|| listen)?;
    let app = App::new(()).get("/api/hello", || async { "hello" })?;
    Azure::new().serve(app, listen).await?;
    Ok(())
}
```

A timer's function fires the job of its name, and a queue's function
hands its message to the consumer of the queue of its name. The crate's
`deploy/` holds the `host.json` and a `function.json` of each kind.
Give a job of `App::schedule_at` a timer of every minute, which looks whether
its moment has come.

Keep the route prefix, `api` by default: it keeps a client's request off
the path of an invocation. An application with a job or a queue is not served
without one, and the error says what to change. Where no `host.json` is beside
the handler, name the prefix with `Azure::route_prefix`.

## When a handler panics

A native process, Azure's custom handler and Lambda unwind, so the application answers `500` and
the next request finds everything as it was. A build with
`panic = "abort"` ends the process.

On Workers, a host of `wasi:http`, Spin and Fastly a panic ends the instance,
and the platform answers a `500` of its own. On all but Workers each request
has an instance to itself. A Workers isolate may go on with what the panic left
in its memory.

On each host, what the panic said is written through your redactor. Where a
process serves several applications, it passes through the rules of each, and is
withheld where they differ on it. To
keep a panic hook of your own, build the application with
`App::keeping_panic_hook`.

## One suite for every host

Each host passes the same suite, `vectors/moth/hosts/`, run against one
application, `lunarlight_moth::conformance`, in `TestHost` and in each
real host. [Testing](testing.md) says how.

The specification is [moth-hosts.md](../spec/moth-hosts.md), and
[moth-functions.md](../spec/moth-functions.md) that of Lambda and Azure.
