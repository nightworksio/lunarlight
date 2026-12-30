// What a service says of its work written as an OTLP export in binary protobuf, as OTLP over HTTP
// and over gRPC carry it, by an encoder of its own: the few messages OTLP sends need a writer of
// varints, of fixed widths and of lengths, and no generated code.
//
// Every field number is the one `opentelemetry-proto` gives it at the version `PROTO_VERSION` names,
// each written beside the message and the field it is in. A field is written in the order of its
// number, as protobuf's own encoders write one, and a field that holds its default is left out, as
// proto3 has it, but for a field of a `oneof` or one marked `optional`, whose presence is what it
// says.

import { utf8 } from '@nightworksio/lunarlight-shared';

import type { Attribute, Held } from './attribute.ts';
import { spanFlags } from './json.ts';
import type { LogRecord } from './log.ts';
import { type HistogramPoint, type Metric, type NumberPoint, temporalityNumber } from './metric.ts';
import type { Resource, Scope } from './otlp.ts';
import { kindNumber, type SpanRecord } from './span.ts';
import { severityNumber, severityText } from './severity.ts';

/** The release of `opentelemetry-proto` whose field numbers this writes. */
export const PROTO_VERSION = '1.12.0';

/**
 * The field numbers of every message written, by the message's name in `opentelemetry-proto` and
 * the field's: what {@link PROTO_VERSION} gives them.
 */
const F = Object.freeze({
    /** `Export…ServiceRequest.resource_…`. */
    REQUEST_RESOURCES: 1,
    /** `Resource….resource`. */
    RESOURCE: 1,
    /** `Resource….scope_…`. */
    SCOPES: 2,
    /** `Scope….scope`. */
    SCOPE: 1,
    /** `ScopeSpans.spans`, `ScopeMetrics.metrics` and `ScopeLogs.log_records`. */
    RECORDS: 2,
    /** `Resource.attributes`. */
    RESOURCE_ATTRIBUTES: 1,
    /** `InstrumentationScope.name`. */
    SCOPE_NAME: 1,
    /** `InstrumentationScope.version`. */
    SCOPE_VERSION: 2,
    /** `KeyValue.key`. */
    KEY: 1,
    /** `KeyValue.value`. */
    VALUE: 2,
    /** `AnyValue.string_value`. */
    STRING_VALUE: 1,
    /** `AnyValue.bool_value`. */
    BOOL_VALUE: 2,
    /** `AnyValue.int_value`. */
    INT_VALUE: 3,
    /** `AnyValue.double_value`. */
    DOUBLE_VALUE: 4,
    /** `AnyValue.array_value`. */
    ARRAY_VALUE: 5,
    /** `ArrayValue.values`. */
    ARRAY_VALUES: 1,
    /** `Span.trace_id`. */
    SPAN_TRACE_ID: 1,
    /** `Span.span_id`. */
    SPAN_SPAN_ID: 2,
    /** `Span.trace_state`. */
    SPAN_TRACE_STATE: 3,
    /** `Span.parent_span_id`. */
    SPAN_PARENT_SPAN_ID: 4,
    /** `Span.name`. */
    SPAN_NAME: 5,
    /** `Span.kind`. */
    SPAN_KIND: 6,
    /** `Span.start_time_unix_nano`. */
    SPAN_START: 7,
    /** `Span.end_time_unix_nano`. */
    SPAN_END: 8,
    /** `Span.attributes`. */
    SPAN_ATTRIBUTES: 9,
    /** `Span.dropped_attributes_count`. */
    SPAN_DROPPED: 10,
    /** `Span.status`. */
    SPAN_STATUS: 15,
    /** `Span.flags`. */
    SPAN_FLAGS: 16,
    /** `Status.message`. */
    STATUS_MESSAGE: 2,
    /** `Status.code`. */
    STATUS_CODE: 3,
    /** `Metric.name`. */
    METRIC_NAME: 1,
    /** `Metric.description`. */
    METRIC_DESCRIPTION: 2,
    /** `Metric.unit`. */
    METRIC_UNIT: 3,
    /** `Metric.sum`. */
    METRIC_SUM: 7,
    /** `Metric.histogram`. */
    METRIC_HISTOGRAM: 9,
    /** `Sum.data_points` and `Histogram.data_points`. */
    DATA_POINTS: 1,
    /** `Sum.aggregation_temporality` and `Histogram.aggregation_temporality`. */
    TEMPORALITY: 2,
    /** `Sum.is_monotonic`. */
    MONOTONIC: 3,
    /** `NumberDataPoint.start_time_unix_nano` and `HistogramDataPoint.start_time_unix_nano`. */
    POINT_START: 2,
    /** `NumberDataPoint.time_unix_nano` and `HistogramDataPoint.time_unix_nano`. */
    POINT_TIME: 3,
    /** `NumberDataPoint.as_double`. */
    AS_DOUBLE: 4,
    /** `NumberDataPoint.as_int`. */
    AS_INT: 6,
    /** `NumberDataPoint.attributes`. */
    NUMBER_ATTRIBUTES: 7,
    /** `HistogramDataPoint.count`. */
    HISTOGRAM_COUNT: 4,
    /** `HistogramDataPoint.sum`. */
    HISTOGRAM_SUM: 5,
    /** `HistogramDataPoint.bucket_counts`. */
    HISTOGRAM_BUCKETS: 6,
    /** `HistogramDataPoint.explicit_bounds`. */
    HISTOGRAM_BOUNDS: 7,
    /** `HistogramDataPoint.attributes`. */
    HISTOGRAM_ATTRIBUTES: 9,
    /** `HistogramDataPoint.min`. */
    HISTOGRAM_SMALLEST: 11,
    /** `HistogramDataPoint.max`. */
    HISTOGRAM_LARGEST: 12,
    /** `LogRecord.time_unix_nano`. */
    LOG_TIME: 1,
    /** `LogRecord.severity_number`. */
    LOG_SEVERITY_NUMBER: 2,
    /** `LogRecord.severity_text`. */
    LOG_SEVERITY_TEXT: 3,
    /** `LogRecord.body`. */
    LOG_BODY: 5,
    /** `LogRecord.attributes`. */
    LOG_ATTRIBUTES: 6,
    /** `LogRecord.dropped_attributes_count`. */
    LOG_DROPPED: 7,
    /** `LogRecord.flags`. */
    LOG_FLAGS: 8,
    /** `LogRecord.trace_id`. */
    LOG_TRACE_ID: 9,
    /** `LogRecord.span_id`. */
    LOG_SPAN_ID: 10,
    /** `LogRecord.observed_time_unix_nano`. */
    LOG_OBSERVED: 11,
    /** `Export…ServiceResponse.partial_success`. */
    PARTIAL_SUCCESS: 1,
    /** `Export…PartialSuccess.rejected_…`. */
    REJECTED: 1,
});

