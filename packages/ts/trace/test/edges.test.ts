// What each part does at the edge of what it takes: a bound itself, a list of none, a clock read
// backwards, and each name a part is shown by.
import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type HttpResponse } from '@nightworksio/lunarlight-http';
import { Redactor } from '@nightworksio/lunarlight-redact';
import { expect, test } from 'vitest';

import {
    Endpoint,
    FIELDS,
    Limits,
    LogRecord,
    Logging,
    Metering,
    Scope,
    SpanRecord,
    Status,
    Tracing,
    histogramPoint,
    numberPoint,
    protoLogs,
    protoMetrics,
    protoTraces,
    readTraceparent,
} from '../src/index.ts';
import { Resource } from '../src/otlp.ts';
import { protoRejected } from '../src/proto.ts';
import { rejectedOf } from '../src/signal.ts';

const COLLECTOR = 'https://collector.example/v1/traces';
const PARENT = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01';
const OK: HttpResponse = { status: 200, headers: [], body: '{}' };
/** The number of the field `name`, as the crate's tables give it. */
const F = (name: string): number => FIELDS[name] ?? -1;

/** The bytes of a field of each fixed width, by its wire type. */
const FIXED: Readonly<Record<number, number>> = { 1: 8, 5: 4 };

/** A field read back: its number, and its varint or the bytes it holds. */
type Field = readonly [number, bigint | Uint8Array];

/** The varint `value`, written as protobuf writes one. */
function varint(value: bigint): number[] {
    const out: number[] = [];
    let rest = value;
    while (rest >= 0x80n) {
        out.push(Number(rest & 0x7fn) | 0x80);
        rest >>= 7n;
    }
    out.push(Number(rest));
    return out;
}

/** The fields of the message `bytes`, read as protobuf lays them out; each fixed field as its bytes. */
function fieldsOf(bytes: Uint8Array): Field[] {
    const out: Field[] = [];
    let at = 0;
    const next = (): bigint => {
        let [value, shift] = [0n, 0n];
        for (;;) {
            const byte = BigInt(bytes[at] ?? 0);
            at += 1;
            value |= (byte & 0x7fn) << shift;
            shift += 7n;
            if ((byte & 0x80n) === 0n) {
                return value;
            }
        }
    };
    while (at < bytes.length) {
        const tag = next();
        const [number, wire] = [Number(tag >> 3n), Number(tag & 7n)];
        if (wire === 0) {
            out.push([number, next()]);
        } else {
            const length = wire === 2 ? Number(next()) : (FIXED[wire] ?? 0);
            out.push([number, bytes.subarray(at, at + length)]);
            at += length;
        }
    }
    return out;
}

/** The message at the end of `path`, each step the first field of its number. */
function messageAt(bytes: Uint8Array, ...path: number[]): Uint8Array {
    let message = bytes;
    for (const number of path) {
        const found = fieldsOf(message).find(([at]) => at === number)?.[1];
        if (!(found instanceof Uint8Array)) {
            throw new Error(`no message at field ${number}`);
        }
        message = found;
    }
    return message;
}

/** The numbers of the fields of the message at the end of `path`. */
function numbersAt(bytes: Uint8Array, ...path: number[]): number[] {
    return fieldsOf(messageAt(bytes, ...path)).map(([number]) => number);
}

const resource = (): Resource => Resource.of(new Redactor(), new Limits(), 'notes', []);

test('a limit is a count, and says which one where it is given none', () => {
    const limits = new Limits();
    const refused = (set: () => unknown): unknown => {
        try {
            set();
        } catch (error) {
            return error instanceof RangeError ? error.message : error;
        }
        return 'taken';
    };
    expect([
        refused(() => limits.records(-1)),
        refused(() => limits.batch(-1)),
        refused(() => limits.attributes(-1)),
        refused(() => limits.value(-1)),
        refused(() => limits.wait(-1)),
        refused(() => limits.series(-1)),
        refused(() => limits.bytes(-1)),
    ]).toEqual([
        'the most records held is a count, not -1',
        'the most records sent at once is a count, not -1',
        'the most attributes kept is a count, not -1',
        'the most bytes of a text kept is a count, not -1',
        'the longest wait is a count, not -1',
        'the most sets of attributes is a count, not -1',
        'the most bytes held is a count, not -1',
    ]);
});

