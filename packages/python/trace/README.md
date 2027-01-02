# lunarlight-trace

Traces, metrics and logs as OpenTelemetry carries them in Python, each text
through a redactor first, so that nothing a service says of its work
carries a credential, with the engine of the Rust crate `lunarlight-trace`,
reached through `lunarlight-native`.

```python
from lunarlight.redact import Redactor
from lunarlight.secret import Secret
from lunarlight.trace import Endpoint, Meter, Sent, Status, Tracer

endpoint = Endpoint.protobuf(Secret("https://collector.example/v1/traces"))
tracer = Tracer("notes", endpoint, Redactor(), resource={"service.version": "1.4.0"})

with tracer.begin("GET /notes", "server", tracer.carried_on(request.headers.items())) as span:
    span.set("http.response.status_code", 200)
    span.status(Status.OK)

tracer.flush(send)  # send(export) -> Sent(status, headers, body)

meter = Meter("notes", Redactor(), "cumulative")
meter.counter("http.server.requests").add(1, {"http.route": "/notes"})
meter.prometheus()  # '# TYPE http_server_requests_total counter\n...'
```

- `read_traceparent`, `TraceState.read` and `SpanContext.received` read W3C
  Trace Context's headers, and refuse by a kind; `SpanContext.carried`
  writes the headers a request it sends carries the trace on in.
- A `Tracer` begins each `Span` and keeps it, once it ends, in a queue of a
  bounded length, a span that ends while it is full dropped and counted. A
  `Meter` counts with a `Counter` and measures with a `Histogram`, at most
  as many sets of attributes as its `Limits` allow, past which a point is
  counted under `otel.metric.overflow`; `prometheus` writes them as
  Prometheus' text. A `Logger` keeps each record of a severity, carrying
  the trace and the span it was written in.
- Every text passes through the `Redactor` each is made with, an attribute
  as the member of an object, so that a credential's key takes its value
  whole.
- `take` writes what is held as an `Export`, the request that sends it,
  OTLP over HTTP in JSON or in binary protobuf, or over gRPC; the caller's
  client sends it, and `settle` counts what its `Sent` answer says came of
  it. `flush` does both through a sender, which raises `Unanswered` where
  the collector did not answer. A collector that did not take what was
  sent raises `ExportError`, which says whether the next request may fare
  better.

An endpoint's whole address and its headers are secrets: an endpoint and
an export show the host alone, and the address and each header that holds
a secret leave an export as a `Secret`.

Each reads the time from its clock, a function that answers a `datetime` with
its offset from UTC, of which a part of a millisecond is cut toward the past,
and draws a span's ids from its source of random bytes, both the host's where
none is given. A span lasts as long as its clock went on, to the microsecond.
