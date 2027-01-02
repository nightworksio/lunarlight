---
name: Moth
goal: Build a whole application
---

<h1>
  <img alt="Moth" src="../brand/moth.svg" width="360">
</h1>

Moth is an application framework built from Lunarlight's components. You
declare an application once, its routes, jobs, queues, workflows, webhooks
and commands, and a host crate runs it.

| Host | Crate | Runs on |
|---|---|---|
| a native process | [`lunarlight-moth-tokio`](../../crates/lunarlight-moth-tokio/README.md) | `hyper` over `tokio`, Postgres or SQLite |
| Fetch: Workers, Deno, Node, Bun | [`lunarlight-moth-fetch`](../../crates/lunarlight-moth-fetch/README.md) | one wasm module, every port handed in from JavaScript |
| Cloudflare Workers | [`lunarlight-moth-workers`](../../crates/lunarlight-moth-workers/README.md) | D1, KV, R2, Queues, Workflows, Durable Objects |
| any host of `wasi:http` | [`lunarlight-moth-wasi`](../../crates/lunarlight-moth-wasi/README.md) | its incoming handler alone, as `wasmtime serve` runs one |
| Spin | [`lunarlight-moth-spin`](../../crates/lunarlight-moth-spin/README.md) | Spin's HTTP and cron triggers, its SQLite and key-value |
| Fastly Compute | [`lunarlight-moth-fastly`](../../standalone/lunarlight-moth-fastly/README.md) | a Fastly KV store, files in S3, dynamic backends |
| AWS Lambda | [`lunarlight-moth-lambda`](../../crates/lunarlight-moth-lambda/README.md) | a function URL, or API Gateway |
| Azure Functions | [`lunarlight-moth-azure`](../../crates/lunarlight-moth-azure/README.md) | a Function app's custom handler, its timer and queue triggers |

Moth is written in Rust only. A PHP or TypeScript application keeps its
own framework and takes the components through the extension and the
packages.

## What it is, and what it is not

- **One application, any host.** The application names no host. A host
  crate turns its own request into an `http::Request`, hands it to the
  application, and gives it the host's database, queue and clock.
- **No runtime in the core.** `lunarlight-moth` builds for both wasm32
  targets, and a handler returns `impl Future + Send`.
- **No container, no ORM, no macro you need.** You write every wire. The
  compiler checks what a handler takes of the context, and the start of
  the application the rest: a route that takes what nothing gives it is
  refused before a request is served. SQL is written by hand, and an
  application is plain builders. Two derives are an optional crate, each
  an `impl` you can write by hand.
- **Nobody has to take it.** No component of the kit names Moth
  ([ADR-0012](../adr/0012-moth-a-framework-above-the-kit.md)).

## An application

A context holds the ports the handlers use. A handler is an `async fn`
whose arguments are extractors, and the application answers each
request the host hands it.

<!-- from: crates/lunarlight-moth/src/lib.rs -->

```rust
use std::sync::Arc;
use std::task::Poll;

use lunarlight_moth::{App, Holds, Param, Parameter, Part, Refusal};

/// Where the application keeps its notes: a port a host gives it.
#[derive(Clone)]
struct Notes(Arc<Vec<String>>);

/// The application's context.
struct Context {
    notes: Notes,
}

impl Holds<Notes> for Context {
    fn part(&self) -> Notes {
        self.notes.clone()
    }
}

/// The note a path names.
struct NoteId;

impl Parameter for NoteId {
    const NAME: &str = "id";
    type Value = usize;
}

async fn show(
    Param(id): Param<NoteId>,
    Part(notes): Part<Notes>,
) -> Result<String, Refusal> {
    notes.0.get(id).cloned().ok_or(Refusal::NotFound)
}

let notes = Notes(Arc::new(vec!["Buy milk".to_owned()]));
let app = App::new(Context { notes }).get("/notes/{id}", show)?;

let request = http::Request::get("https://notes.example/notes/0").body(Vec::<u8>::new())?;
let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    return Err("a handler that answers at once answers when it is first polled".into());
};
assert_eq!(response.status(), 200);
assert_eq!(response.body(), b"Buy milk");
```

## The crates