test('each part is shown by its own name, and what it says of itself', () => {
    const endpoint = Endpoint.json(COLLECTOR);
    const tracing = new Tracing('notes', endpoint, new Redactor()).restarting();
    const tracer = tracing.start(new StoppedClock(new Date(1)));
    const span = tracer.begin('work', 'server');
    const logging = new Logging('notes', endpoint, new Redactor());
    const logger = logging.start(new StoppedClock(new Date(1)));
    const metering = new Metering('notes', new Redactor(), 'delta');
    const meter = metering.start(new StoppedClock(new Date(1)));
    const context = readTraceparent(PARENT);
    const record = SpanRecord.of(new Redactor(), new Limits(), {
        name: 'x',
        kind: 'producer',
        context,
        start: 1n,
        end: 2n,
        attributes: [['a', 1]],
    });
    const log = LogRecord.of(new Redactor(), new Limits(), {
        time: 1n,
        severity: 'warn',
        body: 'x',
        context,
    });
    const named = [tracing, tracer, span, logging, logger, metering, meter, record, log].map(
        (value) => inspect(value).split(' ')[0],
    );
    expect(named).toEqual([
        'Tracing',
        'Tracer',
        'Span',
        'Logging',
        'Logger',
        'Metering',
        'Meter',
        'SpanRecord',
        'LogRecord',
    ]);
    expect(JSON.parse(JSON.stringify(tracing))).toEqual(
        expect.objectContaining({ service: 'notes', continuing: false }),
    );
    const metered = JSON.parse(JSON.stringify(metering)) as Record<string, unknown>;
    expect([metered['service'], metered['temporality'], 'scope' in metered]).toEqual([
        'notes',
        'delta',
        true,
    ]);
    const recorded = JSON.parse(JSON.stringify(record)) as Record<string, unknown>;
    expect([recorded['kind'], recorded['attributes'], JSON.stringify(recorded['context'])]).toEqual(
        ['producer', ['a: int'], JSON.stringify(context)],
    );
    expect(JSON.parse(JSON.stringify(log))).toEqual({
        severity: 'warn',
        trace: '0af7651916cd43dd8448eb211c80319c',
        span: 'b7ad6b7169203331',
    });
});

test('each signal names what a partial success rejected of it', () => {
    expect((['traces', 'metrics', 'logs'] as const).map((signal) => rejectedOf(signal))).toEqual([
        'rejectedSpans',
        'rejectedDataPoints',
        'rejectedLogRecords',
    ]);
});

test('a status said after an error but unset leaves the error, its words through the redactor', () => {
    const tracer = new Tracing('notes', Endpoint.protobuf(COLLECTOR), new Redactor()).start(
        new StoppedClock(new Date(1)),
    );
    const span = tracer.begin('work', 'internal');
    span?.status(Status.error('broke'));
    span?.status(Status.UNSET);
    span?.end();
    const body = tracer.take()?.request.body as Uint8Array;
    const status = messageAt(body, 1, 2, 2, F('SPAN_STATUS'));
    expect(fieldsOf(status)).toEqual([
        [F('STATUS_MESSAGE'), new TextEncoder().encode('broke')],
        [F('STATUS_CODE'), 2n],
    ]);
    const scrubbed = Status.error('password=hunter2').scrubbed(new Redactor(), 64);
    expect(scrubbed.words()).not.toContain('hunter2');
    expect(Status.error('abcdef').scrubbed(new Redactor(), 3).words()).toBe('abc');
});

