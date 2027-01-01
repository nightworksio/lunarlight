# Observing

What an application tells you about itself: its log lines, its traces,
its metrics and its health. Every text passes a redactor before it
leaves the process.

## Logs

The core writes a line for each request, answer, refusal and problem, and
each line a handler writes through its `Logger`. `App::log` names where
they go; [routing](routing.md#the-pipeline) shows one held in a test.

A line is a text for a person, and fields for a machine where you add
them. Every field passes the redactor, by its name and by its value:

<!-- from: crates/lunarlight-moth/src/log.rs -->

```rust
async fn order(logger: Logger) -> &'static str {
    logger.info("an order was placed");
    // Each line this one writes says which order.
    let logger = logger.with([field("order.id", "o-17"), field("order.lines", 3)]);
    logger.info("its payment was asked for");
    logger.warning("its payment is late");
    "placed"
}
```

The lines and their fields are `lunarlight-log`'s. Its `LogLines` writes
them as text or as JSON lines, and each host has a sink for what its platform
reads best. On a native process, `Queued` writes them on a thread of its own,
so a slow output holds no request up:

<!-- from: crates/lunarlight-moth-hyper/src/queued.rs -->

```rust
let app = App::new(()).log(Queued::stderr(LogForm::Json)?);
```

`recorded` sends them to an OTLP collector too, each in its request's span:

<!-- from: crates/lunarlight-moth-otel/src/lib.rs -->

```rust
let app = App::new(())
    .recorded(&logger, Arc::clone(&collector))
    .post("/orders", order)?;
```

What a field may be named, how much of one is kept and what each host
writes are in [Moth's logs](../spec/moth-logs.md).

A host's own lines pass the same redactor through `host_line`:

<!-- from: crates/lunarlight-moth/src/log.rs -->

```rust
let redactor = Redactor::builder().build()?;
let line = host_line(Some(&redactor), Level::Info, "listening on 127.0.0.1:8080");
assert_eq!(line.to_string(), "info listening on 127.0.0.1:8080");
assert_eq!(host_line(None, Level::Info, "password: hunter2").level(), Level::Error);
```

Without a redactor, a line that says so is written in its place.

A request's headers are printed through the `Headers` a handler takes, which
hides the value of each but those that say something of the message itself,
such as `Content-Type`, and `Accept` with its two relatives. `App::showing`
adds a header of yours to those, or takes one away. A value that reads as a
credential is hidden under any name:

<!-- from: crates/lunarlight-moth/src/app/building.rs -->

```rust
let shown = ShownHeaders::STANDARD.with("X-Served-By")?;
let app = App::new(()).showing(shown);
```

## Traces

[`lunarlight-moth-otel`](../../crates/lunarlight-moth-otel/README.md)
opens a span for each request and job, and a handler adds its own
through the `Trace` extractor. The spans are sent once the application
has answered, through `App::afterwards`:

<!-- from: crates/lunarlight-moth-otel/src/lib.rs -->

```rust
async fn show(trace: Trace) -> &'static str {
    if let Some(mut span) = trace.span("read the note", Kind::Internal) {
        span.set("password", "hunter2");
        span.end();
    }
    "a note"
}

const COLLECTOR: &str = "https://collector.example/v1/traces";
let tracing = Tracing::new("notes", Endpoint::json(COLLECTOR), Redactor::builder().build()?);
let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse()?);
let tracer = tracing.start(clock, FakeRandom::seeded(7));
let took = Response::new(200, Headers::new(), "{}");
let collector = Arc::new(ScriptedHttp::default().answering(Method::Post, COLLECTOR, took));
let app = App::new(())
    .traced(&tracer, Arc::clone(&collector))
    .get("/notes/{id}", show)?;

let request = http::Request::get("/notes/7").body(Vec::<u8>::new())?;
let response = answered(app.answer(request))?;
assert_eq!(response.status(), 200);
assert_eq!(tracer.pending(), 2);

// What a host that may stop once it is done runs after its answer.
let after = app.afterwards(Then::Stops).ok_or("two spans are held")?;
answered(after)?;
assert_eq!(tracer.counts().sent, 2);
let sent = String::from_utf8(collector.sent()[0].body.clone())?;
assert!(sent.contains(r#""name":"GET /notes/{id}""#));
assert!(!sent.contains("hunter2"));
```

A request's trace begins at your application, whatever `traceparent` it
carries: a client could pick its trace id or hide its requests from
tracing. Where your callers are services of your own, `traced_trusting`
takes their networks, and their traces carry on through yours.

The span of a request is named by its route's template, `GET /notes/{id}`,
never by the path a client wrote. The kit's
[`lunarlight-trace`](../components/observing.md#trace) writes OTLP, and
`lunarlight-trace-grpc` sends it over gRPC from a native process.

## Metrics

A meter counts requests by route and status. `App::prometheus` serves
them as Prometheus' text, behind an extractor you choose as its guard:

<!-- from: crates/lunarlight-moth-otel/src/lib.rs -->

```rust
let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse()?);
let redactor = Redactor::builder().build()?;
let meter = Metering::new("notes", redactor, Temporality::Cumulative).start(clock.clone());
let app = App::new(())
    .metered(&meter, clock)
    .get("/notes/{id}", || async { "a note" })?
    .prometheus::<Scraper>("/metrics", &meter)?;
let host = answered(TestHost::start(app))??;
```

On Workers, an Analytics Engine dataset takes a meter's points once each
request is answered:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let analytics = Analytics::new(env.binding("METRICS")?, &meter)?;
```

## Health

`App::liveness`, `App::readiness` and `App::doctor` answer whether the
process is up, whether it can serve, and `lunarlight-doctor`'s full
report. [Routing](routing.md#health) shows them.

The specification is [moth.md](../spec/moth.md#observing).
