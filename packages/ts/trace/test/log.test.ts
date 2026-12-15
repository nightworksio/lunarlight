import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type HttpResponse } from '@nightworksio/lunarlight-http';
import { Redactor } from '@nightworksio/lunarlight-redact';
import { expect, test } from 'vitest';

import { Endpoint, Limits, LogRecord, Logging, Scope, readTraceparent } from '../src/index.ts';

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