/**
 * The field numbers of every message written, by the message's name in `opentelemetry-proto` and
 * the field's: what {@link PROTO_VERSION} gives them, as the crate's tables name them.
 */
export const FIELDS: Readonly<Record<string, number>> = F;

/** How a field's value is laid out: protobuf's wire types. */
const VARINT = 0;
const FIXED64 = 1;
const LENGTH = 2;
const FIXED32 = 5;

/** A message being written. */
class Writer {
    readonly bytes: number[] = [];

    varint(value: bigint): void {
        let left = BigInt.asUintN(64, value);
        while (left >= 0x80n) {
            // The low seven bits, with the bit that says more follow.
            this.bytes.push(Number(left & 0x7fn) | 0x80);
            left >>= 7n;
        }
        this.bytes.push(Number(left));
    }

    /** `bytes`, as they are, one at a time: a message may be longer than a call takes arguments. */
    raw(bytes: Uint8Array | readonly number[]): void {
        for (const byte of bytes) {
            this.bytes.push(byte);
        }
    }

    tag(field: number, wire: number): void {
        this.varint(BigInt((field << 3) | wire));
    }

    /** A varint field, left out where it is zero. */
    uint(field: number, value: number): void {
        if (value !== 0) {
            this.tag(field, VARINT);
            this.varint(BigInt(value));
        }
    }

    /** A field of eight bytes, little-endian, written whatever it is: a `oneof`'s or an `optional`'s. */
    eight(field: number, write: (view: DataView) => void): void {
        this.tag(field, FIXED64);
        const view = new DataView(new ArrayBuffer(8));
        write(view);
        this.raw(new Uint8Array(view.buffer));
    }

