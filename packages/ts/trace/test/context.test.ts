import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { httpRequest } from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    SpanContext,
    SpanId,
    TraceId,
    TraceState,
    TraceStateError,
    TraceparentError,
    readTraceparent,
} from '../src/index.ts';

const PARENT = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01';

test('an id is its bytes, not all zero, and shows its digits', () => {
    const trace = TraceId.fromHex('0af7651916cd43dd8448eb211c80319c');
    expect(trace?.toString()).toBe('0af7651916cd43dd8448eb211c80319c');
    expect(trace?.toJSON()).toBe('0af7651916cd43dd8448eb211c80319c');
    expect(TraceId.fromBytes(new Uint8Array(16))).toBeUndefined();
    expect(TraceId.fromBytes(new Uint8Array(15).fill(1))).toBeUndefined();
    expect(TraceId.fromHex('0AF7651916CD43DD8448EB211C80319C')).toBeUndefined();
    expect(SpanId.fromHex('00f067aa0ba902b')).toBeUndefined();
    expect(SpanId.fromBytes(new Uint8Array(8))).toBeUndefined();
    const span = SpanId.fromBytes(new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]));
    expect(span?.toBytes()).toEqual(new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]));
    expect(span?.toString()).toBe(SpanId.fromHex('0102030405060708')?.toString());
    const other = SpanId.fromHex('0102030405060709');
    expect(other !== undefined && span?.equals(other)).toBe(false);
    const same = SpanId.fromHex('0102030405060708');
    expect(same !== undefined && span?.equals(same)).toBe(true);
    // An id may hold a zero byte, so long as not every one is; and it is of its own length alone.
    expect(TraceId.fromHex(`00${'1'.repeat(30)}`)?.toString()).toBe(`00${'1'.repeat(30)}`);
    expect(SpanId.fromBytes(new Uint8Array(9).fill(1))).toBeUndefined();
    expect(SpanId.fromHex('0102')).toBeUndefined();
    // An id drawn all zero is none, so its last byte is one.
    expect(SpanId.drawn(() => undefined).toString()).toBe('0000000000000001');
    expect(TraceId.drawn((bytes) => bytes.fill(7)).toString()).toBe('07'.repeat(16));
});

test('a traceparent is read by its grammar, and refused by a kind', () => {
    const read = readTraceparent(` \t${PARENT}\t `);
    expect([read.remote, read.sampled, read.traceparent()]).toEqual([true, true, PARENT]);
    expect(read.flags()).toBe(1);
    const kinds = (text: string): unknown => {
        try {
            readTraceparent(text);
        } catch (error) {
            return error instanceof TraceparentError ? [error.kind, error.message] : error;
        }
        return 'read';
    };
    expect(kinds(PARENT.replace(/-/u, '_'))).toEqual([
        'malformed',
        'the traceparent is not of the form W3C Trace Context writes',
    ]);
    expect(kinds(`cc${PARENT.slice(2)}x`)).toEqual(['malformed', expect.any(String)]);
    expect(kinds(`cc${PARENT.slice(2)}-x`)).toBe('read');
    expect(kinds(`ff${PARENT.slice(2)}`)).toEqual([
        'forbidden_version',
        'the traceparent is of the version ff, which is none',
    ]);
    expect(kinds(`${PARENT}-x`)).toEqual([
        'trailing',
        'the traceparent of version 00 has more after its flags',
    ]);
    expect(kinds(PARENT.replace(/-0af[^-]+-/u, `-${'0'.repeat(32)}-`))).toEqual([
        'zero_trace_id',
        'the traceparent names a trace that is all zero',
    ]);
    expect(kinds(PARENT.replace(/-b7a[^-]+-/u, `-${'0'.repeat(16)}-`))).toEqual([
        'zero_parent_id',
        'the traceparent names a parent that is all zero',
    ]);
    expect(new TraceparentError('malformed').name).toBe('TraceparentError');
});

