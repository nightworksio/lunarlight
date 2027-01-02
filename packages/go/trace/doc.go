// Package trace keeps traces, metrics and logs as OpenTelemetry carries
// them, each text through a redactor first, so that nothing a service says
// of its work carries a credential, with the engine of the Rust crate
// lunarlight-trace.
//
// [ReadTraceparent], [ReadTraceState] and [Received] read W3C Trace
// Context's headers, and [SpanContext.Carried] writes the headers a request
// it sends carries a trace on in. A [Tracer] begins each [Span] and keeps
// it once it ends, a [Meter] counts with a [Counter] and measures with a
// [Histogram], and a [Logger] keeps each record of a [Severity]: each text
// passes through the redact.Redactor each is made with, an attribute as
// the member of an object, so that a credential's key takes its value
// whole.
//
// What is held is taken as an [Export], the request that sends it to the
// [Endpoint], OTLP over HTTP in JSON or in binary protobuf, or over gRPC.
// The caller's client sends it and hands what the collector answered to
// Settle, or Flush does both through a [Send], handed the flush's
// context. Nothing is sent on its own.
//
// An endpoint's whole address and its headers are secrets: an endpoint and
// an export show the host alone, and the address and each header that
// holds a secret leave an export as a secret.Secret. Each reads the time
// from its clock and draws a span's ids from its source of random bytes,
// both the host's where none is given. The clock is read to the millisecond,
// cut down, and a span ends as many nanoseconds after it began as its clock
// counted.
package trace
