import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { HttpError, type HttpRequest, type HttpResponse } from '@nightworksio/lunarlight-http';
import { Redactor } from '@nightworksio/lunarlight-redact';
import { expect, test } from 'vitest';

import {
    Endpoint,
    ExportError,
    Limits,
    Scope,
    SpanRecord,
    Status,
    Tracing,
    jsonTraces,
    nanos,
    readTraceparent,
} from '../src/index.ts';
import { Resource } from '../src/otlp.ts';

const COLLECTOR = 'https://collector.example/v1/traces';
const PARENT = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-00';
const OK: HttpResponse = { status: 200, headers: [], body: '{}' };

function tracing(limits = new Limits()): Tracing {
    return new Tracing('notes', Endpoint.json(COLLECTOR), new Redactor())
        .limits(limits)
        .scope(new Scope('mine', '1.0'))
        .resource('password', 'swordfish');
}

/** What a tracer sent, read back as JSON. */
function sent(request: HttpRequest | undefined): unknown {
    return JSON.parse(new TextDecoder().decode(request?.body as Uint8Array));
}

test('a span says what it is as it goes, through the redactor, and is kept once it ends', () => {
    const clock = new StoppedClock(new Date(1000));
    const tracer = tracing(new Limits().attributes(1).value(4)).start(clock);
    const span = tracer.begin('a long name', 'client');
    expect(span?.isRecording()).toBe(true);
    span?.name('renamed password=hunter2');
    span?.set('one', 'abcdefgh');
    span?.set('one', 'b');
    span?.set('two', 'c');
    span?.status(Status.error('broke'));
    span?.status(Status.UNSET);
    span?.status(Status.OK);
    span?.status(Status.error('later'));
    expect(inspect(span)).toContain('recording: true');
    clock.advance(5);
    span?.end();
    span?.end();
    span?.set('late', 'x');
    span?.name('late');
    span?.status(Status.error('late'));
    expect(span?.isRecording()).toBe(false);
    expect(tracer.pending()).toBe(1);
    const taken = tracer.take();
    expect(taken).toBeDefined();
    const body = sent(taken?.request) as {
        resourceSpans: { resource: unknown; scopeSpans: { scope: unknown; spans: unknown[] }[] }[];
    };
    const [resource] = body.resourceSpans;
    expect(resource?.scopeSpans[0]?.scope).toEqual({ name: 'mine', version: '1.0' });
    expect(JSON.stringify(resource?.resource)).not.toContain('swordfish');
    expect(resource?.scopeSpans[0]?.spans[0]).toEqual(
        expect.objectContaining({
            name: 'rena',
            kind: 3,
            attributes: [{ key: 'one', value: { stringValue: 'b' } }],
            droppedAttributesCount: 1,
            status: { code: 1 },
            startTimeUnixNano: '1000000000',
            endTimeUnixNano: '1005000000',
        }),
    );
});

test('a span of a trace that is not sampled keeps nothing, and a child is begun as its parent is', () => {
    const tracer = tracing().start(new StoppedClock(new Date(1)));
    const unsampled = tracer.begin('x', 'server', readTraceparent(PARENT));
    expect(unsampled?.isRecording()).toBe(false);
    unsampled?.name('y');
    unsampled?.set('a', 1);
    unsampled?.status(Status.OK);
    unsampled?.end();
    expect(tracer.pending()).toBe(0);
    expect(unsampled?.context.traceId.toString()).toBe('0af7651916cd43dd8448eb211c80319c');
    // The host gives no random bytes: no span is begun, and that is counted.
    const undrawn = tracing().start(new StoppedClock(new Date(1)), () => {
        throw new Error('no bytes');
    });
    expect(undrawn.begin('x', 'internal')).toBeUndefined();
    expect(undrawn.counts().undrawn).toBe(1);
});

test('a request’s trace is carried on unless every trace is begun anew', () => {
    const headers = [['traceparent', PARENT]] as const;
    expect(
        tracing()
            .start(new StoppedClock(new Date(1)))
            .carriedOn(headers)?.remote,
    ).toBe(true);
    const restarting = tracing()
        .restarting()
        .start(new StoppedClock(new Date(1)));
    expect(restarting.carriedOn(headers)).toBeUndefined();
    expect(JSON.stringify(restarting)).toBe(
        '{"counts":{"ended":0,"dropped":0,"undrawn":0,"sent":0,"rejected":0,"failed":0},"pending":0}',
    );
});

