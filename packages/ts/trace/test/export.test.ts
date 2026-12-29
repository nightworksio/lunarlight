import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { HttpError, type HttpResponse, misdirected } from '@nightworksio/lunarlight-http';
import { Redactor } from '@nightworksio/lunarlight-redact';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    Endpoint,
    ExportError,
    Logging,
    Metering,
    Tracing,
    framed,
    grpcStatus,
    unframed,
} from '../src/index.ts';

const TOKEN = 'hunter2-token';
const URL = `https://user:pass@collector.example:4318/v1/traces?token=${TOKEN}`;

/** Every way a value is shown: as text, as JSON and in Node's inspector. */
function shown(value: { toString: () => string }): string {
    return [value.toString(), JSON.stringify(value), inspect(value, { depth: 8 })].join('\n');
}

test('an endpoint keeps the hosts its secrets are bound to', () => {
    const at = 'https://collector.example:4317';
    const bound = (value: string, host: string): Secret =>
        new Secret(value, 'COLLECTOR_KEY').onlyTo([host]);
    for (const made of [
        Endpoint.json(bound(at, 'other.example')),
        Endpoint.grpc(bound(at, 'other.example'), 'logs'),
        Endpoint.json(at).header('authorization', bound(`Bearer ${TOKEN}`, 'other.example')),
    ]) {
        expect(made.misdirected()?.kind).toBe('unlisted');
        expect(made.misdirected()?.secretName).toBe('COLLECTOR_KEY');
        const { request } = made.exported('logs', 1, new Uint8Array());
        expect(misdirected(request)?.host).toBe('collector.example');
    }
    const several = SecretText.of(bound(at, 'other.example')).andSecret(
        bound('/v1/logs', 'other.example'),
    );
    expect(Endpoint.json(several).misdirected()?.secretName).toBeUndefined();
    expect(Endpoint.json(bound(at, 'collector.example')).misdirected()).toBeUndefined();
});

test('an endpoint, its export and whatever holds them show the host alone', () => {
    const endpoint = Endpoint.json(URL).header('authorization', new Secret(`Bearer ${TOKEN}`));
    expect(endpoint.host).toBe('collector.example');
    expect(String(endpoint)).toBe('Endpoint(json, collector.example)');
    const tracing = new Tracing('notes', endpoint, new Redactor());
    const tracer = tracing.start(new StoppedClock(new Date(1000)));
    tracer.begin('work', 'internal')?.end();
    const sent = tracer.take();
    expect(sent).toBeDefined();
    const logging = new Logging('notes', endpoint, new Redactor());
    const metering = new Metering('notes', new Redactor(), 'delta');
    for (const value of [
        endpoint,
        tracing,
        tracer,
        logging,
        metering,
        sent ?? {},
        sent?.request ?? {},
    ]) {
        const text = shown(value);
        for (const held of [TOKEN, 'user', 'pass', '4318', '/v1/traces']) {
            expect(text).not.toContain(held);
        }
    }
    expect(String(sent)).toBe('Export(1 spans to collector.example)');
    expect(inspect(sent)).toBe(
        "Export { signal: 'traces', records: 1, host: 'collector.example' }",
    );
    // The client alone reads the whole address and the headers.
    expect(sent?.request.url.expose()).toBe(URL);
    expect(sent?.request.headers.map(([name, value]) => [name, value.expose()])).toEqual([
        ['content-type', 'application/json'],
        ['authorization', `Bearer ${TOKEN}`],
    ]);
    expect(sent?.request.mostBytes).toBe(65536);
});

test('the host of an address is what stands between its scheme and its path, without a user or a port', () => {
    expect(Endpoint.protobuf('collector.example:4318').host).toBe('collector.example');
    expect(Endpoint.protobuf('https://[::1]:4318/v1').host).toBe('[::1]');
    expect(Endpoint.protobuf('https://[::1').host).toBe('[::1');
    expect(Endpoint.protobuf(new Secret('https://a@b@host.example?x#y')).host).toBe('host.example');
    // An address that is a path, a port or a scheme alone names no host; one that names no scheme
    // starts with its host.
    expect(Endpoint.protobuf('https:///v1').host).toBe('');
    expect(Endpoint.protobuf('https://:4318/v1').host).toBe('');
    expect(Endpoint.protobuf('://host.example/v1').host).toBe('host.example');
    expect(Endpoint.protobuf('host.example').host).toBe('host.example');
    expect(inspect(Endpoint.json('https://host.example'))).toBe(
        "Endpoint { encoding: 'json', host: 'host.example' }",
    );
});

