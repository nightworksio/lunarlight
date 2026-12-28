// An event made of its parts, for what the vectors do not ask.
import { inspect } from 'node:util';

import { SpanContext, SpanId, TraceId, TraceState } from '@nightworksio/lunarlight-trace';
import { expect, test } from 'vitest';

import {
    CloudEvent,
    CloudEventError,
    Data,
    type EventParts,
    KINDS,
    Limits,
    type Value,
    writeEvent,
} from '../src/index.ts';
import { refusal } from './refusal.ts';

const LEAST = { id: '1', source: '/s', type: 't' };

/** Why the least event with `more` is refused. */
function refused(more: Partial<EventParts>): string | undefined {
    return refusal(() => new CloudEvent({ ...LEAST, ...more }));
}

test('each attribute is held to its rule as the event is made', () => {
    expect(refused({ id: '' })).toBe('empty id');
    expect(refused({ source: '' })).toBe('empty source');
    expect(refused({ type: '' })).toBe('empty type');
    expect(refused({ id: '1\n' })).toBe('characters id');
    expect(refused({ type: 't\0' })).toBe('characters type');
    expect(refused({ source: 'a b' })).toBe('uri source');
    expect(refused({ subject: '' })).toBe('empty subject');
    expect(refused({ time: '' })).toBe('empty time');
    expect(refused({ time: 'noon' })).toBe('time time');
    expect(refused({ dataschema: '/s' })).toBe('uri dataschema');
    expect(refused({ dataschema: 'https://example.com/s#a' })).toBe('uri dataschema');
    for (const datacontenttype of ['text', 'text/plain ', ' text/plain', 'a/b; x="\u00e9"']) {
        expect(refused({ datacontenttype })).toBe('media_type datacontenttype');
    }
    expect(refused({ datacontenttype: '' })).toBe('empty datacontenttype');
    expect(refused({})).toBeUndefined();
});

test('a text holds no control character, no noncharacter and no half of a pair', () => {
    for (const subject of [' ', '~', '\u00a0', '\u20ac \u{1f600}', '\ufdcf', '\ufdf0', '\ufffd']) {
        expect(refused({ subject })).toBeUndefined();
    }
    for (const subject of [
        '\0',
        'a\nb',
        '\u001f',
        '\u007f',
        '\u009f',
        '\ufdd0',
        '\ufdef',
        '\ufffe',
        '\u{1ffff}',
        '\ud800',
    ]) {
        expect(refused({ subject })).toBe('characters subject');
    }
});

test('an extension is named in lower-case letters and digits, by no name of the specification', () => {
    const named = (name: string): string | undefined => refused({ extensions: { [name]: 'x' } });
    for (const name of ['a', '1a', 'a'.repeat(64), 'constructor']) {
        expect(named(name)).toBeUndefined();
    }
    for (const name of ['', 'A', 'a-b', 'a_b', '\u00e9', 'a ', ' a', 'a'.repeat(65)]) {
        expect(named(name)).toBe('name');
    }
    for (const name of [
        'specversion',
        'id',
        'source',
        'type',
        'datacontenttype',
        'dataschema',
        'subject',
        'time',
        'data',
    ]) {
        expect(named(name)).toBe(`name ${name}`);
    }
});

test('an extension is a boolean, a whole number of 32 bits or a text', () => {
    const valued = (x: Value): string | undefined => refused({ extensions: { x } });
    for (const value of [true, false, 0, 2_147_483_647, -2_147_483_648, '']) {
        expect(valued(value)).toBeUndefined();
    }
    for (const value of [2_147_483_648, -2_147_483_649, 1.5, Number.NaN]) {
        expect(valued(value)).toBe('type x');
    }
    expect(valued('\u0001')).toBe('characters x');
    const event = new CloudEvent({ ...LEAST, extensions: { x: -0 } });
    expect(event.extension('x')).toBe(0);
});

test('an event answers what it is made of', () => {
    const parts = {
        ...LEAST,
        datacontenttype: 'text/plain',
        dataschema: 'https://example.com/s',
        subject: 'x',
        time: '2018-04-05T19:31:00+02:00',
    };
    const event = new CloudEvent({
        ...parts,
        extensions: { b: 1, a: true },
        data: Data.text('words'),
    });
    const { id, source, type, datacontenttype, dataschema, subject, time } = event;
    expect({ id, source, type, datacontenttype, dataschema, subject, time }).toEqual(parts);
    expect(event.extensions()).toEqual([
        ['a', true],
        ['b', 1],
    ]);
    expect(event.extension('b')).toBe(1);
    expect(event.extension('c')).toBeUndefined();
    expect(event.data()?.text()).toBe('words');
    expect(writeEvent(new CloudEvent(event.parts()))).toBe(writeEvent(event));
    expect(new CloudEvent(LEAST).data()).toBeUndefined();
});

