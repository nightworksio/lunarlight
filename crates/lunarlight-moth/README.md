# lunarlight-moth

Moth's core: the router, an application's context and its extractors,
the pipeline, and the entry points an application is declared with.

Moth is a framework built over Lunarlight's components, for whoever wants
one; none of the components names it. An application declares its
routes, jobs, queues, webhooks, commands, ports and config once, and a
host crate runs it natively, on Cloudflare Workers, on Spin, on Fastly
Compute or on AWS Lambda. What each host does differently is its host
crate's to know, and the application names none of it.

The core keeps the components' rules, so that it runs wherever they do:
it builds for `wasm32-unknown-unknown` and `wasm32-wasip2`, reaches no
runtime, and a handler returns `impl Future + Send`, as a component's
port does. The one outside crate its row in the architecture table lists
is `http`, whose types the router routes over.

## An application

An application is its context, the ports and the config its handlers
use, and its routes. `App::new` takes the context, and each route is a
method, a path template of `lunarlight-http`'s, and a handler: an
`async fn` whose arguments are each taken from the request or the
context. A host hands the application each request it receives, as the
`http` crate holds one, and sends the response it answers with.

```rust
use std::sync::Arc;
use std::task::Poll;

use lunarlight_moth::{App, Holds, Part, Path, Refusal};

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

async fn show(path: Path, Part(notes): Part<Notes>) -> Result<String, Refusal> {
    let id: usize = path.parse("id")?;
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

## What is here

- `App`: an application's context and its routes, built with
  `App::new`, `App::route` and a builder for each method, and the
  answer to each request a host hands it, `App::answer`.
- The router: routes over the `http` crate's method and path, each a
  template of `lunarlight-http`'s, found in steps that the table bounds
  whatever the path. Text is tried before a parameter, and a route that
  does not answer the method gives way to the next that does; a `HEAD`
  is answered by its `GET`.
- `Handler`: every `async fn` and closure whose arguments are
  extractors, up to eight, and whose future can be sent.
- `Extract`, and the extractors: a `Part` of the context, which the
  context `Holds`, the context whole as an `Arc`, the `Path`'s
  values, the `Query` read as a form, the `Body` as bytes or as
  `Text`, and the request's method, target, version and headers, as
  the `http` crate holds them or as `lunarlight-http`'s headers
  received.
- `Answer`: what a handler returns, a text, bytes, a status, a
  response, a `Refusal`, or a `Result` of them.
- `Refusal`: each way a request is answered in its handler's place,
  or refused by it, its own kind with its own status, and
  `RouteError`, each way a route is not added.

With the `problem` feature, on by default, a `Refusal` and a
`RouteError` each explain themselves as a `lunarlight_problem::Problem`.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