test('an export over gRPC is framed, to the path of its signal, asking for trailers', () => {
    const endpoint = Endpoint.grpc(`https://collector.example:4317?token=${TOKEN}`, 'logs');
    const logger = new Logging('notes', endpoint, new Redactor()).start(
        new StoppedClock(new Date(1)),
    );
    logger.emit('info', 'hello');
    const sent = logger.take();
    expect(sent?.request.url.expose()).toBe(
        `https://collector.example:4317?token=${TOKEN}/opentelemetry.proto.collector.logs.v1.LogsService/Export`,
    );
    expect(sent?.request.headers.map(([name, value]) => [name, value.expose()])).toEqual([
        ['content-type', 'application/grpc'],
        ['te', 'trailers'],
    ]);
    expect(sent?.request.method).toBe('POST');
    const body = sent?.request.body as Uint8Array;
    expect([...body.subarray(0, 5)]).toEqual([0, 0, 0, 0, body.length - 5]);
});

test('a frame of gRPC is read whole, uncompressed and within bounds', () => {
    expect(unframed(framed(new Uint8Array([1, 2])))).toEqual(new Uint8Array([1, 2]));
    expect(unframed(new Uint8Array([1, 0, 0, 0, 0]))).toBeUndefined();
    expect(unframed(new Uint8Array([0, 0, 0, 0, 2, 1]))).toBeUndefined();
    expect(unframed(new Uint8Array([0, 0, 1, 0, 1]))).toBeUndefined();
    expect(unframed(new Uint8Array(4))).toBeUndefined();
    expect([grpcStatus(undefined), grpcStatus(' 14 '), grpcStatus('+0'), grpcStatus('x')]).toEqual([
        2, 14, 0, 2,
    ]);
    expect(grpcStatus('4294967296')).toBe(2);
    // A status is digits alone, with a `+` before them or none, up to what 32 bits hold.
    expect(
        ['', '-1', '0x1', '1e1', '1.5', 'x7', '7x', '17', '7', '4294967295'].map(grpcStatus),
    ).toEqual([2, 2, 2, 2, 2, 2, 2, 17, 7, 4294967295]);
    // A frame holds five bytes before its message, which may be empty, and the message holds at most
    // 64 KiB.
    expect(unframed(new Uint8Array(5))).toEqual(new Uint8Array());
    const most = 64 << 10;
    expect(unframed(framed(new Uint8Array(most)))?.length).toBe(most);
    expect(unframed(framed(new Uint8Array(most + 1)))).toBeUndefined();
});

/** A tracer of two spans held, and the export that takes them. */
function taken(): { readonly settle: (answer: HttpResponse | HttpError) => unknown[] } {
    const tracer = new Tracing('notes', Endpoint.json(URL), new Redactor()).start(
        new StoppedClock(new Date(1)),
    );
    tracer.begin('one', 'internal')?.end();
    tracer.begin('two', 'internal')?.end();
    const sent = tracer.take();
    return {
        settle: (answer) => {
            try {
                return [tracer.settle(Number(sent?.records), answer), tracer.counts()];
            } catch (error) {
                return error instanceof ExportError
                    ? [error.kind, error.message, error.mayPass(), tracer.counts().failed]
                    : [error];
            }
        },
    };
}

function response(headers: [string, string][], body: string | Uint8Array | null): HttpResponse {
    return { status: 200, headers, body };
}