test('protobuf leaves out what is zero or empty, and writes what was dropped and what is a double', () => {
    const context = readTraceparent(PARENT);
    const none = new Limits().attributes(0);
    const span = SpanRecord.of(new Redactor(), none, {
        name: 'x',
        kind: 'internal',
        context,
        start: 0n,
        end: 2n,
        attributes: [['a', 1]],
    });
    const spanFields = numbersAt(protoTraces(resource(), new Scope(), [span]), 1, 2, 2);
    expect(spanFields).not.toContain(F('SPAN_START'));
    expect(spanFields).toContain(F('SPAN_END'));
    expect(
        fieldsOf(messageAt(protoTraces(resource(), new Scope(), [span]), 1, 2, 2)).find(
            ([number]) => number === F('SPAN_DROPPED'),
        ),
    ).toEqual([F('SPAN_DROPPED'), 1n]);
    const log = LogRecord.of(new Redactor(), none, {
        time: 1n,
        severity: 'info',
        body: 'x',
        attributes: [['a', 1]],
    });
    expect(
        fieldsOf(messageAt(protoLogs(resource(), new Scope(), [log]), 1, 2, 2)).find(
            ([number]) => number === F('LOG_DROPPED'),
        ),
    ).toEqual([F('LOG_DROPPED'), 1n]);
    const redactor = new Redactor();
    const limits = new Limits();
    const written = protoMetrics(resource(), new Scope(), [
        {
            name: 'load',
            description: '',
            unit: '',
            data: {
                kind: 'sum',
                temporality: 'cumulative',
                monotonic: false,
                points: [numberPoint(redactor, limits, [], 1n, 2n, { kind: 'double', value: 0.5 })],
            },
        },
        {
            name: 'flat',
            description: '',
            unit: '',
            data: {
                kind: 'histogram',
                temporality: 'cumulative',
                points: [
                    histogramPoint(redactor, limits, [], 1n, 2n, [], {
                        count: 1n,
                        sum: 1,
                        min: 1,
                        max: 1,
                        buckets: [1n],
                    }),
                ],
            },
        },
    ]);
    const half = new Uint8Array(new Float64Array([0.5]).buffer);
    expect(
        fieldsOf(messageAt(written, 1, 2, 2, F('METRIC_SUM'), F('DATA_POINTS'))).find(
            ([number]) => number === F('AS_DOUBLE'),
        ),
    ).toEqual([F('AS_DOUBLE'), half]);
    const scopes = fieldsOf(messageAt(written, 1, 2)).filter(([number]) => number === 2);
    const flat = scopes[1]?.[1] as Uint8Array;
    expect(numbersAt(flat, F('METRIC_HISTOGRAM'), F('DATA_POINTS'))).not.toContain(
        F('HISTOGRAM_BOUNDS'),
    );
});

test('a partial success in protobuf is read field by field, and stops at what cannot be read', () => {
    const answer = (...bytes: number[]): bigint => protoRejected(new Uint8Array(bytes));
    const partial = [0x0a, 0x02, 0x08, 0x05];
    expect(answer(...partial)).toBe(5n);
    // A varint of more than one byte, and one cut short or past ten bytes, which is none.
    expect(answer(0x0a, 0x03, 0x08, 0x96, 0x01)).toBe(150n);
    expect(answer(0x0a, 0x02, 0x08, 0x85)).toBe(0n);
    expect(answer(0x0a, 0x0c, 0x08, ...new Array<number>(10).fill(0x81), 0x00)).toBe(0n);
    // The partial success is the first field of its number that holds a message, and its count the
    // first varint of its number.
    expect(answer(0x10, 0x07, ...partial)).toBe(5n);
    expect(answer(0x12, 0x00, ...partial)).toBe(5n);
    expect(answer(0x08, 0x07, ...partial)).toBe(5n);
    expect(answer(0x0a, 0x04, 0x10, 0x07, 0x08, 0x05)).toBe(5n);
    // A field of each fixed width is passed over whole.
    expect(answer(0x09, ...new Array<number>(8).fill(0x7f), ...partial)).toBe(5n);
    expect(answer(0x0d, 1, 2, 3, 4, ...partial)).toBe(5n);
    // A length past the message, a wire type no field is of, and a field number past 32 bits each
    // end the reading.
    expect(answer(0x0a, 0x05, 0x08, 0x05)).toBe(0n);
    expect(answer(0x0b, 0, 0, 0, 0, ...partial)).toBe(0n);
    expect(answer(...varint(1n << 35n), 0x00, ...partial)).toBe(0n);
    expect(answer(...varint(0xff_ff_ff_ffn << 3n), 0x00, ...partial)).toBe(5n);
});

test('a counter counts nothing added as a count, and keeps the most 64 bits hold', () => {
    const meter = new Metering('notes', new Redactor(), 'cumulative')
        .resource('region', 'eu')
        .start(new StoppedClock(new Date(1)));
    const counter = meter.counter('requests');
    counter.add(0);
    counter.add(2n ** 64n - 1n);
    counter.add(2n ** 64n - 1n);
    const [metric] = meter.collect();
    expect([metric?.description, metric?.unit]).toEqual(['', '']);
    const points = metric?.data.points ?? [];
    expect(points.map((point) => ('value' in point ? point.value.value : undefined))).toEqual([
        2n ** 63n - 1n,
    ]);
    const metered = new Metering('notes', new Redactor(), 'delta').start(
        new StoppedClock(new Date(1)),
    );
    metered.histogram('sizes').record(1);
    const [measured] = metered.collect();
    expect([measured?.description, measured?.unit]).toEqual(['', '']);
    // What the service says of itself is in every export.
    counter.add(1);
    const body = meter.take(Endpoint.json(COLLECTOR))?.request.body as Uint8Array;
    expect(new TextDecoder().decode(body)).toContain(
        '{"key":"region","value":{"stringValue":"eu"}}',
    );
});

