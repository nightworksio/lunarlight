// What a service says of its work written as an OTLP export in JSON, as OTLP over HTTP carries it:
// its spans, its metrics and its logs.
//
// Ids are written as hexadecimal digits and the enums as their numbers, as OTLP's JSON has them, and
// a 64-bit integer as its digits in a string, as proto3's JSON writes one. A field that holds its
// default is left out. A double is written as ECMAScript writes it, and one that is no number as the
// name proto3's JSON gives it, in a string.

import { type Attribute, type Held, unfinite } from './attribute.ts';
import type { LogRecord } from './log.ts';
import { type HistogramPoint, type Metric, type NumberPoint, temporalityNumber } from './metric.ts';
import type { Resource, Scope } from './otlp.ts';
import { kindNumber, type SpanRecord } from './span.ts';
import { severityNumber, severityText } from './severity.ts';

/** The flag of a span's flags that says whether its parent's remoteness is known, which it always is here. */
const KNOWS_REMOTE = 0x100;

/** The flag of a span's flags that says its parent is another service's. */
const REMOTE = 0x200;

/** `text` as a JSON string, escaped as `JSON.stringify` escapes it. */
const quoted = (text: string): string => JSON.stringify(text);

/** `spans` of the service `resource` says, written down by `scope`, as one export of traces. */
export function jsonTraces(resource: Resource, scope: Scope, spans: readonly SpanRecord[]): string {
    return `{"resourceSpans":[{${head(resource)},"scopeSpans":[{${scoped(scope)},"spans":[${spans.map(span).join(',')}]}]}]}`;
}

/** `metrics` of the service `resource` says, read by `scope`, as one export of metrics. */
export function jsonMetrics(resource: Resource, scope: Scope, metrics: readonly Metric[]): string {
    return `{"resourceMetrics":[{${head(resource)},"scopeMetrics":[{${scoped(scope)},"metrics":[${metrics.map(metric).join(',')}]}]}]}`;
}

/** `records` of the service `resource` says, written by `scope`, as one export of logs. */
export function jsonLogs(resource: Resource, scope: Scope, records: readonly LogRecord[]): string {
    return `{"resourceLogs":[{${head(resource)},"scopeLogs":[{${scoped(scope)},"logRecords":[${records.map(log).join(',')}]}]}]}`;
}

/** `"resource":{…}`. */
function head(resource: Resource): string {
    return `"resource":{"attributes":${attributes(resource.attributes)}}`;
}

/** `"scope":{…}`. */
function scoped(scope: Scope): string {
    const version = scope.version === undefined ? '' : `,"version":${quoted(scope.version)}`;
    return `"scope":{"name":${quoted(scope.name)}${version}}`;
}

function metric(metric: Metric): string {
    let out = `{"name":${quoted(metric.name)}`;
    if (metric.description !== '') {
        out += `,"description":${quoted(metric.description)}`;
    }
    if (metric.unit !== '') {
        out += `,"unit":${quoted(metric.unit)}`;
    }
    const data = metric.data;
    const temporality = temporalityNumber(data.temporality);
    if (data.kind === 'sum') {
        const monotonic = data.monotonic ? ',"isMonotonic":true' : '';
        out += `,"sum":{"dataPoints":[${data.points.map(number).join(',')}],"aggregationTemporality":${temporality}${monotonic}}`;
    } else {
        out += `,"histogram":{"dataPoints":[${data.points.map(histogram).join(',')}],"aggregationTemporality":${temporality}}`;
    }
    return `${out}}`;
}

/** The attributes of a point, where it has any, after a comma. */
function pointAttributes(list: readonly Attribute[]): string {
    return list.length === 0 ? '' : `,"attributes":${attributes(list)}`;
}

function number(point: NumberPoint): string {
    const value = point.value;
    const said =
        value.kind === 'int'
            ? `,"asInt":"${value.value.toString()}"`
            : `,"asDouble":${double(value.value)}`;
    return `{"startTimeUnixNano":"${point.start.toString()}","timeUnixNano":"${point.time.toString()}"${said}${pointAttributes(point.attributes)}}`;
}