    /** A field of eight bytes, little-endian, left out where it is zero. */
    fixed64(field: number, value: bigint): void {
        if (value !== 0n) {
            this.eight(field, (view) => {
                view.setBigUint64(0, value, true);
            });
        }
    }

    /** A field of four bytes, little-endian, left out where it is zero. */
    fixed32(field: number, value: number): void {
        if (value !== 0) {
            this.tag(field, FIXED32);
            const view = new DataView(new ArrayBuffer(4));
            view.setUint32(0, value, true);
            this.raw(new Uint8Array(view.buffer));
        }
    }

    /** A double, written whatever it is: a field whose presence says it. */
    double(field: number, value: number): void {
        this.eight(field, (view) => {
            view.setFloat64(0, value, true);
        });
    }

    /** Bytes, written whatever they are: a field whose presence says them. */
    many(field: number, bytes: Uint8Array | readonly number[]): void {
        this.tag(field, LENGTH);
        this.varint(BigInt(bytes.length));
        this.raw(bytes);
    }

    /** Text, left out where it is empty. */
    text(field: number, text: string): void {
        if (text !== '') {
            this.many(field, utf8(text));
        }
    }

    /** The message `write` writes, as the field `field`, written whatever it holds. */
    message(field: number, write: (out: Writer) => void): void {
        const inner = new Writer();
        write(inner);
        this.many(field, inner.bytes);
    }

    /** Each of `values` as eight bytes, packed in one field, left out where there are none. */
    packed(field: number, values: readonly (bigint | number)[]): void {
        if (values.length === 0) {
            return;
        }
        const view = new DataView(new ArrayBuffer(8 * values.length));
        values.forEach((value, at) => {
            if (typeof value === 'bigint') {
                view.setBigUint64(8 * at, value, true);
            } else {
                view.setFloat64(8 * at, value, true);
            }
        });
        this.many(field, new Uint8Array(view.buffer));
    }
}

/** `spans` of the service `resource` says, written down by `scope`, as one `ExportTraceServiceRequest`. */
export function protoTraces(
    resource: Resource,
    scope: Scope,
    spans: readonly SpanRecord[],
): Uint8Array<ArrayBuffer> {
    return exported(resource, scope, (out) => {
        for (const span of spans) {
            out.message(F.RECORDS, (inner) => {
                writeSpan(inner, span);
            });
        }
    });
}

/** `metrics` of the service `resource` says, read by `scope`, as one `ExportMetricsServiceRequest`. */
export function protoMetrics(
    resource: Resource,
    scope: Scope,
    metrics: readonly Metric[],
): Uint8Array<ArrayBuffer> {
    return exported(resource, scope, (out) => {
        for (const metric of metrics) {
            out.message(F.RECORDS, (inner) => {
                writeMetric(inner, metric);
            });
        }
    });
}

/** `records` of the service `resource` says, written by `scope`, as one `ExportLogsServiceRequest`. */
export function protoLogs(
    resource: Resource,
    scope: Scope,
    records: readonly LogRecord[],
): Uint8Array<ArrayBuffer> {
    return exported(resource, scope, (out) => {
        for (const record of records) {
            out.message(F.RECORDS, (inner) => {
                writeLog(inner, record);
            });
        }
    });
}

/** One resource and one scope, and what `records` writes in it: the three requests are alike in all but what their scope holds. */
function exported(
    resource: Resource,
    scope: Scope,
    records: (out: Writer) => void,
): Uint8Array<ArrayBuffer> {
    const out = new Writer();
    out.message(F.REQUEST_RESOURCES, (request) => {
        request.message(F.RESOURCE, (inner) => {
            attributes(inner, F.RESOURCE_ATTRIBUTES, resource.attributes);
        });
        request.message(F.SCOPES, (scopes) => {
            scopes.message(F.SCOPE, (inner) => {
                inner.text(F.SCOPE_NAME, scope.name);
                inner.text(F.SCOPE_VERSION, scope.version ?? '');
            });
            records(scopes);
        });
    });
    return Uint8Array.from(out.bytes);
}

