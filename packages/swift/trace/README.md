# LunarlightTrace

Traces, metrics and logs as OpenTelemetry carries them, each text through a
redactor, sent by a client of your own.

```swift
import LunarlightRedact
import LunarlightSecret
import LunarlightTrace

let endpoint = try Endpoint.json(Secret("https://collector.example/v1/"))
let tracer = try Tracer("notes", to: endpoint, redactedBy: try Redactor())
let span = try tracer.begin("GET /notes", .server, parent: try tracer.carriedOn(headers))
try span?.set(Attribute("http.route", "/notes"))
try span?.end()
try await tracer.flush { export in try await send(export) }
```

A `Meter` keeps counters and histograms, and writes them for Prometheus
too, and a `TraceLogger` keeps logs. `TraceLimits` bounds what each holds;
what is past them is dropped and counted.

The clock and the random bytes of `TraceOptions` are yours to give. A
request the collector does not take is an `ExportError`.

Every answer is the engine's, the Rust crate `lunarlight-trace`, and `swift
test` holds the module to the vectors of `vectors/trace/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
