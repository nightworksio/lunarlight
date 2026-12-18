# Routing and handlers

Everything a request passes through on its way to a handler, and what a
handler can answer. The crate is
[`lunarlight-moth`](../../crates/lunarlight-moth/README.md).

## Routes

A route is a method, a path template and a handler:

- `App::get`, `post`, `put`, `patch` and `delete` name the method, and
  `App::route` takes any method the `http` crate holds.
- A template is `lunarlight-http`'s: `/notes/{id}`, or
  `/v1/{name}:cancel`.
- Text is tried before a parameter. A path no route matches is `404`,
  and one routed for other methods `405`, with an `Allow` header.
- A `HEAD` is answered by its `GET`, with no body.
- A template that is no template is refused as `template`; the same
  method on a template written alike, as `repeated`.

## Extractors

A handler is an `async fn` or a closure with up to eight arguments, each
an extractor. They are taken in order, and the first that fails is the
answer.

| Extractor | What it takes |
|---|---|
| `Part<T>` | a part of the context, which the context `Holds<T>` |
| `Arc<C>` | the context whole |
| `Path` | the template's parameters, each decoded strictly: `path.parse("id")?` |
| `Query` | the query, read as a form |
| `Body`, `Text`, `Json<T>` | the body as bytes, as text, or as JSON of your type |
| `http::Method`, `http::Uri`, `http::Version`, `http::HeaderMap` | the request's head, as the `http` crate holds it |
| `Logger` | a logger whose lines pass the redactor |
| `lunarlight_http::Headers` | the headers as received ones, for a verifier |
| `Option<Peer>` | the address the request came from, where its host puts it beside the request |
| `Option<RequestId>` | the request's id, where the pipeline gave it one |

`Json<T>` reads a body whose one `Content-Type` is JSON, within the
application's limits, each member named once:

<!-- from: crates/lunarlight-moth/src/json.rs -->

```rust
use std::task::Poll;

use lunarlight_moth::{App, Json};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
struct Note {
    text: String,
}

async fn shout(Json(note): Json<Note>) -> Json<Note> {
    Json(Note { text: note.text.to_uppercase() })
}

let app = App::new(()).post("/shout", shout)?;
let request = http::Request::post("/shout")
    .header("content-type", "application/json")
    .body(br#"{"text":"hi"}"#.to_vec())?;
let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    return Err("the handler answers at once".into());
};
assert_eq!(response.status(), 200);
assert_eq!(response.body(), br#"{"text":"HI"}"#);
```

## Answers

| A handler returns | The answer |
|---|---|
| `&str`, `String` | `200`, `text/plain` |
| bytes | `200`, `application/octet-stream` |
| `Json<T>` | `200`, `application/json` |
| `()` | `204` |
| a `StatusCode`, or a status beside an answer | that status |
| an `http::Response` | as it is |
| a `Refusal`, or a `lunarlight_problem::Problem` | a problem document |
| a `Result` of any of them | the one it holds |

## Refusals

Each way a request is refused is its own kind and status, and names a
parameter but never a value the request wrote:

- `not_found` (404) and `method_not_allowed` (405);
- `parameter`, `query`, `missing`, `repeated`, `unreadable`, `text` and
  `json` (400), `too_large` (413), `media` (415), `unfit` (422);
- `unverified`, a webhook that failed its check;
- `unnamed`, `unwritten`, `unhooked` and `unheld` (500), a handler that
  asks for what its route does not give.

A feature crate's refusal, such as `lunarlight-moth-auth`'s, is a
`FeatureRefusal` of its own kind and status, answered the same way:

<!-- from: crates/lunarlight-moth/src/feature.rs -->

```rust
let refused = FeatureRefusal::new(Closed, "closed", StatusCode::SERVICE_UNAVAILABLE)
    .because(Some("night"))
    .explained("The shop is closed.", "No order was taken.", "Order again in the morning.");
let refusal = Refusal::from(refused);
assert_eq!(refusal.kind(), "closed");
assert_eq!(refusal.status(), StatusCode::SERVICE_UNAVAILABLE);
```

## The pipeline

Every request passes the same stages, each on until `App::without` takes
it out:

| Stage | What it does |
|---|---|
| `Stage::Problems` | a refusal is answered as an RFC 9457 problem document |
| `Stage::RequestIds` | each request has an id, answered in `x-request-id` and written in each line it logs |
| `Stage::Logs` | each request, answer and refusal is a line, through a redactor first |
| `Stage::BodyLimit` | a body over `Limits::most_body` is refused `413` before it is routed |

A line a handler writes passes the redactor too, as the logging example
in the crate doc shows. A sink takes each line, and a stage may be left
out:

<!-- from: crates/lunarlight-moth/src/lib.rs -->

```rust
let (sent, received) = mpsc::channel();
let app = App::new(())
    .log(move |line: &Line| {
        sent.send(line.to_string()).ok();
    })
    .without(Stage::BodyLimit)
    .get("/hello", hello)?;

let request = http::Request::get("/hello").body(Vec::<u8>::new())?;
let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    return Err("the handler answers at once".into());
};
assert_eq!(response.headers().get("x-request-id").ok_or("no id")?, "1");
```

`App::codes` names a code of `lunarlight-problem`'s for a refusal, so its
document has your type instead of `about:blank`.

## Guards

Each guard is off until you declare it, and holds a request before any
route sees it.

- `App::listening`: the `Host` must name where the application listens,
  and the `Origin` must be its own or one its CORS lets past. It is the
  guard against DNS rebinding and against a page of another site.