function writeSpan(out: Writer, span: SpanRecord): void {
    const context = span.context;
    out.many(F.SPAN_TRACE_ID, context.traceId.toBytes());
    out.many(F.SPAN_SPAN_ID, context.spanId.toBytes());
    out.text(F.SPAN_TRACE_STATE, context.state.toString());
    if (span.parent !== undefined) {
        out.many(F.SPAN_PARENT_SPAN_ID, span.parent.toBytes());
    }
    out.text(F.SPAN_NAME, span.name);
    out.uint(F.SPAN_KIND, kindNumber(span.kind));
    out.fixed64(F.SPAN_START, span.start);
    out.fixed64(F.SPAN_END, span.end);
    attributes(out, F.SPAN_ATTRIBUTES, span.attributes);
    out.uint(F.SPAN_DROPPED, span.dropped);
    const status = span.status;
    if (status.code !== 'unset') {
        out.message(F.SPAN_STATUS, (inner) => {
            inner.text(F.STATUS_MESSAGE, status.words());
            inner.uint(F.STATUS_CODE, status.number());
        });
    }
    out.fixed32(F.SPAN_FLAGS, spanFlags(span));
}

function writeMetric(out: Writer, metric: Metric): void {
    out.text(F.METRIC_NAME, metric.name);
    out.text(F.METRIC_DESCRIPTION, metric.description);
    out.text(F.METRIC_UNIT, metric.unit);
    const data = metric.data;
    const temporality = temporalityNumber(data.temporality);
    if (data.kind === 'sum') {
        out.message(F.METRIC_SUM, (sum) => {
            for (const point of data.points) {
                sum.message(F.DATA_POINTS, (inner) => {
                    writeNumber(inner, point);
                });
            }
            sum.uint(F.TEMPORALITY, temporality);
            sum.uint(F.MONOTONIC, data.monotonic ? 1 : 0);
        });
    } else {
        out.message(F.METRIC_HISTOGRAM, (histogram) => {
            for (const point of data.points) {
                histogram.message(F.DATA_POINTS, (inner) => {
                    writeHistogram(inner, point);
                });
            }
            histogram.uint(F.TEMPORALITY, temporality);
        });
    }
}

function writeNumber(out: Writer, point: NumberPoint): void {
    out.fixed64(F.POINT_START, point.start);
    out.fixed64(F.POINT_TIME, point.time);
    const value = point.value;
    if (value.kind === 'double') {
        out.double(F.AS_DOUBLE, value.value);
    } else {
        // An `sfixed64`, written whatever it is, as a field of a `oneof`.
        out.eight(F.AS_INT, (view) => {
            view.setBigInt64(0, value.value, true);
        });
    }
    attributes(out, F.NUMBER_ATTRIBUTES, point.attributes);
}

function writeHistogram(out: Writer, point: HistogramPoint): void {
    const counted = point.counted;
    out.fixed64(F.POINT_START, point.start);
    out.fixed64(F.POINT_TIME, point.time);
    out.fixed64(F.HISTOGRAM_COUNT, counted.count);
    out.double(F.HISTOGRAM_SUM, counted.sum);
    out.packed(F.HISTOGRAM_BUCKETS, counted.buckets);
    out.packed(F.HISTOGRAM_BOUNDS, point.bounds);
    attributes(out, F.HISTOGRAM_ATTRIBUTES, point.attributes);
    if (counted.min !== undefined) {
        out.double(F.HISTOGRAM_SMALLEST, counted.min);
    }
    if (counted.max !== undefined) {
        out.double(F.HISTOGRAM_LARGEST, counted.max);
    }
}

function writeLog(out: Writer, record: LogRecord): void {
    out.fixed64(F.LOG_TIME, record.time);
    out.uint(F.LOG_SEVERITY_NUMBER, severityNumber(record.severity));
    out.text(F.LOG_SEVERITY_TEXT, severityText(record.severity));
    out.message(F.LOG_BODY, (inner) => {
        value(inner, { kind: 'text', value: record.body });
    });
    attributes(out, F.LOG_ATTRIBUTES, record.attributes);
    out.uint(F.LOG_DROPPED, record.dropped);
    out.fixed32(F.LOG_FLAGS, record.flags);
    if (record.traceId !== undefined) {
        out.many(F.LOG_TRACE_ID, record.traceId.toBytes());
    }
    if (record.spanId !== undefined) {
        out.many(F.LOG_SPAN_ID, record.spanId.toBytes());
    }
    out.fixed64(F.LOG_OBSERVED, record.time);
}