/** A point of a histogram. Its sum is written whatever it is, as a field marked `optional` is; its least and its most where it counted any value. */
function histogram(point: HistogramPoint): string {
    const counted = point.counted;
    const buckets = counted.buckets.map((count) => `"${count.toString()}"`).join(',');
    const bounds = point.bounds.map(double).join(',');
    const min = counted.min === undefined ? '' : `,"min":${double(counted.min)}`;
    const max = counted.max === undefined ? '' : `,"max":${double(counted.max)}`;
    return `{"startTimeUnixNano":"${point.start.toString()}","timeUnixNano":"${point.time.toString()}","count":"${counted.count.toString()}","sum":${double(counted.sum)},"bucketCounts":[${buckets}],"explicitBounds":[${bounds}]${pointAttributes(point.attributes)}${min}${max}}`;
}

/** A record. It was observed as it was written, so both its times are the one it was written at. */
function log(record: LogRecord): string {
    const time = record.time.toString();
    let out = `{"timeUnixNano":"${time}","observedTimeUnixNano":"${time}","severityNumber":${severityNumber(record.severity)},"severityText":"${severityText(record.severity)}","body":${value({ kind: 'text', value: record.body })}`;
    if (record.attributes.length > 0) {
        out += `,"attributes":${attributes(record.attributes)}`;
    }
    if (record.dropped > 0) {
        out += `,"droppedAttributesCount":${record.dropped}`;
    }
    if (record.flags > 0) {
        out += `,"flags":${record.flags}`;
    }
    if (record.traceId !== undefined && record.spanId !== undefined) {
        out += `,"traceId":"${record.traceId.toString()}","spanId":"${record.spanId.toString()}"`;
    }
    return `${out}}`;
}

/** The flags OTLP writes of `span`: the trace's own, and whether its parent is another service's, which is always known here. */
export function spanFlags(span: SpanRecord): number {
    return KNOWS_REMOTE | span.context.flags() | (span.parentIsRemote ? REMOTE : 0);
}

function span(span: SpanRecord): string {
    const context = span.context;
    let out = `{"traceId":"${context.traceId.toString()}","spanId":"${context.spanId.toString()}"`;
    if (!context.state.isEmpty()) {
        out += `,"traceState":${quoted(context.state.toString())}`;
    }
    if (span.parent !== undefined) {
        out += `,"parentSpanId":"${span.parent.toString()}"`;
    }
    out += `,"flags":${spanFlags(span)},"name":${quoted(span.name)},"kind":${kindNumber(span.kind)},"startTimeUnixNano":"${span.start.toString()}","endTimeUnixNano":"${span.end.toString()}"`;
    if (span.attributes.length > 0) {
        out += `,"attributes":${attributes(span.attributes)}`;
    }
    if (span.dropped > 0) {
        out += `,"droppedAttributesCount":${span.dropped}`;
    }
    const status = span.status;
    // An error alone has words.
    if (status.words() !== '') {
        out += `,"status":{"message":${quoted(status.words())},"code":${status.number()}}`;
    } else if (status.code !== 'unset') {
        out += `,"status":{"code":${status.number()}}`;
    }
    return `${out}}`;
}

/** `list` as OTLP's list of key and value. */
function attributes(list: readonly Attribute[]): string {
    const written = list.map(
        (attribute) => `{"key":${quoted(attribute.key)},"value":${value(attribute.held())}}`,
    );
    return `[${written.join(',')}]`;
}

/** `held` as OTLP's `AnyValue`. */
function value(held: Held): string {
    switch (held.kind) {
        case 'text':
            return `{"stringValue":${quoted(held.value)}}`;
        case 'bool':
            return `{"boolValue":${String(held.value)}}`;
        case 'int':
            return `{"intValue":"${held.value.toString()}"}`;
        case 'double':
            return `{"doubleValue":${double(held.value)}}`;
        case 'list':
            return held.value.length === 0
                ? '{"arrayValue":{}}'
                : `{"arrayValue":{"values":[${held.value.map(value).join(',')}]}}`;
    }
}

/** The double `value`: its digits, as ECMAScript writes them, or the name proto3's JSON gives one that is no number, in a string. */
export function double(value: number): string {
    const name = unfinite(value);
    return name === undefined ? String(value) : `"${name}"`;
}
