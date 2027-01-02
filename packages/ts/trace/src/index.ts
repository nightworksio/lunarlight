/**
 * Traces, metrics and logs as OpenTelemetry carries them, each attribute through a redactor first, so
 * that nothing a service says of its work carries a credential: the Rust crate `lunarlight-trace`,
 * answering the same vectors with code of its own.
 *
 * It sends nothing on its own and reaches for no host's built-in: what it holds leaves through the
 * caller's sender, its clock is a `Clock` of `@nightworksio/lunarlight-clock`, and its random bytes
 * a `Random` of `@nightworksio/lunarlight-shared`, the host's own where none is given. So it runs in a
 * Worker as in Node, and a Worker sends what it holds as its event ends, through `waitUntil`.
 *
 * - {@link SpanContext}: where a span stands in its trace, read from a request's `traceparent` and
 *   `tracestate` with {@link SpanContext.received} and carried on to a request it sends with
 *   {@link SpanContext.carriedBy}, as W3C Trace Context has it; each read on its own with
 *   {@link readTraceparent} and {@link TraceState.read}, which refuse by a kind. They are values of
 *   `@nightworksio/lunarlight-http`'s, which a message that carries a trace without making one reads
 *   too, and a span names them as its own.
 * - {@link Tracing} and {@link Limits}: what a service traces with, and how much it keeps; the
 *   {@link Tracer} it starts begins each {@link Span} and keeps it, once it ends, in a queue of a
 *   bounded length, a span that ends while it is full dropped and counted.
 * - {@link Span}, of a {@link Kind}, says what it is by attributes, each a {@link Value}, and how it
 *   went by a {@link Status}. Each text it is told passes through the redactor, a {@link Scrub}, as
 *   it is told: an attribute as the member of an object, so that a credential's key takes its value
 *   whole. The `Redactor` of `@nightworksio/lunarlight-redact` is a {@link Scrub} as it is.
 * - {@link Tracer.take} writes what is held as the request that sends it to the {@link Endpoint},
 *   OTLP over HTTP in JSON or in binary protobuf, or over gRPC; {@link Tracer.settle} counts what its
 *   answer says came of it, in {@link Counts}; and {@link Tracer.flush} does both through a sender.
 *   An endpoint's whole address and its headers are secrets: it and an {@link Export} show its host
 *   alone, wherever they are shown.
 * - {@link Metering} and {@link Meter}: what a service counts with a {@link Counter} and measures
 *   with a {@link Histogram}, at most as many sets of attributes as the limits allow, past which a
 *   point is counted under {@link OVERFLOW}, with the {@link Temporality} it is given;
 *   {@link Meter.prometheus} writes them as Prometheus' text.
 * - {@link Logging} and {@link Logger}: what a service writes of its work as a {@link LogRecord} of
 *   a {@link Severity}, carrying the trace and the span it was written in.
 *
 * A time is a `bigint` of nanoseconds since the Unix epoch, as OTLP writes it.
 */

export {
    Attribute,
    Double,
    type Held,
    type HeldOne,
    type One,
    type Scrub,
    type Value,
    held,
} from './attribute.ts';
export { nanos } from './clock.ts';
export {
    MOST_MEMBERS,
    type ReceivedHeader,
    SpanContext,
    SpanId,
    TRACEPARENT,
    TRACESTATE,
    TraceId,
    TraceState,
    TraceStateError,
    type TraceStateKind,
    TraceparentError,
    type TraceparentKind,
    readTraceparent,
} from '@nightworksio/lunarlight-http';
export {
    type Counts,
    Endpoint,
    Export,
    ExportError,
    type ExportKind,
    MOST_ANSWER,
} from './export.ts';
export {
    GRPC,
    GRPC_MESSAGE,
    GRPC_OK,
    GRPC_RETRYABLE,
    GRPC_STATUS,
    GRPC_UNKNOWN,
    framed,
    grpcPath,
    grpcStatus,
    unframed,
} from './grpc.ts';
export { jsonLogs, jsonMetrics, jsonTraces } from './json.ts';
export { Limits } from './limits.ts';
export { type LogParts, LogRecord, Logger, Logging } from './log.ts';
export {
    type Counted,
    Counter,
    DEFAULT_BOUNDS,
    type Data,
    Histogram,
    type HistogramPoint,
    Meter,
    Metering,
    type Metric,
    type NumberPoint,
    OVERFLOW,
    type PointValue,
    SECONDS_BOUNDS,
    TEMPORALITIES,
    type Temporality,
    histogramPoint,
    numberPoint,
    pointsOf,
    temporalityNumber,
} from './metric.ts';
export { Resource, SCOPE, SERVICE, Scope } from './otlp.ts';
export { PROMETHEUS, prometheusText } from './prometheus.ts';
export { FIELDS, PROTO_VERSION, protoLogs, protoMetrics, protoTraces } from './proto.ts';
export { Sending } from './sending.ts';
export { SEVERITIES, type Severity, severityNumber, severityText } from './severity.ts';
export {
    ENCODINGS,
    type Encoding,
    JSON_MEDIA,
    PROTOBUF,
    SIGNALS,
    type Signal,
    mediaType,
    recordsOf,
} from './signal.ts';
export {
    KINDS,
    type Kind,
    Span,
    type SpanParts,
    SpanRecord,
    Status,
    type StatusCode,
    kindNumber,
} from './span.ts';
export { Tracer, Tracing } from './tracer.ts';
