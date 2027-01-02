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
- `/files/{+path}` takes the rest of a path, one segment or more. It is the
  last segment, and is tried after every other route.
- Text is tried before a parameter. A path no route matches is `404`,
  unless the application has [a fallback](#a-path-no-route-matches), and
  one routed for other methods `405`, with an `Allow` header.
- A `HEAD` is answered by its `GET`, with no body.
- A template that is no template is refused as `template`; the same
  method on a template written alike, as `repeated`.

## A path no route matches

`App::fallback` takes a handler of every path no route matches, whatever
the method. It is behind the same guards, limits, admissions and
middleware as a route:

<!-- from: crates/lunarlight-moth/src/fallback.rs -->

```rust
async fn nowhere(request: Request<Body>) -> (StatusCode, String) {
    let said = format!("nothing answers a {} here", request.method());
    (StatusCode::NOT_FOUND, said)
}

let app = App::new(()).get("/hello", || async { "hello" })?.fallback(nowhere)?;
```

The path is as the client wrote it, so check it before you read a file by
it. It never becomes a metric's label. An application has one fallback,
added outside any group.

## Groups

`App::group` adds routes that share the start of their path, guards, rate
limits and middleware.
Inside it a template is written after the group's prefix, and an empty
one is the prefix's own path:

<!-- from: crates/lunarlight-moth/src/group.rs -->

```rust
let admin = Group::new("/admin").guard(office);
let app = App::new(()).group(admin, |admin| {
    admin
        .get("/users", users)?
        .group("/users/{id}", |one| one.get("", user)?.delete("", user))
})?;
```

- A prefix is written as a template is, with no `/` at its end. It may
  hold parameters, and may be empty, for a group that shares a guard
  alone.
- A group inside a group adds its prefix and its guards after the outer
  one's.
- The route table stays flat: `App::routes`, a log line, a watch and the
  contract each see `/admin/users/{id}`.
- Any builder that adds a route adds it to the group: a stream of events,
  a health route, a feature crate's webhook.

A guard is a function of the request that lets it past or refuses it:

<!-- from: crates/lunarlight-moth/src/group.rs -->

```rust
fn office(request: &Parts) -> Result<(), Refusal> {
    if request.headers.contains_key("x-office") {
        Ok(())
    } else {
        Err(Refusal::NotFound)
    }
}
```

It does not wait, as an extractor does not. It is asked once a route of the
group is found and what is read of it was looked for, so it reads who sent
the request, and before any extractor of the handler. Say what it reads with
`Group::wired(<Session as Extract<()>>::wiring())`: an admission runs only
for a route that something reads it of.

A group may have rate limits and middleware of its own:

- `Group::rate_limits` takes the `RateLimits` an application takes. A
  request is counted once the group's guards let it past, and each route
  has buckets of its own, named by its template: `/orders/1` and
  `/orders/2` take from one. A limit of whoever is signed in is named by
  `Group::wired` too: without it the limit holds nobody, and the log says
  so.
- `Group::before` takes a `Before`, asked after the application's own,
  the group's guards and its limits. A group inside asks its own after
  the outer one's.

Everything a group holds a request by is named before its routes are
added, so no route of a group is added ahead of it.

A route you are taking away says so before it goes, in `Deprecation`,
`Sunset` and a `Link`:

<!-- from: crates/lunarlight-moth/src/group.rs -->

```rust
let going = Retirement::read("2026-06-30T00:00:00Z", Some("2027-06-30T00:00:00Z"))?
    .followed_by("/v2/notes")?;
let app = App::new(()).group(Group::new("").retired(going), |app| {
    app.get("/v1/notes", || async { "notes" })
})?;
```

Its [contract](contracts.md#hold-a-release-to-its-contract) says the same,
and holds you to the day.

## Extractors

A handler is an `async fn` or a closure with up to eight arguments, each
an extractor. They are taken in order, and the first that fails is the
answer.

| Extractor | What it takes |
|---|---|
| `Part<T>` | a part of the context, which the context `Holds<T>` |
| `Arc<C>` | the context whole |
| `Param<P>` | the template's parameter that `P` names, decoded strictly and read as its type |
| `Path` | every parameter of the template, each by its name, decoded strictly |
| `Query` | the query, read as a form |
| `Body`, `Text`, `Json<T>` | the body as bytes, shared and not copied, as text, or as JSON of your type |
| `http::Method`, `http::Uri`, `http::Version`, `http::HeaderMap` | the request's head, as the `http` crate holds it |
| `http::Request<Body>` | the request whole |
| `Logger` | a logger whose lines pass the redactor |
| `lunarlight_http::Headers` | the headers as received ones, for a verifier or a line in the log |
| `Option<Peer>` | the address the request came from, where its host puts it beside the request |
| `Option<RequestId>` | the request's id, where the pipeline gave it one |

A path's value is refused where it holds a control character. It may still
hold a `/`, a `\` or `..` once decoded, as `%2F` is a `/`. A value that names
a file is read as a `Segment`, which refuses those:
`type Value = Segment;` in your `Parameter`.

The value of `{+path}` is several segments. Split what `Incoming::value` gives
at its `/`s before you decode each, as decoded a `%2F` is a `/` like any other.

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

## What a handler is given

What a handler takes of the context the compiler checks. The rest, a
parameter of the path, a session, a webhook's delivery or a stream to
answer with, something else has to give it, and each extractor says what
in its `wiring`. `App::start` asks every route, so nothing is left for a
request to find:

<!-- from: crates/lunarlight-moth/src/param.rs -->

```rust
let misnamed = App::new(()).get("/notes/{note}", show)?;
let Poll::Ready(Err(refused)) = lunarlight_port::poll_once(misnamed.start(Runs::nothing())) else {
    return Err("the template does not name what the handler takes".into());
};
assert_eq!(
    refused.to_string(),
    "the application lacks what its routes take: \
     GET /notes/{note} takes the path's `id`, which its template does not name"
);
```

Every route that lacks something is named at once, and no start step is
run. An extractor of your own says its wiring too, as `Extract` asks for
it: `Wiring::nothing()`, or the admission or the middleware it reads by
its type.

<!-- from: crates/lunarlight-moth/src/wiring.rs -->

```rust
impl Tenant {
    /// What gives a request its tenant.
    fn need() -> Need {
        Need::middleware::<Tenants>("a tenant", "the middleware `Tenants`")
    }
}

impl<C> Extract<C> for Tenant {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let found = incoming.extensions().get::<Self>().cloned();
        found.ok_or_else(|| Refusal::Unwired { need: Self::need() })
    }
}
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
- `late` (408) and `broken` (400), a body that did not arrive in time or
  broke off;
- `unverified` (403), a webhook that failed its check, which
  `lunarlight-moth-webhook` refuses;
- `unwritten` (500), an answer that cannot be written as JSON, and
  `unwired` (500), an extractor that took what it does not say it needs.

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
| `Stage::SecurityHeaders` | each answer carries the [security headers](#security-headers) of its group or its application |
| `Stage::Compression` | an answer is [packed with gzip](redirects-and-files.md#an-answer-that-is-packed) where that tells nothing |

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

`App::wire` takes the form each problem is written in, for clients that read
another than RFC 9457's.

`App::refusals` writes a refusal's whole answer, such as a page for a
person, and leaves to the problem document any it answers `None` for:

<!-- from: crates/lunarlight-moth/src/app/building.rs -->

```rust
/// The page of an address that leads nowhere, for whoever reads pages.
fn page(refusal: &Refusal, asked: &Parts, _: Option<&dyn Reader>) -> Option<Response<Vec<u8>>> {
    let api = asked.uri.path().starts_with("/api/");
    if api || !matches!(refusal, Refusal::NotFound) {
        return None;
    }
    Response::builder()
        .status(refusal.status())
        .header("content-type", "text/html; charset=utf-8")
        .body(b"<h1>There is no such page</h1>".to_vec())
        .ok()
}

let app = App::new(()).refusals(page);
```

It is handed the request's head, so an answer may be worded by who asks. What an
admission of `App::admitting_first` found is beside it for every path, and what
a route's own found once they ran.

The pipeline still adds what a client needs: the `Allow` of a `405`, a
`Retry-After`, a challenge, the request's id and the CORS headers. The
refusal's kind is logged whatever your page says.

A handler that panics is answered `500`, as a problem of the kind
`panicked` that says nothing of the panic. What it said is a line of the
log under the request's id, through the redactor. [The hosts](hosts.md)
say what happens where a panic ends the instance.

## Security headers

Every answer is held to a strict set until you say otherwise:

<!-- from: crates/lunarlight-moth/src/app/carrying.rs -->

```rust
let headers = SecurityHeaders::strict()
    .referrer(Referrer::StrictOrigin)
    .without(SecurityPart::Csp);
let app = App::new(())
    .security_headers(headers)
    .get("/", || async { "notes" })?;
```

The strict set tells another site nothing of a page's address
(`same-origin`). `Referrer::NoReferrer` tells your own pages nothing
either, and a browser then posts their forms with `Origin: null`, which
an application with `listening` refuses.

`Group::security_headers` says it for the routes of a group, in place of
the application's. A page that a partner frames, or that loads a script
from elsewhere, is a group with headers of its own.

A page's own inline scripts and styles need the answer's nonce. Take a
`lunarlight_http::Nonce` as an argument and write it on each: the policy
names it, and no cache keeps the page.

`Strict-Transport-Security` goes out where `App::listening` is
`encrypted`, or a proxy you trust says the client came over TLS.

## Middleware of your own

`App::before` takes a `Before`: what the application does with each
request before its handler runs. It lets the request past, perhaps with
something put beside it for an extractor to read, or answers it:

<!-- from: crates/lunarlight-moth/src/before.rs -->

```rust
impl Before for Maintenance {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        let answer = if self.closed {
            Err(StatusCode::SERVICE_UNAVAILABLE.answer())
        } else {
            Ok(())
        };
        std::future::ready(answer)
    }
}
```

Where it sits is fixed, so it takes out no guard of the application's:

1. the guard of `App::listening`, the body limit, a preflight and the
   rate limits hold the request, and what is
   [asked before a route](#who-may-know-what-is-there), where you ask it;
2. a route is found for it, or the fallback, or it is `404` or `405`;
3. each admission that is read puts beside it who sent it;
4. each `Before` is asked, in the order the application took them;
5. the guards of the route's group are asked, then its extractors, then
   the handler.

What a `Before` answers with passes the pipeline as a handler's answer
does: a refusal is a problem document, and the answer has the request's
id, its CORS headers and its line in the log. A `Before` may wait, as an
admission may, and one that reads who sent the request says so by
`Before::wiring`.

## A request sent again

A client that got no answer cannot know whether its payment was made.
Hold the route to an `Idempotency-Key`, and the client sends the request
again with the same key and is given the first answer:

<!-- from: crates/lunarlight-moth/src/idempotency.rs -->

```rust
let keys = vec!["once".to_owned()];
let once = Once::new(FakeKv::default(), StoppedClock::default(), FakeRandom::seeded(1), keys);
let payments = Group::new("/payments").idempotent(Idempotent::new(once, |Account(id): Account| Some(id)));
let app = App::new(()).admitting(Accounts).group(payments, |app| app.post("", || async { "paid" }))?;
```

The function names who sent the request, of what a handler could take: a
`Session` or a `Bearer` of `moth-auth`, or an extractor of your own as
here. A key is theirs alone, so nobody reads another's answer by guessing
one. Where nothing admits what it takes, the application does not start.

What your handler answers says what happens to the key:

- A `2xx` or a `3xx` is given again for a day, without its cookies. Write
  `Cache-Control: no-store` on an answer that shows a secret once.
- A `4xx` frees it, so answer one only where nothing was done.
- A `5xx` holds it, as nobody can tell what was done. Say `rolling_back`
  where your handlers leave nothing behind one.

Say more where your client asks for it:

- `waiting(most)`: one sent again while the first is under way waits for it
  and gets its answer, in place of a `409`. Another process may have the first.
- `finishing()`: the work goes on where the client hangs up. Each request holds
  a place of `App::later` until it is answered.
- `giving_again(|status| …)`: a `4xx` or a `5xx` you name is given again too, a
  refusal as your application wrote it.
- `fingerprint(|caller, request| …)`: what tells one request from another, in
  place of its method, path, query and body.
- `bounds(|caller, request| …)`: how long the caller's keys are kept, how long
  work may take, how long an answer may be and how long one waits. It is read at
  each request. `OnceBounds::attempts` bounds the keys a caller has: its own oldest
  answer makes room, never another caller's, and never work that runs.
- `freeing_broken()`: work that panicked or was let go of frees its key. Who waits
  is told, and the next is carried out.

Work that runs holds its key however long it takes. One sent again is `409` past
`working`, and never done beside the first.

An answer is in the store as it was sent, a refusal's among them. Never kept
are `Set-Cookie`, each header marked with `HeaderValue::set_sensitive`, and
what says of the connection.

An answer that says `no-store` is not kept either. Where yours all say so,
`Idempotent::keeping_no_store` keeps them, over a store in this process's
memory alone, such as `MemoryKv`: any other does not compile, as the body would
be at rest in it.

`optional` lets a request without a key past. Run `Once::sweep` in a job,
or keys nobody asks with again stay in the store. A page of another origin
sends the header only where your `Cors` lets it.

## Who may know what is there

A stranger who asks for `/customers/acme` is told `401`, and for
`/customers/globex` `404`: so they learn who your customers are. Ask who
sent a request before a route is looked for, and both are told the same:

<!-- from: crates/lunarlight-moth/src/first.rs -->

```rust
let app = App::new(())
    .admitting_first::<Office>(&["/sign-in"])?
    .get("/sign-in", || async { "who are you?" })?
    .get("/customers/acme", || async { "acme" })?;
```

`Office` is an extractor of your own, as a handler takes one, and so may be a
`Session` or a `Bearer` of `moth-auth`. Its refusal is the answer to every
path, method and size of body, routed or not.

The list is of paths a stranger has to reach: the sign-in and what it loads,
a webhook, and your host's probes. Each is a template, and opens every path
it matches.

It is off unless you call it, for what it costs. A request to a path that is
not there asks your store nothing otherwise, and here each one does. Set
`App::rate_limits` beside it, which are asked first.

Take it where a path itself tells something: an administration, or a
customer's name. Leave it out for a site or an API whose paths are public,
and keep the extractors of your handlers either way.

A route that reads its body [piece by piece](large-bodies.md) can still be
told from the rest, by a client that announces a body and does not send it.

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

An answer says what is left of the limits that counted it, in the IETF
draft's `RateLimit` and `RateLimit-Policy`. `RateLimits::untold` keeps them
to yourself, as one against guessing may be.

Each limit says whether it `Fails` open or closed where its store does
not answer, and what it holds a client by:

<!-- from: crates/lunarlight-moth/src/limit.rs -->

```rust
/// The client a sign-in is sent from: the one route a guess is made at.
fn signing_in(request: &Parts) -> Option<String> {
    (request.uri.path() == "/sign-in").then(|| Peer::subject_of(request)).flatten()
}

let limiter = Limiter::new(FakeKv::default(), StoppedClock::default(), vec!["limits".to_owned()]);
let per_client = Limit::new("per-client", Rate::every(Duration::from_millis(100)).burst(50));
let sign_in = Limit::new("sign-in", Rate::every(Duration::from_secs(60)).burst(5));
let limits = RateLimits::new(limiter)
    .limit(per_client, Fails::Open, Peer::subject_of)
    .limit(sign_in, Fails::Closed, signing_in);
```

Behind a proxy, the address a request arrives from is the proxy's. Name
the proxies you trust, and `Peer` is the client they say:

<!-- from: crates/lunarlight-moth/src/proxies.rs -->

```rust
let balancers = TrustedProxies::new(Forwarding::Forwarded, ["10.0.0.0/8".parse::<Range>()?])?;
let app = App::new(()).trusting(balancers);
```

None is trusted unless you name it, since a client may write the same
header.

## Scheduled jobs

`App::schedule` runs a job at each instant of a `Schedule`, a cron
expression in a zone, or of an `Interval`, every so many minutes. Each host
maps it to its own trigger, and a job is handed the instant it was due at:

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

An interval says what cron cannot, whose steps start over each hour:

<!-- from: crates/lunarlight-moth/src/app/scheduled.rs -->

```rust
let app = App::new(()).schedule("sweep", Interval::minutes(90)?, |_, fired| async move {
    fired.logger().info("swept");
    Ok::<(), std::io::Error>(())
})?;
```

Its instants are counted from 1970, so a restart moves none and two
processes name the same ones. Two native processes each run the job: claim
the work by the job's name and `fired.due()` where it is to be done once.
[What each host does](../spec/moth-hosts.md#when-a-job-is-missed) with a run
that lasts too long, or an instant it slept through, is in the specification.

A job whose instant only the application knows, such as the earliest of the
posts it holds back, is `App::schedule_at`. Its moment is asked each time the
host looks, so it may read a store and name another moment each time:

<!-- from: crates/lunarlight-moth/src/app/scheduled.rs -->

```rust
let app = App::new(held).schedule_at(
    "post",
    |earliest| async move { Ok::<_, std::io::Error>(Some(*earliest)) },
    |_, fired| async move {
        fired.logger().info("posted");
        Ok::<(), std::io::Error>(())
    },
)?;
```

A moment that has come fires the job, and `fired.due()` is that moment. A
job that leaves its moment where it was, as one that failed does, runs again
at the next look. A native process looks once a minute and sleeps until a
moment sooner than that. A host woken by its platform's trigger looks each
time the trigger fires.

A request that names a moment sooner, such as a new post to hold back, leaves
a `Wake` on its answer, so a native process that sleeps sees it in time:

<!-- from: crates/lunarlight-moth/src/app/scheduled.rs -->

```rust
/// The answer to a request that held a post back until `at`.
fn held(at: SystemTime) -> Response {
    let mut answer = Response::new(b"held".to_vec());
    Wake::at("post", at).on(&mut answer);
    answer
}
```

The job runs at that moment, and once. A `Wake` may name any job of the
application, and a job leaves one by answering it, where it would answer
nothing:

<!-- from: crates/lunarlight-moth/src/wake.rs -->

```rust
/// Sends the posts that are due, and wakes itself for the next.
async fn post(next: Arc<Option<SystemTime>>, _: Fired) -> Result<Option<Wake>, std::io::Error> {
    Ok(next.map(|at| Wake::at("post", at)))
}
```

The work left through a `Leave` answers one alike, where the instant is known
only after the answer.

A `Wake` is run at most once: a run that fails, or is cut as its process ends, is
not run again for it. Name a job of `App::schedule_at` where the work must be done
in the end: it is run again for as long as its moment stays where it was.

[What each host does](../spec/moth-hosts.md#a-job-an-answer-wakes) with one is
in the specification: Lambda, Fastly and a plain component run none.

On Workers a deployment may choose a job's hour itself. `Worker::cron` names the
job that a trigger under `triggers.crons` fires, by the text it is written with:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let worker = Worker::new(app).cron("0 3 * * *", "nightly")?;
```

That trigger fires that job alone, and the one of every minute passes it over.
On Lambda, a rule or a schedule of the job's name in EventBridge fires it.

## Work after the answer

A handler that answers at once and works after takes a `Leave`. It holds a
place before it acts, and leaves the work in it once it has:

<!-- from: crates/lunarlight-moth/src/later.rs -->

```rust
    let place = leave.place()?;
    place.leave(
        "announce delivery 7",
        async { /* the announcement */ },
        |undone| async move { eprintln!("delivery 7 is to be sent again: {undone}") },
    );
```

`App::later` bounds how many pieces may be left and not yet done. A request
that finds no place is answered `503` as `busy`, with a `Retry-After`, so its
sender tries again rather than being taken and dropped.

Each piece starts once its answer is written, and is cut at its deadline, 25
seconds unless `Later::deadline` says otherwise. As many run at once as there
are places, or as `Later::at_once` says; one that waits for its turn has its
deadline counted from it.

The last argument is told why where the work is left undone: it ran for its
deadline, it panicked, or its host stopped first. A host that stops names each
such piece in its log, by the name the handler gave it, through `App::undone`.

A job or a chat session leaves work in the same places. Make a `Leave` before
the application, keep it where they reach it, and hand it over:

<!-- from: crates/lunarlight-moth/src/later.rs -->

```rust
let leave = Leave::new(Later::new(NonZeroUsize::MIN), timer);
let app = App::new(Shop { leave: leave.clone() }).leaving(&leave);
```

[What each host does](../spec/moth-hosts.md#work-a-handler-leaves) is in the
specification.

## Health

`App::liveness` says the process answers. `App::readiness` asks the
checks of a `Health`, so a balancer sends nothing to an instance that
cannot serve. `App::doctor` answers `lunarlight-doctor`'s full report
past a guard you choose.

<!-- from: crates/lunarlight-moth/src/lib.rs -->

```rust
use std::task::Poll;

use lunarlight_doctor::{Check, Finding};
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

The audit log is the kit's [`audit`](../components/storage.md#audit). An
application holds its `Audit` in its context, and a handler writes an
entry with `record`. The core's `audit` feature answers an `AuditError` as
a problem document.

## Features

Each part is a feature of `lunarlight-moth`, on by default, for an
application that takes none of it to leave out: `health`, `schedule`,
`limit`, `caching`, `compression`, `idempotency`, `audit`, `sse` and
`socket`.

The specification is [moth.md](../spec/moth.md#an-application), and
[moth-requests.md](../spec/moth-requests.md) for groups and middleware.