test('data is of what its media type says', () => {
    const data = Data.json(' [1] ');
    expect(data.text()).toBe('[1]');
    for (const datacontenttype of [undefined, 'text/json', 'application/x+json; charset=utf-8']) {
        expect(refused({ datacontenttype, data })).toBeUndefined();
        expect(refused({ datacontenttype, data: Data.text('x') })).toBe('data data');
        expect(refused({ datacontenttype, data: Data.bytes(new Uint8Array(1)) })).toBeUndefined();
    }
    for (const datacontenttype of ['text/plain', 'a/jsonx', 'json/a']) {
        expect(refused({ datacontenttype, data })).toBe('data data');
        expect(refused({ datacontenttype, data: Data.text('x') })).toBeUndefined();
    }
});

test('data is made of what it is, and handed out as a copy', () => {
    const limits = new Limits();
    expect(refusal(() => Data.json('{'))).toBe('data data');
    expect(refusal(() => Data.json('{"a":1,"a":1}'))).toBe('repeated data');
    expect(refusal(() => Data.json('10', limits.bytes(1)))).toBe('too_large data');
    expect(refusal(() => Data.json('[[]]', limits.depth(1)))).toBe('too_deep data');
    expect(refusal(() => Data.json(`${'['.repeat(129)}${']'.repeat(129)}`))).toBe('too_deep data');
    const long = `"${'a'.repeat(limits.mostBytes())}"`;
    expect(Data.json(long).text()).toHaveLength(long.length);
    expect(refusal(() => Data.text('\ud800'))).toBe('data data');
    expect(refusal(() => Data.json('"\ud800"'))).toBe('data data');

    const given = Uint8Array.of(1, 2);
    const bytes = Data.bytes(given);
    given[0] = 9;
    const read = bytes.bytes();
    read[1] = 9;
    expect([...bytes.bytes()]).toEqual([1, 2]);
    expect(bytes.text()).toBeUndefined();
    expect([bytes.kind, Data.text('').kind, Data.json('1').kind]).toEqual([
        'bytes',
        'text',
        'json',
    ]);
});

const TRACE = '0af7651916cd43dd8448eb211c80319c';
const SPAN = 'b9c7c989f97918e1';

/** The context of a span, with no state. */
function context(): SpanContext {
    const [trace, span] = [TraceId.fromHex(TRACE), SpanId.fromHex(SPAN)];
    if (trace === undefined || span === undefined) {
        throw new TypeError('the ids are ids');
    }
    return new SpanContext(trace, span, true);
}

test('an event carries the context of a span', () => {
    const state = TraceState.read(['rojo=1,congo=2']);
    const event = new CloudEvent({ ...LEAST, extensions: { kept: 1 } });
    const traced = event.withTrace(context().withState(state));
    expect(traced.extensions()).toEqual([
        ['kept', 1],
        ['traceparent', `00-${TRACE}-${SPAN}-01`],
        ['tracestate', 'rojo=1,congo=2'],
    ]);
    const read = traced.trace();
    expect(read?.traceparent()).toBe(`00-${TRACE}-${SPAN}-01`);
    expect(read?.state.toString()).toBe('rojo=1,congo=2');
    expect(event.trace()).toBeUndefined();

    // A context with no state takes the state of the one before it away.
    const again = traced.withTrace(context());
    expect(again.extension('tracestate')).toBeUndefined();
    expect(again.trace()?.state.isEmpty()).toBe(true);
});

test('a context that cannot be read is none', () => {
    const traced = (traceparent: Value): CloudEvent =>
        new CloudEvent({ ...LEAST, extensions: { traceparent } });
    expect(traced('00-0-0-0').trace()).toBeUndefined();
    expect(traced(5).trace()).toBeUndefined();
});

test('an event shows names and lengths, and no value', () => {
    const event = new CloudEvent({
        ...LEAST,
        datacontenttype: 'text/plain',
        extensions: { apikey: 'hunter2' },
        data: Data.text('hunter2'),
    });
    const shown = {
        id: '1',
        type: 't',
        attributes: ['source', 'datacontenttype', 'apikey'],
        data: { kind: 'text', length: 7 },
    };
    expect(event.toJSON()).toEqual(shown);
    expect(inspect(event)).toMatch(/^CloudEvent \{/);
    expect(inspect(event)).not.toContain('hunter2');
    expect(inspect(Data.text('hunter2'))).toBe("Data { kind: 'text', length: 7 }");
    expect(new CloudEvent(LEAST).toJSON()).toMatchObject({ data: undefined });
});

test('an error says which event and which attribute', () => {
    const error = new CloudEventError('time', 'time', 2);
    expect(error.name).toBe('CloudEventError');
    expect(error.message).toBe('event 2: time: the attribute is no moment as RFC 3339 writes one');
    expect([error.kind, error.attribute, error.event]).toEqual(['time', 'time', 2]);
    expect(JSON.parse(JSON.stringify(error.said))).toEqual({
        id: 'cloudevents.part.event',
        arguments: {
            event: 2,
            what: {
                id: 'cloudevents.part.attribute',
                arguments: {
                    attribute: 'time',
                    what: { id: 'cloudevents.kind.time', arguments: {} },
                },
            },
        },
    });
    expect(new CloudEventError('json').message).toBe('the document is not JSON');
    expect(KINDS.map(([kind]) => new CloudEventError(kind).said.id)).toEqual(
        KINDS.map(([kind]) => `cloudevents.kind.${kind}`),
    );
});
