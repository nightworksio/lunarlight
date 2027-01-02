---
goal: See what goes wrong
---

# Errors, health and traces

What an application says when something is wrong, whether its setup is
sound, and where its time went, each with no secret in it.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`problem`](#problem) | errors that say what happened, what it means, and what to do | yes | yes | yes |
| [`doctor`](#doctor) | a report of checks, written as text, JSON, SARIF or CI annotations | yes | yes | yes |
| [`trace`](#trace) | OpenTelemetry traces, metrics and logs, scrubbed and sent over OTLP/HTTP | yes | yes | yes |
| [`trace-grpc`](#trace) | the same, over OTLP/gRPC, for native hosts | yes | | |
| [`log`](#log) | a program's log lines, scrubbed, written as words or JSON lines | yes | | |
| [`exposition`](#exposition) | metrics in the texts Prometheus scrapes, read and written | yes | | |
| [`promql`](#promql) | PromQL and Prometheus' HTTP API, over samples a port hands in | yes | | |

## `problem`

A `Problem` cannot be built without its three explanations, so an error
that explains nothing does not exist. It is written as an RFC 9457
document. Its code comes from a registry your project declares;
Lunarlight declares none of its own.

<!-- from: crates/lunarlight-problem/src/code.rs -->

```rust
lunarlight_problem::codes! {
    index: "https://acme.example/errors",
    ACME_E0001 = {
        status: 409,
        title: "The order has already shipped",
        docs: "An order can be changed until it ships. Return it instead.",
    },
    ACME_E0002 = {
        status: 503,
        severity: Warning,
        exit: 3,
        title: "The warehouse is closed",
        docs: "It opens at eight.",
        retired: "2.0",
    },
}
assert_eq!(ACME_E0001.as_str(), "ACME_E0001");
assert_eq!(CODES.len(), 2);
```

The same problem said many times is said once, with its count:

<!-- from: crates/lunarlight-problem/src/folded.rs -->

```rust
let closed = Problem::new(ACME_E0001, "The warehouse is closed.", "Nothing ships.", "Wait.");
let once = folded([closed.clone()]);
assert_eq!(once[0].times_said(), None);
let twice = folded([closed.clone(), closed]);
let said = twice[0].times_said().expect("it came twice");
assert_eq!(said.english(), "this happened 2 times");
```

A problem that ended some work part-way says what each step came to, so a
program reads what cannot be undone. It may also say where it stands, by a
`State`, and what else there is to try, each a `Remedy`:

<!-- from: crates/lunarlight-problem/src/problem.rs -->

```rust
let problem = Problem::new(ACME_E0001, "The order was not sent.", "m", "t").with_steps([
    Step::new("charge", Came::Done).lasting(),
    Step::new("label", Came::Failed).because("unreachable"),
    Step::new("mail", Came::NotReached),
]);
```

An application whose clients read another form than a problem document
implements `Wire`, and hands it to what answers its requests.

In PHP, an application's exception implements `Explain`:

<!-- from: bindings/php/tests/ProblemClassesTest.php -->

```php
$error = new class ('the ledger is locked') extends LogicException implements Explain {
    public function explain(Code $code): Problem
    {
        return new Problem($code, 'The ledger is locked.', 'Nothing was booked.', 'Unlock it.')
            ->withDetail($this->getMessage());
    }
};
```

<!-- from: packages/ts/problem/test/code.test.ts -->

```ts
expect(acme.ACME_E0001.toString()).toBe('ACME_E0001');
expect(String(acme.EMPTY_CART)).toBe('CART-1');
```

A component's own error becomes a problem through `Explain`, behind a
feature that is off by default. Moth answers every refusal as one:
[refusals](../moth/routing.md#refusals). See the
[crate README](../../crates/lunarlight-problem/README.md),
[the spec](../spec/l1.md) and [`vectors/problem`](../../vectors/problem).

## `doctor`

A program's `doctor` command: checks run, each a `Finding` with a
`Status`, and one report written for a person, a machine or a CI system.

<!-- from: crates/lunarlight-doctor/src/finding.rs -->

```rust
use lunarlight_doctor::{Finding, Report, Status};

let mut report = Report::new("acme doctor");
report.push(
    "bounds",
    "Soundness bounds",
    Finding::said(
        Status::Warn,
        "render.fuel is set above its default, so a template may run longer; set it back where nothing needs it.",
    ),
);
```

In PHP a check is a `Check`, and what it saw an `Evidence`, whose secrets
no rendering shows:

<!-- from: bindings/php/tests/DoctorClassesTest.php -->

```php
$password = new Secret(self::PASSWORD, 'CACHE_PASSWORD');
$url = new SecretText(['redis://cache:', $password, '@cache.example:6379']);
$check = new Check('cache.url', 'The cache', Status::Warn, 'It is reached without TLS.')
    ->with(new Evidence('cache.url', $url))
    ->with(new Evidence('password', $password));
$report = new Report('acme doctor', [$check]);
```

A report is written as text, JSON, Markdown, SARIF, GitLab Code Quality
or GitHub annotations, and its exit code is chosen by `ExitCodes`. See
the [crate README](../../crates/lunarlight-doctor/README.md) and
[the spec](../spec/l4.md).

## `trace`

Traces, metrics and logs as OpenTelemetry has them, every attribute run
through a `Scrub` before it leaves, sent over OTLP/HTTP through any `Http`:

<!-- from: crates/lunarlight-trace/src/lib.rs -->

```rust
const COLLECTOR: &str = "https://collector.example/v1/traces";
let tracing = Tracing::new("notes", Endpoint::json(COLLECTOR), Knowing);
let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse()?);
let tracer = tracing.start(clock, FakeRandom::seeded(7));

let mut span = tracer.begin("read the note", Kind::Internal, None).ok_or("no bytes")?;
span.set("note.owner", "hunter2");
span.end();
assert_eq!(tracer.pending(), 1);

let took = Response::new(200, Headers::new(), "{}");
let collector = ScriptedHttp::default().answering(Method::Post, COLLECTOR, took);
assert_eq!(answered(tracer.flush(&collector))??, 1);
let sent = String::from_utf8(collector.sent()[0].body.clone())?;
assert!(sent.contains(r#""name":"read the note""#));
assert!(!sent.contains("hunter2"));
```

`traceparent` is read and written as W3C Trace Context has it.
[`trace-grpc`](../../crates/lunarlight-trace-grpc/README.md) sends the
same over gRPC. Moth's [observing page](../moth/observing.md) shows a
whole application traced. See the
[crate README](../../crates/lunarlight-trace/README.md),
[the spec](../spec/l1.md) and [`vectors/trace`](../../vectors/trace).

## `log`

A program's log lines, each part through its redactor before it is kept,
written for a person as words or for a machine as JSON lines:

<!-- from: crates/lunarlight-log/src/lib.rs -->

```rust
let scribe = Scribe::new(FakeScrub::shipped(), "shop");
let fields = [field("order.id", "o-17"), field("order.lines", 3)];
let told = Told::new(Level::Info, "paid with password=hunter2").with(&fields);
let line = scribe.line(&told);
assert_eq!(
    line.written(LogForm::Text),
    "info paid with password=[REDACTED] order.id=o-17 order.lines=3"
);
```

A field whose name is none, past the most or too long is left out or cut, and
the line says so under the program's namespace. `LogLines` writes each line to
any output, and `AtLeast` hands a sink the lines from a level up.

`Level::named` and `LogForm::named` read each as a setting names it. Moth
writes every line of an application through it. See the [crate
README](../../crates/lunarlight-log/README.md) and [the
spec](../spec/l1.md#l1-lunarlight-log-rust-only).

## `exposition`

Metrics in Prometheus' text format or in OpenMetrics 1.0, read within bounds
and written in either:

<!-- from: crates/lunarlight-exposition/src/lib.rs -->

```rust
let served = Family::new("jobs", MetricType::Counter)
    .help("Jobs done.")
    .sample(Sample::new(Part::Total, 3).label("queue", "mail"));
let text = Writing::text().write(&[served])?;
assert_eq!(
    text,
    "# HELP jobs_total Jobs done.\n# TYPE jobs_total counter\njobs_total{queue=\"mail\"} 3\n"
);

let format = Format::told_by("text/plain; version=0.0.4")?;
let families = read(text.as_bytes(), format, Limits::new())?;
assert_eq!(families[0].name(), "jobs_total");
assert_eq!(families[0].samples()[0].value(), 3.0);

let written = Writing::open_metrics().write(&families)?;
assert!(written.contains("# TYPE jobs counter\njobs_total{queue=\"mail\"} 3\n"));
assert!(written.ends_with("# EOF\n"));
```

A bucket's `le` and a summary's `quantile` are read as Prometheus stores them,
`10.0` for `10`. `Reading::new(format).as_written()` reads them as the exporter
spelled them.

Exemplars, units, the moment a counter began and names in UTF-8 are read and
written where the format has them. Native histograms are in no stable text
format, so they are not. See the
[crate README](../../crates/lunarlight-exposition/README.md),
[the spec](../spec/l1-formats.md) and
[`vectors/exposition`](../../vectors/exposition).

## `promql`

PromQL answered as Prometheus answers it, over whatever keeps the samples,
and Prometheus' HTTP API for a dashboard to ask:

<!-- from: crates/lunarlight-promql/src/lib.rs -->

```rust
let store = Memory::new(MemoryLimits::new());
for (at, value) in [(0, 0.0), (60_000, 30.0), (120_000, 60.0)] {
    let labels = Labels::new([("__name__", "requests_total"), ("job", "api")]);
    store.record(&labels, at, value)?;
}

let query = Query::parse("sum by (job) (rate(requests_total[2m]))", Limits::new())?;
let engine = Engine::new(store, SystemClock);
let answer = engine.instant(&query, 120_000);
```

A store of your own implements the `Samples` port. `Api::answer` takes the
parameters of a request to `/api/v1/query` and the other addresses a
dashboard asks, and gives the status and the JSON to send; you decide who may
ask. `Limits` bounds what a query costs, and `Answer::cost` says what one
did, so that you set them by what your own dashboards ask.

Prometheus' experiments are refused by name. What else is not carried:

- Native histograms: a sample is a number, and a classic histogram's buckets
  are series of their own.
- Six files of Prometheus' suite are not among the vectors:
  `native_histograms`, `info`, `limit`, `fill-modifier`, `start_timestamps`
  and `type_and_unit`.
- `Engine::delayed_names`, which keeps a metric's name until the query is
  answered, is off unless asked for, as in Prometheus.

See the
[crate README](../../crates/lunarlight-promql/README.md),
[the spec](../spec/l2-metrics.md) and
[`vectors/promql`](../../vectors/promql).
