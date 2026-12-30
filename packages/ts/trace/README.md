# @nightworksio/lunarlight-trace

Traces, metrics and logs as OpenTelemetry carries them, each text through a
redactor first, so that nothing a service says of its work carries a
credential. It answers as the Rust crate `lunarlight-trace` does, and the
shared vectors in `vectors/trace` hold both to that. It runs in Node, in a
browser and in a Cloudflare Worker.

```ts
import { Redactor } from '@nightworksio/lunarlight-redact';
import { Endpoint, Metering, Status, Tracing } from '@nightworksio/lunarlight-trace';

const endpoint = Endpoint.protobuf(env.COLLECTOR_URL);
const tracer = new Tracing('notes', endpoint, new Redactor())
    .resource('service.version', '1.4.0')
    .start(clock);

const span = tracer.begin('GET /notes', 'server', tracer.carriedOn(request.headers));
span?.set('http.response.status_code', 200);
span?.status(Status.OK);
span?.end();

// A Worker sends what it holds as its event ends.
ctx.waitUntil(tracer.flush(send));

const meter = new Metering('notes', new Redactor(), 'cumulative').start(clock);
meter.counter('http.server.requests').add(1, [['http.route', '/notes']]);
meter.prometheus(); // '# TYPE http_server_requests_total counter\n...'
```

- `SpanContext.received` reads a request's `traceparent` and `tracestate` as
  W3C Trace Context has them, and `carriedBy` writes them on a request it
  sends. `readTraceparent` and `TraceState.read` read each on its own, and
  refuse by a kind. They are `@nightworksio/lunarlight-http`'s values, which
  this package carries as its own.
- `Tracing` starts a `Tracer`, which begins each `Span` and keeps it, once it
  ends, in a queue of a bounded length: a span that ends while it is full, of
  records or of bytes, is dropped and counted, and what was held before it
  stays. `Limits` says how much is kept.
- Every text a span, a metric or a record is told passes through the
  redactor, an attribute as the member of an object, so that a credential's
  key takes its value whole. `Redactor` of `@nightworksio/lunarlight-redact`
  is one as it is.
- What an error said is told by attributes too: each field `fields()` of a
  `Said` answers, its id and its public arguments, is a `Value`, for a span
  and a record alike.
- `take` writes what is held as the request that sends it, OTLP over HTTP in
  JSON or in binary protobuf, or over gRPC; `settle` counts what the answer
  says came of it; `flush` does both through a sender. It sends nothing on
  its own.
- `Metering` starts a `Meter` of counters and histograms, at most as many sets
  of attributes as the limits allow, past which a point is counted under
  `otel.metric.overflow`. `prometheus` writes them as Prometheus' text.
- `Logging` starts a `Logger`, whose records carry the trace and the span
  they were written in.

An endpoint's whole address and its headers are secrets: the endpoint, an
export and everything that holds one show the host alone, wherever they are
shown. Its clock is a `Clock` of `@nightworksio/lunarlight-clock`, and its ids
are drawn from a `Random` of `@nightworksio/lunarlight-shared`, the host's own
where none is given. A time is a `bigint` of nanoseconds since the Unix epoch.