test('bounds are read once each, -0 before 0, in any order they are given', () => {
    for (const given of [
        [0, -0],
        [-0, 0],
    ]) {
        const meter = new Metering('notes', new Redactor(), 'delta').start(
            new StoppedClock(new Date(1)),
        );
        meter.histogram('sizes', '', '', given).record(1);
        const [metric] = meter.collect();
        const bounds = metric?.data.kind === 'histogram' ? metric.data.points[0]?.bounds : [];
        expect(bounds?.length).toBe(1);
        expect(Object.is(bounds?.[0], -0)).toBe(true);
    }
});

test('a series is matched by every attribute it holds, not by those it shares', () => {
    const meter = new Metering('notes', new Redactor(), 'delta').start(
        new StoppedClock(new Date(1)),
    );
    const counter = meter.counter('requests');
    counter.add(1, [
        ['a', 1],
        ['b', 2],
    ]);
    counter.add(1, [['a', 1]]);
    counter.add(1, [
        ['a', 1],
        ['b', 2],
    ]);
    const [metric] = meter.collect();
    expect(metric?.data.points.length).toBe(2);
});

test('a metric’s name that begins with a digit is written after a `_`, and a name with one later as it is', () => {
    const meter = new Metering('notes', new Redactor(), 'cumulative').start(
        new StoppedClock(new Date(1)),
    );
    meter.counter('a1').add(1);
    meter.counter('1a').add(1);
    expect(meter.prometheus()).toBe(
        '# TYPE a1_total counter\na1_total 1\n# TYPE _1a_total counter\n_1a_total 1\n',
    );
});

test('a whole batch is due, and a record ended after the clock reads has waited none', () => {
    const clock = new StoppedClock(new Date(10));
    const logger = new Logging('notes', Endpoint.json(COLLECTOR), new Redactor())
        .limits(new Limits().batch(2).wait(100))
        .start(clock);
    logger.emit('info', 'one');
    logger.emit('info', 'two');
    expect(logger.due()).toBe(true);
    const waiting = new Logging('notes', Endpoint.json(COLLECTOR), new Redactor())
        .limits(new Limits().batch(10).wait(0))
        .start(clock);
    waiting.emit('info', 'one');
    clock.set(new Date(5));
    expect(waiting.due()).toBe(true);
});

test('a record that does not fit the bytes left is dropped alone until what is held is taken', () => {
    // A record of a body of one letter counts for 257.
    const logger = new Logging('notes', Endpoint.json(COLLECTOR), new Redactor())
        .limits(new Limits().batch(1).bytes(514))
        .start(new StoppedClock(new Date(10)));
    const told = (body: string): number[] => {
        logger.emit('info', body);
        return [logger.pending(), logger.counts().dropped];
    };
    expect(['a', 'bc', 'd', 'e'].map(told)).toEqual([
        [1, 0],
        [1, 1],
        [2, 1],
        [2, 2],
    ]);
    // The one taken gives its bytes back, and no more than its own.
    expect(logger.take()?.records).toBe(1);
    expect(['fg', 'h'].map(told)).toEqual([
        [1, 3],
        [2, 3],
    ]);
});

test('what is held is due once it takes half of the bytes', () => {
    const due = (bytes: number): boolean[] => {
        const logger = new Logging('notes', Endpoint.json(COLLECTOR), new Redactor())
            .limits(new Limits().bytes(bytes))
            .start(new StoppedClock(new Date(10)));
        const before = logger.due();
        logger.emit('info', 'a');
        return [before, logger.due()];
    };
    expect(due(514)).toEqual([false, true]);
    expect(due(515)).toEqual([false, false]);
    // Nothing is held where nothing may be.
    expect(due(0)).toEqual([false, false]);
});

test('a flush sends what was held as it was called, and leaves what came while it sent', async () => {
    const logger = new Logging('notes', Endpoint.json(COLLECTOR), new Redactor())
        .limits(new Limits().batch(2))
        .start(new StoppedClock(new Date(1)));
    logger.emit('info', 'one');
    logger.emit('info', 'two');
    const sent = await logger.flush(() => {
        logger.emit('info', 'three');
        logger.emit('info', 'four');
        return OK;
    });
    expect([sent, logger.pending()]).toEqual([2, 2]);
});
