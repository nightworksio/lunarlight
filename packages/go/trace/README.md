# trace

Traces, metrics and logs as OpenTelemetry carries them, in Go, each text
through a redactor first, so that nothing a service says of its work
carries a credential, with the engine of the Rust crate `lunarlight-trace`,
embedded in the module `github.com/nightworksio/lunarlight-go`.

```go
import (
	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/trace"
)

endpoint, err := trace.ProtobufEndpoint(ctx, secret.New(os.Getenv("COLLECTOR_URL")))
redactor, err := redact.New(ctx)
tracer, err := trace.NewTracer(ctx, "notes", endpoint, redactor, trace.Options{
	Resource: []trace.Attribute{trace.Text("service.version", "1.4.0")},
})

parent, err := tracer.CarriedOn(ctx, headers) // headers of the request, in order
span, err := tracer.Begin(ctx, "GET /notes", trace.Server, parent)
span.Set(ctx, trace.Int("http.response.status_code", 200))
span.SetStatus(ctx, trace.StatusOK)
span.End(ctx)

sent, err := tracer.Flush(ctx, send) // send(ctx, export) answers trace.Sent{Status, Headers, Body}

meter, err := trace.NewMeter(ctx, "notes", redactor, trace.Cumulative, trace.Options{})
requests, err := meter.Counter(ctx, "http.server.requests", "", "")
requests.Add(ctx, 1, trace.Text("http.route", "/notes"))
text, err := meter.Prometheus(ctx) // "# TYPE http_server_requests_total counter\n..."
```

- `ReadTraceparent`, `ReadTraceState` and `Received` read W3C Trace
  Context's headers, and refuse by a kind; `SpanContext.Carried` writes the
  headers a request it sends carries the trace on in.
- A `Tracer` begins each `Span` and keeps it, once it ends, in a queue of a
  bounded length, a span that ends while it is full dropped and counted. A
  `Meter` counts with a `Counter` and measures with a `Histogram`, at most
  as many sets of attributes as its `Limits` allow, past which a point is
  counted under `otel.metric.overflow`; `Prometheus` writes them as
  Prometheus' text. A `Logger` keeps each record of a `Severity`, carrying
  the trace and the span it was written in.
- Every text passes through the `redact.Redactor` each is made with, an
  attribute as the member of an object, so that a credential's key takes
  its value whole.
- `Take` writes what is held as an `Export`, the request that sends it,
  OTLP over HTTP in JSON or in binary protobuf, or over gRPC; the caller's
  client sends it, and `Settle` counts what its `Sent` answer says came of
  it. `Flush` does both through a `Send`, handed the flush's context,
  which answers an `*UnansweredError` where the collector did not answer.
  What was sent is settled even where that context was given up. A collector that
  did not take what was sent is an `*ExportError`, which says whether the
  next request may fare better.

An endpoint's whole address and its headers are secrets, which the engine
holds: an endpoint and an export show the host alone, wherever they are
shown, and the address and each header that holds a secret leave an export
as a `secret.Secret`. Each reads the time from its clock and draws a
span's ids from its source of random bytes, both the host's where
`Options` names none.

The clock is read to the millisecond, cut down. A span ends as many
nanoseconds after it began as its clock counted, so one shorter than a
millisecond keeps its length.

An endpoint whose address or header is a secret bound to other hosts than
the collector's is a `*MisdirectedError`, and unwraps to the
`*secret.Misdirected` that names the secret and the host.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/trace/`, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