test('what is held is due once a batch of it is, or the oldest has waited long enough', () => {
    const clock = new StoppedClock(new Date(10_000));
    const tracer = tracing(new Limits().batch(2).wait(100).records(3)).start(clock);
    expect(tracer.due()).toBe(false);
    tracer.begin('one', 'internal')?.end();
    expect(tracer.due()).toBe(false);
    clock.advance(100);
    expect(tracer.due()).toBe(true);
    clock.set(new Date(0));
    expect(tracer.due()).toBe(false);
    for (const name of ['two', 'three', 'four']) {
        tracer.begin(name, 'internal')?.end();
    }
    expect(tracer.due()).toBe(true);
    expect(tracer.counts()).toEqual(expect.objectContaining({ ended: 3, dropped: 1 }));
    expect(new Limits().batch(0).mostBatch()).toBe(1);
    expect(new Limits().series(0).mostSeries()).toBe(1);
    expect(() => new Limits().records(-1)).toThrow(RangeError);
});

test('a flush sends what was held a batch at a time, and stops at the first that failed', async () => {
    const tracer = tracing(new Limits().batch(2)).start(new StoppedClock(new Date(1)));
    for (const name of ['one', 'two', 'three']) {
        tracer.begin(name, 'internal')?.end();
    }
    const asked: number[] = [];
    expect(
        await tracer.flush((request) => {
            asked.push(
                (sent(request) as { resourceSpans: { scopeSpans: { spans: [] }[] }[] })
                    .resourceSpans[0]?.scopeSpans[0]?.spans.length ?? 0,
            );
            return OK;
        }),
    ).toBe(3);
    expect(asked).toEqual([2, 1]);
    expect(await tracer.flush(() => OK)).toBe(0);
    tracer.begin('four', 'internal')?.end();
    await expect(
        tracer.flush(() => {
            throw new HttpError('broken', COLLECTOR, 'cut');
        }),
    ).rejects.toBeInstanceOf(ExportError);
    tracer.begin('five', 'internal')?.end();
    await expect(
        tracer.flush(() => {
            throw new Error('given up');
        }),
    ).rejects.toThrow('given up');
    expect(tracer.counts()).toEqual(expect.objectContaining({ sent: 3, failed: 2 }));
});

test('a flush leaves what another took while it waited to that one', async () => {
    const tracer = tracing(new Limits().batch(1)).start(new StoppedClock(new Date(1)));
    tracer.begin('one', 'internal')?.end();
    tracer.begin('two', 'internal')?.end();
    const flushed = tracer.flush(async () => {
        tracer.take();
        return Promise.resolve(OK);
    });
    expect(await flushed).toBe(1);
});

test('a record of work timed elsewhere is kept through a redactor alike, and shows no text', () => {
    const context = readTraceparent(PARENT);
    const record = SpanRecord.of(new Redactor(), new Limits(), {
        name: 'work',
        kind: 'consumer',
        context,
        parent: context,
        start: 1n,
        end: 2n,
        attributes: [['token', 'x']],
        status: Status.error(''),
    });
    const written = JSON.parse(
        jsonTraces(Resource.of(new Redactor(), new Limits(), 'notes', []), new Scope(), [record]),
    ) as { resourceSpans: { scopeSpans: { spans: unknown[] }[] }[] };
    expect(written.resourceSpans[0]?.scopeSpans[0]?.spans[0]).toEqual(
        expect.objectContaining({
            flags: 768,
            status: { code: 2 },
            parentSpanId: 'b7ad6b7169203331',
        }),
    );
    const bare = SpanRecord.of(new Redactor(), new Limits(), {
        name: 'x',
        kind: 'internal',
        context,
        start: 1n,
        end: 2n,
    });
    expect([bare.parent, bare.parentIsRemote, bare.status.code]).toEqual([
        undefined,
        false,
        'unset',
    ]);
    expect(inspect(record)).not.toContain('work');
    expect(String(Status.error('words'))).toBe('error');
    expect([JSON.stringify(Status.OK), inspect(Status.error('words'))]).toEqual([
        '"ok"',
        "Status { code: 'error' }",
    ]);
    expect(nanos({ now: () => new Date(-5) })).toBe(0n);
    expect(nanos({ now: () => new Date(NaN) })).toBe(0n);
    expect(nanos({ now: () => new Date(0) })).toBe(0n);
    expect(nanos({ now: () => new Date(3) })).toBe(3_000_000n);
});