- `App::cors`: which other origins a browser lets read the answers.
- `App::rate_limits`: token buckets or windows per subject, kept in a
  store every instance shares; past one, `429` with `Retry-After`.

<!-- from: crates/lunarlight-moth/src/cors.rs -->

```rust
let cors = Cors::origins(["https://app.example"])?
    .methods([Method::PUT, Method::DELETE])
    .headers([header::CONTENT_TYPE, header::AUTHORIZATION])
    .exposed([header::RETRY_AFTER])
    .credentials()?
    .max_age(Duration::from_secs(600));
assert!(Cors::origins(["https://app.example/settings"]).is_err());
assert!(Cors::any().credentials().is_err());
```

Each limit says whether it `Fails` open or closed where its store does
not answer, and what it holds a client by:

<!-- from: crates/lunarlight-moth/src/limit.rs -->

```rust
/// The client a sign-in is sent from: the one route a guess is made at.
fn signing_in(request: &Parts) -> Option<String> {
    (request.uri.path() == "/sign-in").then(|| Peer::subject_of(request)).flatten()
}

let limiter = Limiter::new(FakeKv::default(), FakeClock::default(), vec!["limits".to_owned()]);
let per_client = Limit::new("per-client", Rate::every(Duration::from_millis(100)).burst(50));
let sign_in = Limit::new("sign-in", Rate::every(Duration::from_secs(60)).burst(5));
let limits = RateLimits::new(limiter)
    .limit(per_client, Fails::Open, Peer::subject_of)
    .limit(sign_in, Fails::Closed, signing_in);
```

## Inbound webhooks

`App::webhook` verifies a delivery by `lunarlight-webhook`'s scheme
before its handler runs. One that fails is refused, and its handler never
sees it. The handler takes what was proven as a `Verified`:

<!-- from: crates/lunarlight-moth/src/webhook/tests.rs -->

```rust
fn github(clock: &FakeClock) -> Webhook {
    let keys = Keys::from(Secret::new(SECRET));
    Webhook::new(
        vendors::GITHUB,
        keys,
        RustCrypto::verifying(),
        clock.clone(),
    )
}

/// What the handler of a delivery answers: what was proven, and the body
/// as it was received.
async fn delivered(verified: Verified, Text(text): Text) -> String {
    format!("{} {text}", verified.proof().name())
}
```

<!-- from: crates/lunarlight-moth/src/webhook/tests.rs -->

```rust
let app = App::new(())
    .webhook("/hooks/github", github(&clock()), delivered)
    .unwrap();
let signed = answered(&app, delivery("/hooks/github", Some(SIGNATURE), BODY));
assert_eq!(signed.status(), StatusCode::OK);
assert_eq!(signed.body(), format!("signed {BODY}").as_bytes());
```

Where the hook remembers what it verified, `Verified::once` refuses a
replay. [Webhooks](../components/webhooks.md) says how each vendor is
checked.

## Scheduled jobs

`App::schedule` runs a job each time a schedule of
`lunarlight-schedule`'s fires. Each host maps it to its own trigger, and a
job is handed the instant it was due at:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
/// The job: writes down that it ran, and the instant it was due at.
async fn tick(notes: Arc<Notes>, fired: Fired) -> Result<(), StoreError> {
    let due = fired.due().duration_since(UNIX_EPOCH).unwrap_or_default();
```

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let every_five = Schedule::new(Cron::parse("*/5 * * * *")?, TimeZone::UTC);
```

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
.schedule("tick", every_five, tick)?
```

## Health

`App::liveness` says the process answers. `App::readiness` asks the
checks of a `Health`, so a balancer sends nothing to an instance that
cannot serve. `App::doctor` answers `lunarlight-doctor`'s full report
past a guard you choose.

<!-- from: crates/lunarlight-moth/src/lib.rs -->

```rust
use std::task::Poll;

use lunarlight_moth::doctor::{Check, Finding};
use lunarlight_moth::{App, Health};

/// Whether the store answers: here, always.
struct Store;

impl Check for Store {
    fn id(&self) -> &str {
        "store.reachable"
    }

    fn title(&self) -> &str {
        "The store"
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        std::future::ready(Finding::ok("The store answers."))
    }
}

let health = Health::new("notes doctor").ready(Store);
let app = App::new(())
    .liveness("/livez")?
    .readiness("/readyz", &health)?;

let request = http::Request::get("/readyz").body(Vec::<u8>::new())?;
let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    return Err("a check that answers at once answers when it is first polled".into());
};
assert_eq!(response.status(), 200);
assert_eq!(response.headers()["content-type"], "application/health+json");
assert_eq!(response.body(), br#"{"status":"pass"}"#);
```

## The audit log

`Audit` keeps who did what to what, and when, in the store every instance
shares. The actor and the target are secrets, so a dump of an entry shows
neither:

<!-- from: crates/lunarlight-moth/src/audit.rs -->

```rust
let clock = FakeClock::at("2026-12-16T09:00:00Z".parse()?);
let audit = Audit::new("audit", FakeKv::default(), clock, FakeRandom::seeded(7));
answered(audit.record("user:7", "note.delete", "note:12"))??;

let entries = answered(audit.entries())??;
assert_eq!(entries[0].action(), "note.delete");
assert_eq!(entries[0].actor().expose(), "user:7");
assert!(!format!("{:?}", entries[0]).contains("user:7"));
```

## Features

Each part is a feature of `lunarlight-moth`, on by default, for an
application that takes none of it to leave out: `webhook`, `health`,
`schedule`, `limit`, `audit`, `sse` and `socket`.

The specification is [moth.md](../spec/moth.md#an-application).
