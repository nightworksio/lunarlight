# The hosts

A host crate runs the application. It turns its own request into an
`http::Request`, hands it to `App::answer`, and gives the application
what the platform has. The application names none of it.

## What each host gives

| Host | Store | SQL | Queue | Scheduled job | Connection held |
|---|---|---|---|---|---|
| a native process, `moth-tokio` | Postgres or SQLite | Postgres, SQLite | a table in the database | a timer | yes |
| Cloudflare Workers, `moth-workers` | D1, a Durable Object | D1 | Workers Queues | a cron trigger | in the isolate, and in a Durable Object |
| Spin, `moth-spin` | Spin's key-value store | Spin's SQLite, or Postgres | a table, polled at each cron tick | Spin's cron trigger | no |
| Fastly Compute, `moth-fastly` | a Fastly KV store | none | none | none | no |
| AWS Lambda, `moth-lambda` | DynamoDB | none | SQS | an EventBridge rule | no |

What a host does not have fails the build, not the first request. An
application that asks for a queue on Fastly does not compile there, and
neither does one with a stream or a socket on a host that holds no
connection: that is an `App<C, Held>`, and such a host takes an `App<C>`.

A host answers in the application's place only where the application
cannot, with its status alone: `503` where it did not start, `400` where
the request cannot be handed to it. A body that breaks off is the
application's own refusal, `broken`.

## A native process

[`lunarlight-moth-tokio`](../../crates/lunarlight-moth-tokio/README.md)
serves HTTP/1.1 and HTTP/2 on one port with `hyper`, keeps its data in
Postgres or a SQLite file, fires jobs on a timer and polls queues from a
table. [Getting started](getting-started.md) runs one.

It stops on `SIGTERM` or ctrl-c: no new connection, and the requests
under way get the configured grace before they are cut.

## Cloudflare Workers

[`lunarlight-moth-workers`](../../crates/lunarlight-moth-workers/README.md)
builds the application once per isolate from the Worker's `env`. The
context takes its bindings from `env`, each by its name:

<!-- from: crates/lunarlight-moth-workers/src/lib.rs -->

```rust
use std::error::Error;

use lunarlight_moth::App;
use lunarlight_moth_workers::d1::D1;
use lunarlight_moth_workers::{Console, Env, Worker, serve};

/// What the application's handlers use, as this host gives it.
struct Context {
    notes: D1,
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

## Spin

[`lunarlight-moth-spin`](../../crates/lunarlight-moth-spin/README.md)
runs the application as a Spin component. Spin makes an instance for each
request and each tick, so `export!` builds the application each time:

<!-- from: crates/lunarlight-moth-spin/src/lib.rs -->

```rust
use lunarlight_moth::{App, RouteError};
use lunarlight_moth_spin::Host;

fn app(host: &Host) -> Result<App<()>, RouteError> {
    App::new(()).log(host.log()).get("/hello", || async { "hello" })
}

lunarlight_moth_spin::export!(app);
```

Jobs and queues run on Spin's cron trigger, which `spin.toml` binds to the
component:

```toml
[[trigger.cron]]
component = "app"
cron_expression = "0 * * * * *"
```

## Fastly Compute

[`lunarlight-moth-fastly`](../../standalone/lunarlight-moth-fastly/README.md)
is a workspace of its own. Fastly starts the program for each request, so
`serve` builds the application, answers the one request and ends:

<!-- from: standalone/lunarlight-moth-fastly/src/lib.rs -->

```rust
fn application() -> Result<App<Context>, Box<dyn std::error::Error>> {
    let store = Fastly::open("sessions")?;
    let sessions = FastlyKv::overwrite_protection_unproven(store, SystemRandom);
    let http = egress::client(Policy::STANDARD.outward(Outward::NamesUnchecked))?;
    let context = Context { sessions, http, clock: SystemClock };
    Ok(App::new(context).get("/", home)?)
}

fn main() {
    serve(application);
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
    let ended = serve(|name| std::env::var(name).ok(), Policy::STANDARD, |_host| async {
        let app = App::new(()).get("/hello", hello)?;
        Ok::<_, Box<dyn std::error::Error>>(Lambda::new(app)?.rules("notes-")?)
    });
    eprintln!("{ended}");
    ExitCode::FAILURE
}
```

## One suite for every host

Each host passes the same suite, `vectors/moth/hosts/`, run against one
application, `lunarlight_moth::conformance`, in `TestHost` and in each
real host. [Testing](testing.md) says how.

The specification is [moth-hosts.md](../spec/moth-hosts.md).
