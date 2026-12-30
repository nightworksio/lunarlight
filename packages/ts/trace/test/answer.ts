// What this package answers for a vector of `vectors/trace/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes it. Every text passes through a redactor of the rules that
// ship.

import { textOf } from '@nightworksio/lunarlight-shared';
import { fromHex, hex } from '@nightworksio/lunarlight-encoding';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { Redactor } from '@nightworksio/lunarlight-redact';
import { Bound, Secret } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    DEFAULT_BOUNDS,
    Double,
    Endpoint,
    type Export,
    KINDS,
    Limits,
    Logging,
    Metering,
    SEVERITIES,
    SIGNALS,
    type Signal,
    SpanContext,
    Status,
    TEMPORALITIES,
    TraceState,
    Tracing,
    type Value,
    readTraceparent,
} from '../src/index.ts';

/** The collector every export of a vector is sent to. */
const COLLECTOR = 'https://collector.example/v1/';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    const [part, encoding] = String(kind).split('/');
    switch (part) {
        case 'traceparent':
            return traceparent(rest);
        case 'tracestate':
            return tracestate(rest);
        case 'context':
            return received(rest);
        case 'traces':
            return traces(String(encoding), rest);
        case 'metrics':
            return metrics(String(encoding), rest);
        case 'logs':
            return logs(String(encoding), rest);
        case 'answers':
            return answers(rest);
        case 'endpoint':
            return collector(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

function traceparent(input: Fields): unknown {
    const read = readTraceparent(text(fields(input, ['traceparent'])['traceparent']));
    return {
        trace_id: read.traceId.toString(),
        parent_id: read.spanId.toString(),
        sampled: read.sampled,
        written: read.traceparent(),
    };
}

function tracestate(input: Fields): unknown {
    const values = list(fields(input, ['tracestate'])['tracestate']).map(text);
    const state = TraceState.read(values);
    return { members: state.members(), written: state.toString() };
}

function received(input: Fields): unknown {
    const headers = list(fields(input, ['headers'])['headers']).map((header) => {
        const [name, value] = list(header);
        return [text(name), text(value)] as const;
    });
    const context = SpanContext.received(headers);
    return context === undefined ? null : shown(context);
}

/** A context as the vectors write one. */
function shown(context: SpanContext): unknown {
    return {
        trace_id: context.traceId.toString(),
        parent_id: context.spanId.toString(),
        sampled: context.sampled,
        tracestate: context.state.members(),
    };
}

/** `value`, a secret bound as `bound` says: `{ name, hosts, plain }`, or `null` for nothing. */
function held(value: string, bound: unknown): Secret {
    if (bound === null) {
        return new Secret(value);
    }
    const { name, hosts, plain } = fields(bound, ['name', 'hosts', 'plain']);
    const named = Bound.of(list(hosts).map(text));
    return new Secret(value, text(name)).boundTo(plain === true ? named.overPlain() : named);
}

/** The host of a collector, refused as `misdirected` where a secret of it is bound elsewhere. */
function collector(input: Fields): unknown {
    const given = fields(input, ['encoding', 'signal', 'url', 'url_bound', 'key_bound']);
    const url = held(text(given['url']), given['url_bound']);
    const encoding = text(given['encoding']);
    const made =
        encoding === 'grpc' ? Endpoint.grpc(url, signalOf(given['signal'])) : at(encoding, url);
    const endpoint = made.header('authorization', held('Bearer tok-4f9a', given['key_bound']));
    if (endpoint.misdirected() !== undefined) {
        throw new Elsewhere();
    }
    return { host: endpoint.host };
}

/** A secret of a collector bound to another host, as the kind a vector writes. */
class Elsewhere extends Error {
    readonly kind = 'misdirected';
}

/** The collector at `url`, posted to over HTTP in `encoding`. */
function at(encoding: string, url: Secret): Endpoint {
    return encoding === 'protobuf' ? Endpoint.protobuf(url) : Endpoint.json(url);
}

/** The signal named `name`. */
function signalOf(name: unknown): Signal {
    const found = SIGNALS.find((one) => one === name);
    if (found === undefined) {
        throw new TypeError(`no signal ${String(name)}`);
    }
    return found;
}

/** The endpoint of the encoding a case's directory names. */
function endpoint(encoding: string): Endpoint {
    return encoding === 'protobuf' ? Endpoint.protobuf(COLLECTOR) : Endpoint.json(COLLECTOR);
}

/** What `sent` carries, as a vector writes it: JSON read, or protobuf's bytes in hexadecimal digits. */
function written(encoding: string, sent: Export | undefined): unknown {
    if (sent === undefined) {
        return null;
    }
    const body = sent.request.body as Uint8Array;
    return encoding === 'protobuf' ? hex(body) : JSON.parse(String(textOf(body)));
}

/** The instant `nanos`, its digits, are after the Unix epoch, as a `Date` holds it. */
function instant(nanos: unknown): Date {
    return new Date(Number(BigInt(text(nanos)) / 1_000_000n));
}

/** The value an attribute of a case holds. */
function value(attribute: Fields): Value {
    const told = fields(attribute, [
        'key',
        ...['text', 'int', 'bool', 'double'],
        ...['texts', 'ints', 'bools', 'doubles'],
    ]);
    if (told['texts'] !== undefined) {
        return list(told['texts']).map(text);
    }
    if (told['ints'] !== undefined) {
        return list(told['ints']).map((whole) => BigInt(number(whole)));
    }
    if (told['bools'] !== undefined) {
        return list(told['bools']).map((flag) => flag === true);
    }
    if (told['doubles'] !== undefined) {
        return list(told['doubles']).map((double) => new Double(number(double)));
    }
    if (told['text'] !== undefined) {
        return text(told['text']);
    }
    if (told['int'] !== undefined) {
        return BigInt(number(told['int']));
    }
    if (told['bool'] !== undefined) {
        return told['bool'] === true;
    }
    return new Double(number(told['double']));
}

/** The attributes of a case, each a key and its value. */
function attributes(given: unknown): [string, Value][] {
    return list(given).map((attribute) => {
        const told = fields(attribute);
        return [text(told['key']), value(told)];
    });
}

/** The context a span or a record is told it was received in. */
function context(given: unknown): SpanContext {
    const { traceparent, tracestate } = fields(given, ['traceparent', 'tracestate']);
    const state = optional(tracestate);
    return readTraceparent(text(traceparent)).withState(
        TraceState.read(state === undefined ? [] : [state]),
    );
}

/** The bytes `digits` write. */
function bytes(digits: unknown): number[] {
    return [...(fromHex(text(digits)) ?? [])];
}

function traces(encoding: string, input: Fields): unknown {
    const read = fields(input, ['service', 'resource', 'bytes', 'spans']);
    const spans = list(read['spans']).map((span) =>
        fields(span, [
            'name',
            'kind',
            'trace_id',
            'span_id',
            'parent',
            'start',
            'end',
            'attributes',
            'status',
        ]),
    );
    const drawn = spans.flatMap((span) => [
        ...(span['parent'] === undefined ? bytes(span['trace_id']) : []),
        ...bytes(span['span_id']),
    ]);
    const tracing = new Tracing(text(read['service']), endpoint(encoding), new Redactor());
    for (const [key, told] of attributes(read['resource'])) {
        tracing.resource(key, told);
    }
    if (read['bytes'] !== undefined) {
        tracing.limits(new Limits().bytes(number(read['bytes'])));
    }
    const clock = new StoppedClock(new Date(0));
    const tracer = tracing.start(clock, (asked) => {
        asked.set(drawn.splice(0, asked.length));
    });
    const begun: SpanContext[] = [];
    for (const span of spans) {
        const parent = span['parent'];
        const above =
            parent === undefined
                ? undefined
                : Object.hasOwn(fields(parent), 'span')
                  ? begun[number(fields(parent)['span'])]
                  : context(parent);
        clock.set(instant(span['start']));
        const kind = KINDS.find((one) => one === span['kind']);
        if (kind === undefined) {
            throw new TypeError(`no kind ${String(span['kind'])}`);
        }
        const made = tracer.begin(text(span['name']), kind, above);
        if (made === undefined) {
            throw new Error('the span drew no id');
        }
        for (const [key, told] of attributes(span['attributes'])) {
            made.set(key, told);
        }
        const status = span['status'];
        if (status === 'ok') {
            made.status(Status.OK);
        } else if (status !== undefined) {
            made.status(Status.error(text(fields(status, ['error'])['error'])));
        }
        begun.push(made.context);
        clock.set(instant(span['end']));
        made.end();
    }
    return written(encoding, tracer.take());
}

function metrics(encoding: string, input: Fields): unknown {
    const read = fields(input, [
        'service',
        'temporality',
        'start',
        'series',
        'instruments',
        'steps',
    ]);
    const temporality = TEMPORALITIES.find((one) => one === read['temporality']);
    if (temporality === undefined) {
        throw new TypeError(`no temporality ${String(read['temporality'])}`);
    }
    let limits = new Limits();
    if (read['series'] !== undefined) {
        limits = limits.series(number(read['series']));
    }
    const clock = new StoppedClock(instant(read['start']));
    const meter = new Metering(text(read['service']), new Redactor(), temporality)
        .limits(limits)
        .start(clock);
    const instruments = list(read['instruments']).map((instrument) =>
        fields(instrument, ['kind', 'name', 'description', 'unit', 'bounds']),
    );
    for (const instrument of instruments) {
        const [name, description, unit] = [
            text(instrument['name']),
            optional(instrument['description']) ?? '',
            optional(instrument['unit']) ?? '',
        ];
        if (instrument['kind'] === 'counter') {
            meter.counter(name, description, unit);
        } else {
            const bounds = instrument['bounds'];
            meter.histogram(
                name,
                description,
                unit,
                bounds === undefined ? DEFAULT_BOUNDS : list(bounds).map(number),
            );
        }
    }
    const sending = endpoint(encoding);
    return list(read['steps']).map((step) => {
        const { time, record } = fields(step, ['time', 'record']);
        for (const recorded of list(record)) {
            const told = fields(recorded, ['instrument', 'value', 'attributes']);
            const named = text(told['instrument']);
            const kind = instruments.find((instrument) => instrument['name'] === named)?.['kind'];
            if (kind === 'counter') {
                meter.counter(named).add(number(told['value']), attributes(told['attributes']));
            } else {
                meter
                    .histogram(named)
                    .record(number(told['value']), attributes(told['attributes']));
            }
        }
        clock.set(instant(time));
        return encoding === 'prometheus'
            ? meter.prometheus()
            : written(encoding, meter.take(sending));
    });
}

function logs(encoding: string, input: Fields): unknown {
    const read = fields(input, ['service', 'records']);
    const clock = new StoppedClock(new Date(0));
    const logger = new Logging(text(read['service']), endpoint(encoding), new Redactor()).start(
        clock,
    );
    for (const given of list(read['records'])) {
        const record = fields(given, ['time', 'severity', 'body', 'attributes', 'context']);
        const severity = SEVERITIES.find((one) => one === record['severity']);
        if (severity === undefined) {
            throw new TypeError(`no severity ${String(record['severity'])}`);
        }
        clock.set(instant(record['time']));
        const told = record['context'];
        logger.emit(
            severity,
            text(record['body']),
            attributes(record['attributes']),
            told === undefined ? undefined : context(told),
        );
    }
    return written(encoding, logger.take());
}

/**
 * How many of `records` records of `signal`, taken in one export, the collector took of those it
 * answered `body` of, in JSON.
 */
function answers(input: Fields): unknown {
    const read = fields(input, ['signal', 'records', 'body']);
    const records = number(read['records']);
    const answer: HttpResponse = {
        status: 200,
        headers: [['content-type', 'application/json']],
        body: text(read['body']),
    };
    const sending = Endpoint.json(COLLECTOR);
    const clock = new StoppedClock(new Date(0));
    const sent = (taken: Export | undefined): number => Number(taken?.records);
    switch (read['signal']) {
        case 'traces': {
            const tracer = new Tracing('answered', sending, new Redactor()).start(clock);
            for (let made = 0; made < records; made++) {
                tracer.begin('sent', 'internal')?.end();
            }
            return tracer.settle(sent(tracer.take()), answer);
        }
        case 'metrics': {
            const meter = new Metering('answered', new Redactor(), 'cumulative').start(clock);
            const counter = meter.counter('sent');
            for (let made = 0; made < records; made++) {
                counter.add(1, [['record', BigInt(made)]]);
            }
            return meter.settle(sent(meter.take(sending)), answer);
        }
        case 'logs': {
            const logger = new Logging('answered', sending, new Redactor()).start(clock);
            for (let made = 0; made < records; made++) {
                logger.emit('info', 'sent');
            }
            return logger.settle(sent(logger.take()), answer);
        }
        default:
            throw new TypeError(`no signal ${String(read['signal'])}`);
    }
}
