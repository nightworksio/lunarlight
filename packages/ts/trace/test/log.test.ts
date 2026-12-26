import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { hex } from '@nightworksio/lunarlight-encoding';
import { type HttpResponse } from '@nightworksio/lunarlight-http';
import { Redactor } from '@nightworksio/lunarlight-redact';
import { expect, test } from 'vitest';

import {
    Endpoint,
    Limits,
    LogRecord,
    Logging,
    Metering,
    Scope,
    type Value,
    readTraceparent,
} from '../src/index.ts';

const COLLECTOR = 'https://collector.example/v1/logs';
const OK: HttpResponse = { status: 200, headers: [], body: '{}' };

test('a logger keeps each record through the redactor, and sends what it holds', async () => {
    const clock = new StoppedClock(new Date(2000));
    const logger = new Logging('notes', Endpoint.json(COLLECTOR), new Redactor())
        .resource('version', '1.0')
        .limits(new Limits().attributes(1).records(2).batch(3).wait(10))
        .scope(new Scope('mine'))
        .start(clock);
    expect(logger.due()).toBe(false);
    logger.emit('trace', 'first');
    expect(logger.due()).toBe(false);
    clock.advance(10);
    expect(logger.due()).toBe(true);
    expect(logger.take()?.records).toBe(1);
    logger.emit('warn', 'password=hunter2 was given', [
        ['a', 1],
        ['b', 2],
    ]);
    logger.emit('error', 'second');
    logger.emit('fatal', 'dropped');
    expect([logger.pending(), logger.counts().dropped]).toEqual([2, 1]);
    expect(inspect(logger)).toContain('pending: 2');
    const sent = logger.take();
    expect(JSON.parse(new TextDecoder().decode(sent?.request.body as Uint8Array))).toHaveProperty(
        'resourceLogs',
    );
    expect(new TextDecoder().decode(sent?.request.body as Uint8Array)).toContain(
        '"droppedAttributesCount":1',
    );
    expect(logger.settle(2, OK)).toBe(2);
    expect(await logger.flush(() => OK)).toBe(0);
    expect(logger.counts()).toEqual(expect.objectContaining({ ended: 3, sent: 2 }));
});

test('a record carries the span it was written in, and shows no text', () => {
    const context = readTraceparent('00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-00');
    const record = LogRecord.of(new Redactor(), new Limits(), {
        time: 5n,
        severity: 'debug',
        body: 'hunter2',
        context,
    });
    expect([record.traceId?.toString(), record.spanId?.toString(), record.flags]).toEqual([
        '0af7651916cd43dd8448eb211c80319c',
        'b7ad6b7169203331',
        0,
    ]);
    expect([inspect(record), JSON.stringify(record)].join()).not.toContain('hunter2');
    const logging = new Logging('notes', Endpoint.json(COLLECTOR), new Redactor());
    expect(inspect(logging)).toContain("host: 'collector.example'");
});

test('a list is written as an array of OTLP’s values, in JSON, in protobuf and as a label', () => {
    const told: [string, Value][] = [
        ['t', ['a"', 'b']],
        ['d', [0.5, NaN]],
        ['i', [1]],
        ['n', []],
    ];
    const body = (endpoint: Endpoint) => {
        const logger = new Logging('s', endpoint, new Redactor()).start(
            new StoppedClock(new Date(0)),
        );
        logger.emit('info', 'b', told);
        return logger.take()?.request.body as Uint8Array;
    };
    expect(new TextDecoder().decode(body(Endpoint.json(COLLECTOR)))).toContain(
        [
            '"attributes":[{"key":"t","value":{"arrayValue":{"values":[{"stringValue":"a\\""},{"stringValue":"b"}]}}}',
            '{"key":"d","value":{"arrayValue":{"values":[{"doubleValue":0.5},{"doubleValue":"NaN"}]}}}',
            '{"key":"i","value":{"arrayValue":{"values":[{"intValue":"1"}]}}}',
            '{"key":"n","value":{"arrayValue":{}}}]',
        ].join(),
    );
    const bytes = hex(body(Endpoint.protobuf(COLLECTOR)));
    // Each is a `KeyValue`: its key, and an `AnyValue` whose field 5 holds each value as field 1.
    expect(bytes).toContain('0a0174120d2a0b0a040a0261220a030a0162');
    expect(bytes).toContain('0a016912062a040a021801');
    expect(bytes).toContain('0a016e12022a00');
    const meter = new Metering('s', new Redactor(), 'cumulative').start(
        new StoppedClock(new Date(0)),
    );
    meter.counter('c', '', '').add(1, told);
    expect(meter.prometheus()).toContain(
        String.raw`c_total{d="[0.5,\"NaN\"]",i="[1]",n="[]",t="[\"a\\\"\",\"b\"]"} 1`,
    );
});