test('a collector’s answer is read in the encoding it says it is written in', () => {
    const json = (body: string): unknown => taken().settle(response([], body));
    expect(json('{"partialSuccess":{"rejectedSpans":1}}')).toEqual([
        1,
        expect.objectContaining({ sent: 1, rejected: 1 }),
    ]);
    expect(json('{"partialSuccess":{"rejectedSpans":"+2"}}')).toEqual([0, expect.anything()]);
    expect(json('{"partialSuccess":{"rejectedSpans":"99999999999999999999"}}')).toEqual([
        2,
        expect.anything(),
    ]);
    expect(json('{"partialSuccess":{"rejectedSpans":-1}}')).toEqual([2, expect.anything()]);
    // A count is a number written as an integer, or digits in a string, of 64 bits; more than were
    // sent rejects them all.
    expect(json('{"partialSuccess":{"rejectedSpans":"1"}}')).toEqual([1, expect.anything()]);
    expect(json('{"partialSuccess":{"rejectedSpans":"01"}}')).toEqual([1, expect.anything()]);
    expect(json('{"partialSuccess":{"rejectedSpans":3}}')).toEqual([0, expect.anything()]);
    expect(json('{"partialSuccess":{"rejectedSpans":"18446744073709551615"}}')).toEqual([
        0,
        expect.anything(),
    ]);
    expect(json('{"partialSuccess":{"rejectedSpans":18446744073709551616}}')).toEqual([
        2,
        expect.anything(),
    ]);
    for (const unread of ['1.0', '1e0', '"x1"', '"1x"', '" 1"', '"-1"', 'true']) {
        expect(json(`{"partialSuccess":{"rejectedSpans":${unread}}}`)).toEqual([
            2,
            expect.anything(),
        ]);
    }
    expect(json('{"partialSuccess":{"rejectedLogRecords":1}}')).toEqual([2, expect.anything()]);
    // Of two counts another reader may keep the other, so neither is read.
    expect(json('{"partialSuccess":{"rejectedSpans":1,"rejectedSpans":2}}')).toEqual([
        2,
        expect.anything(),
    ]);
    expect(json('{"partialSuccess":[]}')).toEqual([2, expect.anything()]);
    expect(json('nothing')).toEqual([2, expect.anything()]);
    expect(taken().settle(response([], new Uint8Array([0xff])))).toEqual([2, expect.anything()]);
    expect(taken().settle(response([], null))).toEqual([2, expect.anything()]);
    const protobuf = [['Content-Type', 'Application/X-Protobuf']] as [string, string][];
    // A partial success of one span rejected, after a field of each other wire type.
    const partial = [0x09, ...new Array<number>(8).fill(0), 0x15, 0, 0, 0, 0, 0x08, 0x01];
    expect(taken().settle(response(protobuf, new Uint8Array([0x0a, 16, ...partial])))).toEqual([
        1,
        expect.anything(),
    ]);
    // Reading stops at a wire type no message here holds, a field cut short or a tag too large.
    for (const unread of [
        [0x0b],
        [0x09, 0],
        [0x15, 0],
        [0x08],
        [0x80, 0x80, 0x80, 0x80, 0x80, 0x01],
    ]) {
        expect(
            taken().settle(response(protobuf, new Uint8Array([0x0a, unread.length, ...unread]))),
        ).toEqual([2, expect.anything()]);
    }
    expect(taken().settle(response(protobuf, new Uint8Array([0x0a, 0x01, 0xff])))).toEqual([
        2,
        expect.anything(),
    ]);
    expect(taken().settle(response(protobuf, new Uint8Array(11).fill(0xff)))).toEqual([
        2,
        expect.anything(),
    ]);
    expect(taken().settle(response(protobuf, new Uint8Array([0x0a, 0x02, 0x08, 0x01])))).toEqual([
        1,
        expect.anything(),
    ]);
    expect(taken().settle(response(protobuf, new Uint8Array([0x0a, 0x05, 0x08])))).toEqual([
        2,
        expect.anything(),
    ]);
    const grpc = [
        ['content-type', 'application/grpc'],
        ['grpc-status', '0'],
    ] as [string, string][];
    expect(
        taken().settle(response(grpc, framed(new Uint8Array([0x0a, 0x02, 0x08, 0x02])))),
    ).toEqual([0, expect.anything()]);
    expect(taken().settle(response(grpc, 'x'))).toEqual([2, expect.anything()]);
    expect(taken().settle(response([['content-type', 'application/grpc']], ''))[0]).toBe('failed');
    // A media type is read by how it starts, its parameters and its suffix after it.
    expect(taken().settle(response([['content-type', 'application/grpc+proto']], ''))[0]).toBe(
        'failed',
    );
    expect(
        taken().settle(
            response(
                [['content-type', 'application/x-protobuf; charset=binary']],
                new Uint8Array([0x0a, 0x02, 0x08, 0x01]),
            ),
        ),
    ).toEqual([1, expect.anything()]);
    expect(taken().settle(response([['grpc-status', '14']], ''))).toEqual([
        'failed',
        'the collector answered with gRPC status 14, and 2 spans were lost',
        true,
        2,
    ]);
    expect(taken().settle(response([['grpc-status', '3']], ''))[2]).toBe(false);
});

test('a collector that refuses or does not answer loses what was sent, which may pass or not', () => {
    const refused = (status: number): unknown =>
        taken().settle({ status, headers: [], body: null });
    expect(refused(503)).toEqual([
        'refused',
        'the collector answered 503, and 2 spans were lost',
        true,
        2,
    ]);
    expect(refused(400)).toEqual(['refused', expect.any(String), false, 2]);
    const unanswered = (kind: 'timed_out' | 'refused'): unknown =>
        taken().settle(new HttpError(kind, URL, 'no'));
    expect(unanswered('timed_out')).toEqual([
        'unanswered',
        'the collector did not answer (timed_out), and 2 spans were lost',
        true,
        2,
    ]);
    expect(unanswered('refused')).toEqual(['unanswered', expect.any(String), false, 2]);
    const broken = (kind: 'unconnected' | 'broken'): unknown =>
        taken().settle(new HttpError(kind, URL, 'no'))[2];
    expect([broken('unconnected'), broken('broken')]).toEqual([true, true]);
    expect(ExportError.refused('traces', 503, 1).name).toBe('ExportError');
});