| Crate | What it adds |
|---|---|
| [`lunarlight-moth`](../../crates/lunarlight-moth/README.md) | the router, extractors, the pipeline, guards, health, jobs, webhooks, streams and sockets, `TestHost` |
| [`lunarlight-moth-sql`](../../crates/lunarlight-moth-sql/README.md) | migrations run as an application starts, over [`lunarlight-sql`](../../crates/lunarlight-sql/README.md), and the database answered to the application's other hosts |
| [`lunarlight-moth-queue`](../../crates/lunarlight-moth-queue/README.md) | the consumers of an application's queues, over [`lunarlight-queue`](../../crates/lunarlight-queue/README.md) |
| [`lunarlight-moth-workflow`](../../crates/lunarlight-moth-workflow/README.md) | an application's workflows, kept for its host, over [`lunarlight-workflow`](../../crates/lunarlight-workflow/README.md) |
| [`lunarlight-moth-webhook`](../../crates/lunarlight-moth-webhook/README.md) | the webhooks an application sends, over [`lunarlight-webhook-sender`](../../crates/lunarlight-webhook-sender/README.md) |
| [`lunarlight-moth-auth`](../../crates/lunarlight-moth-auth/README.md) | a request's session, bearer token and policies as a handler's arguments, over [`lunarlight-signin`](../../crates/lunarlight-signin/README.md) |
| [`lunarlight-moth-otel`](../../crates/lunarlight-moth-otel/README.md) | a span per request and job, metrics, Prometheus |
| [`lunarlight-moth-contract`](../../crates/lunarlight-moth-contract/README.md) | each route described in a [`contract`](../components/apps.md#contract): OpenAPI, typed clients, and a check against the released one; a body held to its type and its rules |
| [`lunarlight-moth-files`](../../crates/lunarlight-moth-files/README.md) | a directory served by its grants, over [`lunarlight-files`](../../crates/lunarlight-files/README.md) |
| [`lunarlight-moth-mcp`](../../crates/lunarlight-moth-mcp/README.md) | an application's tools for assistants, over the Model Context Protocol |
| [`lunarlight-moth-spa`](../../crates/lunarlight-moth-spa/README.md) | a built single-page app served beside the application's routes, over [`lunarlight-spa`](../../crates/lunarlight-spa/README.md) |
| [`lunarlight-moth-locale`](../../crates/lunarlight-moth-locale/README.md) | the language of whoever sends a request, for handlers, refusals and problems |
| [`lunarlight-moth-testkit`](../../crates/lunarlight-moth-testkit/README.md) | a session begun for a test, which a request of the test host is made as |
| [`lunarlight-moth-cli`](../../crates/lunarlight-moth-cli/README.md) | the same application as a command-line program |
| [`lunarlight-moth-derive`](../../crates/lunarlight-moth-derive/README.md) | optional derives of `Named` and `Typed`, each an `impl` written by hand otherwise |

## The pages

- [Getting started](getting-started.md): a minimal application on a
  native process, and its first test.
- [A first API](tutorial.md): the project `moth new` writes, from the
  command to a deployed endpoint.
- [Routing and handlers](routing.md): routes, extractors, answers,
  refusals, the pipeline, guards and health.
- [Forms and uploads](forms.md): a form's fields read into a type, and
  a form in parts with its files.
- [Redirects and files](redirects-and-files.md): a redirect that leads
  only where the application chose, and a file with its name and ranges.
- [Large bodies](large-bodies.md): a body read, and an answer written, a
  piece at a time.
- [Uploads and downloads](files.md): a link by which a client writes or reads
  one file.
- [The hosts](hosts.md): tokio, Workers, Spin, Fastly, Lambda and Azure
  Functions.
- [A host of your own](own-host.md): an application served on any other
  runtime.
- [Auth](auth.md): sessions, CSRF, bearer tokens, access tokens, access
  keys and policies.
- [Sign-in](sign-in.md): passwords, links, a provider, passkeys, a second
  factor, and what a person is sent.
- [Mail](mail.md): a mailer over SMTP or a provider's API, a mail of
  your own, and the notices of sign-in.
- [Tools for assistants](tools.md): functions an assistant calls over the
  Model Context Protocol, and who may call them.
- [An app in the browser](app.md): a built single-page app beside your
  routes, and the policy of its page.
- [The reader's language](languages.md): pages, mails, refusals and problems
  in the language a request asks for.
- [Queues](queues.md), [workflows](workflows.md) and [SQL](sql.md).
- [Webhooks](webhooks.md): events sent to your subscribers, signed and
  tried again, and deliveries to you, verified.
- [From an ORM to SQL](from-an-orm.md): finding, filtering, relations,
  N+1, transactions, pages and factories, each as a statement.
- [Events and sockets](streams.md): server-sent events and the
  WebSocket upgrade.
- [Contracts and clients](contracts.md): OpenAPI and generated clients.
- [Commands](commands.md): the application as a command-line program.
- [Observing](observing.md): logs, traces and metrics.
- [Testing](testing.md): `TestHost`, a request written part by part, an
  answer's checks, the fakes, and the hosts' shared suite.

The specification is [moth.md](../spec/moth.md), and each host's is in
[moth-hosts.md](../spec/moth-hosts.md).