/** Each of `list` as a `KeyValue` in the field `field`. */
function attributes(out: Writer, field: number, list: readonly Attribute[]): void {
    for (const attribute of list) {
        out.message(field, (inner) => {
            inner.text(F.KEY, attribute.key);
            inner.message(F.VALUE, (any) => {
                value(any, attribute.held());
            });
        });
    }
}

/** `value` as the one field of an `AnyValue` it sets, written whatever it holds, as a field of a `oneof`. */
function value(out: Writer, held: Held): void {
    switch (held.kind) {
        case 'text':
            out.many(F.STRING_VALUE, utf8(held.value));
            break;
        case 'bool':
            out.tag(F.BOOL_VALUE, VARINT);
            out.varint(held.value ? 1n : 0n);
            break;
        case 'int':
            out.tag(F.INT_VALUE, VARINT);
            // An `int64` is written as the varint of its two's complement.
            out.varint(held.value);
            break;
        case 'double':
            out.double(F.DOUBLE_VALUE, held.value);
            break;
        case 'list':
            out.message(F.ARRAY_VALUE, (inner) => {
                for (const each of held.value) {
                    inner.message(F.ARRAY_VALUES, (one) => {
                        value(one, each);
                    });
                }
            });
            break;
    }
}

/** A field read: what its wire type lays out. */
type Read =
    | { readonly wire: 'varint'; readonly value: bigint }
    | { readonly wire: 'length'; readonly bytes: Uint8Array }
    | { readonly wire: 'other' };

/**
 * How many records a collector's answer in protobuf says it did not take: its `partial_success`'s
 * count of those rejected; none where it says nothing that can be read.
 */
export function protoRejected(answer: Uint8Array): bigint {
    const partial = fields(answer).find(
        ([number, read]) => number === F.PARTIAL_SUCCESS && read.wire === 'length',
    );
    if (partial?.[1].wire !== 'length') {
        return 0n;
    }
    const rejected = fields(partial[1].bytes).find(
        ([number, read]) => number === F.REJECTED && read.wire === 'varint',
    );
    return rejected?.[1].wire === 'varint' ? rejected[1].value : 0n;
}

/** Each field of the message `bytes`, by its number, until the first that cannot be read. */
function fields(bytes: Uint8Array): [number, Read][] {
    const read: [number, Read][] = [];
    let at = 0;
    for (;;) {
        const tag = varintAt(bytes, at);
        if (tag === undefined || tag[0] >> 3n > 0xff_ff_ff_ffn) {
            return read;
        }
        const field = fieldAt(bytes, tag[1], Number(tag[0] & 7n));
        if (field === undefined) {
            return read;
        }
        read.push([Number(tag[0] >> 3n), field[0]]);
        at = field[1];
    }
}

/**
 * The value of wire type `wire` that begins at `at` in `bytes`, and where what follows it begins;
 * none where a varint or a length runs past them, or it is of a wire type no field of OTLP's is.
 */
function fieldAt(bytes: Uint8Array, at: number, wire: number): [Read, number] | undefined {
    if (wire === VARINT) {
        const value = varintAt(bytes, at);
        return value === undefined ? undefined : [{ wire: 'varint', value: value[0] }, value[1]];
    }
    if (wire === LENGTH) {
        const length = varintAt(bytes, at);
        if (length === undefined || length[0] > BigInt(bytes.length - length[1])) {
            return undefined;
        }
        const end = length[1] + Number(length[0]);
        return [{ wire: 'length', bytes: bytes.subarray(length[1], end) }, end];
    }
    if (wire !== FIXED64 && wire !== FIXED32) {
        return undefined;
    }
    // One that runs past them is the last: nothing is read past their end.
    return [{ wire: 'other' }, at + (wire === FIXED64 ? 8 : 4)];
}

/**
 * The varint at `at` in `bytes`, and where what follows it begins; none where it runs past them or
 * past ten bytes.
 */
function varintAt(bytes: Uint8Array, at: number): [bigint, number] | undefined {
    let value = 0n;
    for (let place = 0; place < 10 && at + place < bytes.length; place++) {
        const byte = Number(bytes[at + place]);
        value |= BigInt(byte & 0x7f) << BigInt(7 * place);
        if ((byte & 0x80) === 0) {
            return [BigInt.asUintN(64, value), at + place + 1];
        }
    }
    return undefined;
}