test('a tracestate is read in order and written back, and refused by a kind', () => {
    const state = TraceState.read(['a=1, ,b=2', 'c@d=3']);
    expect(state.members()).toEqual([
        ['a', '1'],
        ['b', '2'],
        ['c@d', '3'],
    ]);
    expect(state.toString()).toBe('a=1,b=2,c@d=3');
    // A value is another service's: its keys alone are shown.
    expect(JSON.stringify(state)).toBe('["a","b","c@d"]');
    expect(inspect(state)).toBe("TraceState [ 'a', 'b', 'c@d' ]");
    expect(new TraceState().isEmpty()).toBe(true);
    const refused = (value: string): unknown => {
        try {
            TraceState.read([value]);
        } catch (error) {
            return error instanceof TraceStateError ? [error.kind, error.message] : error;
        }
        return 'read';
    };
    expect(refused('a')).toEqual(['member', 'a member of the tracestate has no `=`']);
    const key = ['key', 'a key of the tracestate is not of the form W3C Trace Context writes'];
    expect(refused('A=1')).toEqual(key);
    expect(refused('a@1=1')).toEqual(key);
    expect(refused('=1')).toEqual(key);
    expect(refused('aB=1')).toEqual(key);
    expect(refused('a@b@c=1')).toEqual(key);
    expect(refused('_a@b=1')).toEqual(key);
    expect(refused('1@a=1')).toBe('read');
    expect(refused('a=1 ')).toBe('read');
    expect(refused('a= ')).toEqual([
        'value',
        'a value of the tracestate is not of the form W3C Trace Context writes',
    ]);
    // A value holds at most 256 characters.
    expect(refused(`a=${'v'.repeat(256)}`)).toBe('read');
    expect(refused(`a=${'v'.repeat(257)}`)).toEqual(['value', expect.any(String)]);
    expect(refused('a=1,a=2')).toEqual(['repeated', 'a key of the tracestate is given twice']);
    const crowded = Array.from({ length: 33 }, (_, at) => `k${at}=1`).join(',');
    expect(refused(crowded)).toEqual(['too_many', 'the tracestate holds more than 32 members']);
    expect(new TraceStateError('member').name).toBe('TraceStateError');
});

test('a request carries the trace on that it was sent with, read in any case', () => {
    const received = SpanContext.received([
        ['TraceParent', utf8(PARENT)],
        ['TRACESTATE', 'a=1'],
    ]);
    expect(received?.state.toString()).toBe('a=1');
    expect(SpanContext.received([['traceparent', new Uint8Array([0xff])]])).toBeUndefined();
    expect(SpanContext.received([['traceparent', 'x']])).toBeUndefined();
    const unread = SpanContext.received([
        ['traceparent', PARENT],
        ['tracestate', new Uint8Array([0xff])],
    ]);
    expect(unread?.state.isEmpty()).toBe(true);
    // A state of bytes that are no UTF-8 leaves the whole of it unread, and a header of another
    // name is none of it.
    const halved = SpanContext.received([
        ['traceparent', PARENT],
        ['tracestate', new Uint8Array([0xff])],
        ['tracestate', 'a=1'],
    ]);
    expect(halved?.state.isEmpty()).toBe(true);
    const others = SpanContext.received([
        ['traceparent', PARENT],
        ['tracestate', 'a=1'],
        ['other', 'A'],
    ]);
    expect(others?.state.toString()).toBe('a=1');
    expect(
        SpanContext.received([
            ['traceparent', PARENT],
            ['tracestate', 'A'],
            ['other', 'x'],
        ])?.state.isEmpty(),
    ).toBe(true);
});

test('a request is written carrying a context, in place of what it carried', () => {
    const context = readTraceparent(PARENT);
    const request = httpRequest({
        method: 'GET',
        url: SecretText.of('https://api.example/'),
        headers: [
            ['TraceParent', SecretText.of('old')],
            ['tracestate', SecretText.of('old=1')],
        ],
    });
    const plain = context.carriedBy(request);
    expect(plain.headers.map(([name, value]) => [name, value.expose()])).toEqual([
        ['tracestate', 'old=1'],
        ['traceparent', PARENT],
    ]);
    const stated = context.withState(TraceState.read(['a=1'])).carriedBy(request);
    expect(stated.headers.map(([name, value]) => [name, value.expose()])).toEqual([
        ['traceparent', PARENT],
        ['tracestate', 'a=1'],
    ]);
    const unsampled = new SpanContext(context.traceId, context.spanId, false);
    expect([unsampled.traceparent().slice(-2), unsampled.remote]).toEqual(['00', false]);
    expect(JSON.stringify(unsampled)).toBe(
        '{"trace":"0af7651916cd43dd8448eb211c80319c","span":"b7ad6b7169203331","sampled":false,"remote":false,"state":[]}',
    );
    expect(inspect(context.withState(TraceState.read(['a=secret'])))).not.toContain('secret');
    expect(inspect(unsampled)).toMatch(/^SpanContext \{/u);
});
