// What a service says of its work, as OTLP sends each apart, and how what is sent is written.

/**
 * What a service says of its work, as OTLP sends each apart: to its own address, as a request of
 * its own. Its word is the last part of the path OTLP over HTTP sends it to, `/v1/<name>`.
 */
export type Signal = 'traces' | 'metrics' | 'logs';

/** Every signal, in the order OTLP numbers them. */
export const SIGNALS: readonly Signal[] = Object.freeze(['traces', 'metrics', 'logs']);

/** What a collector counts of `signal`, as an error names what was lost. */
export function recordsOf(signal: Signal): string {
    return { traces: 'spans', metrics: 'data points', logs: 'log records' }[signal];
}

/** The member of a partial success, in OTLP's JSON, that says how many of `signal` it did not take. */
export function rejectedOf(signal: Signal): string {
    return { traces: 'rejectedSpans', metrics: 'rejectedDataPoints', logs: 'rejectedLogRecords' }[
        signal
    ];
}

/**
 * How what is sent is written, and so how a collector's answer is read: OTLP over HTTP in JSON or in
 * binary protobuf, or OTLP over gRPC, binary protobuf in a gRPC frame over HTTP/2.
 */
export type Encoding = 'json' | 'protobuf' | 'grpc';

/** Every encoding. */
export const ENCODINGS: readonly Encoding[] = Object.freeze(['json', 'protobuf', 'grpc']);

/** The media type of OTLP over HTTP in JSON. */
export const JSON_MEDIA = 'application/json';

/** The media type of OTLP over HTTP in binary protobuf. */
export const PROTOBUF = 'application/x-protobuf';

/** The media type a request of `encoding` says its body is. */
export function mediaType(encoding: Encoding): string {
    return { json: JSON_MEDIA, protobuf: PROTOBUF, grpc: 'application/grpc' }[encoding];
}
