// An event over HTTP, for what the vectors do not ask and what every mutant is run past.
import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import {
    CloudEvent,
    Data,
    type EventParts,
    Limits,
    Message,
    modeOf,
    received,
    writeEvent,
} from '../src/index.ts';
import { refusal } from './refusal.ts';

const LEAST = { id: '1', source: '/s', type: 't' };
const HEADERS: readonly [string, string][] = [
    ['ce-specversion', '1.0'],
    ['CE-ID', '1'],
    ['ce-source', '/s'],
    ['ce-type', 't'],
];
const WRITTEN = [
    ['ce-specversion', '1.0'],
    ['ce-id', '1'],
    ['ce-source', '/s'],
    ['ce-type', 't'],
];

/** The event of a message in the binary mode with the headers `more` and the body `body`. */
function read(more: readonly [string, string][], body: string | Uint8Array = ''): CloudEvent {
    const bytes = typeof body === 'string' ? utf8(body) : body;
    const { mode, events } = received([...HEADERS, ...more], bytes);
    const [event] = events;
    if (mode !== 'binary' || event === undefined) {
        throw new TypeError(`one event in the binary mode, and not ${mode}`);
    }
    return event;
}

/** Why such a message is refused. */
function refused(
    more: readonly [string, string][],
    body?: string | Uint8Array,
): string | undefined {
    return refusal(() => read(more, body));
}

/** The least event with `more` in the binary mode. */
function binary(more: Partial<EventParts>): Message {
    return Message.binary(new CloudEvent({ ...LEAST, ...more }));
}

test('a mode is told by the content type', () => {
    for (const written of [undefined, 'text/plain', 'not a type', 'x application/cloudevents']) {
        expect(modeOf(written)).toBe('binary');
    }
    expect(modeOf('application/cloudevents+json')).toBe('structured');
    expect(modeOf(' Application/CloudEvents+JSON; charset=UTF-8')).toBe('structured');
    expect(modeOf('application/cloudevents-batch+json')).toBe('batched');
    for (const written of [
        'application/cloudevents+avro',
        '\tApplication/cloudevents',
        'application/cloudevents-batch+avro',
    ]) {
        expect(refusal(() => modeOf(written))).toBe('mode');
    }
});

test('an attribute is escaped in its header and read back', () => {
    const subject = 'Euro \u20ac \u{1f600} "x" ~!^`{|}\\';
    const message = binary({ id: 'a%b', subject, extensions: { flag: true, count: -5 } });
    expect(message.headers()).toEqual([
        ['ce-specversion', '1.0'],
        ['ce-id', 'a%25b'],
        ['ce-source', '/s'],
        ['ce-type', 't'],
        ['ce-subject', 'Euro%20%E2%82%AC%20%F0%9F%98%80%20%22x%22%20~!^`{|}\\'],
        ['ce-count', '-5'],
        ['ce-flag', 'true'],
    ]);
    expect(message.body()).toHaveLength(0);
    const [event] = received(message.headers(), message.body()).events;
    expect(event?.subject).toBe(subject);
    // A header has a text for each value.
    expect(event?.extension('count')).toBe('-5');
});

test('every other character of ASCII that prints is written as it is', () => {
    const kept = "!#$&'()*+,/:;<=>?@[\\]^`{|}-._~aZ0";
    expect(binary({ subject: kept }).headers()).toContainEqual(['ce-subject', kept]);
});

test('a quoted value is read as an earlier binding wrote it', () => {
    for (const [value, text] of [
        ['"a b"', 'a b'],
        [String.raw`"a \"b\\c"`, String.raw`a "b\c`],
        ['a "b c" d', 'a b c d'],
        [String.raw`a\b`, String.raw`a\b`],
        ['\t a%20b ', 'a b'],
        ['%e2%82%ac', '\u20ac'],
        ['50%', '50%'],
        ['%2541', '%41'],
        // The quotes are read before the escapes, whatever they part.
        ['"%""41"', 'A'],
        ['', ''],
    ] as const) {
        expect(read([['ce-x', value]]).extension('x')).toBe(text);
    }
    for (const value of ['"a', String.raw`"a\"`, '%C0%A0', '%ff', 'caf\u00e9']) {
        expect(refused([['ce-x', value]])).toBe('escape x');
    }
    expect(refused([['ce-x', 'a%0Ab']])).toBe('characters x');
});

test('a header that is no attribute is passed over or refused', () => {
    const passed = read([
        ['authorization', 'Bearer x'],
        ['cex', 'y'],
    ]);
    expect(passed.extensions()).toEqual([]);
    expect(refused([['ce-a-b', 'x']])).toBe('name');
    expect(refused([['ce-', 'x']])).toBe('name');
    // A name is held to its form before its value is read.
    expect(refused([['ce-a-b', '%ZZ\u00e9']])).toBe('name');
    expect(refused([['ce-data', 'x']])).toBe('name data');
    expect(refused([['ce-datacontenttype', 'a/b']])).toBe('name datacontenttype');
    expect(refused([['Ce-Id', '2']])).toBe('repeated id');
    const twice: [string, string][] = [
        ['content-type', 'a/b'],
        ['Content-Type', 'a/b'],
    ];
    expect(refused(twice)).toBe('repeated datacontenttype');
    expect(refused([['content-type', 'text']], 'x')).toBe('media_type datacontenttype');
});

test('a body is data of its media type', () => {
    const typed = (media: string, body: string | Uint8Array): CloudEvent =>
        read([['content-type', media]], body);
    const json = typed(' application/json ', ' {"a": 1.0} ');
    expect([json.data()?.kind, json.data()?.text()]).toEqual(['json', '{"a": 1.0}']);
    expect(json.datacontenttype).toBe('application/json');
    expect(typed('text/plain', 'x').data()?.kind).toBe('bytes');
    expect(typed('application/json', '').data()).toBeUndefined();
    expect(typed('application/json', '').datacontenttype).toBe('application/json');
    const bare = read([], '[1]');
    expect([bare.data()?.kind, bare.datacontenttype]).toEqual(['bytes', undefined]);

    const media: [string, string][] = [['content-type', 'application/json']];
    expect(refused(media, "I'm a string")).toBe('data data');
    expect(refused(media, Uint8Array.of(0x22, 0xff, 0x22))).toBe('data data');
    expect(refused(media, '{"a":1,"a":1}')).toBe('repeated data');
});

test('a message is bounded with its attributes', () => {
    // The names without their prefix, their values, and the body.
    const size = 'specversion1.0id1source/stypet'.length + 1;
    const headers: [string, string][] = [...HEADERS, ['x-more', 'yyy']];
    const bounded = (bytes: number): string | undefined =>
        refusal(() => received(headers, utf8('x'), new Limits().bytes(bytes)));
    expect(bounded(size)).toBeUndefined();
    expect(bounded(size - 1)).toBe('too_large');
});

test('a document is the body of the other modes', () => {
    const event = new CloudEvent(LEAST);
    const structured = Message.structured(event);
    expect(structured.headers()).toEqual([['content-type', 'application/cloudevents+json']]);
    expect(structured.body()).toEqual(utf8(writeEvent(event)));
    const one = received(structured.headers(), structured.body());
    expect([one.mode, one.events.length]).toEqual(['structured', 1]);

    const batched = Message.batched([event, event]);
    expect(batched.headers()).toEqual([['content-type', 'application/cloudevents-batch+json']]);
    const several = received(batched.headers(), batched.body());
    expect([several.mode, several.events.length]).toEqual(['batched', 2]);
});

test('the media type of JSON is said where the event left it out', () => {
    const data = Data.json('1');
    const json = ['content-type', 'application/json'];
    expect(binary({ data }).headers()).toEqual([...WRITTEN, json]);
    const vendor = binary({ data, datacontenttype: 'a/x+json' });
    expect(vendor.headers()).toEqual([...WRITTEN, ['content-type', 'a/x+json']]);
    expect(binary({ data: Data.bytes(Uint8Array.of(1)) }).headers()).toEqual(WRITTEN);
    expect(binary({}).headers()).toEqual(WRITTEN);
});

test('data of an event format is not sent in the binary mode', () => {
    // A receiver tells the mode by that type alone, and would read the data as the event.
    for (const datacontenttype of [
        'application/cloudevents+json',
        'application/cloudevents-batch+json',
        'Application/CloudEvents+JSON; a=b',
    ]) {
        const event = { datacontenttype, data: Data.json('{}') };
        expect(refusal(() => binary(event))).toBe('mode datacontenttype');
    }
    const avro = { datacontenttype: 'application/cloudevents+avro', data: Data.text('x') };
    expect(refusal(() => binary(avro))).toBe('mode datacontenttype');
});

test('a text is carried in UTF-8 alone', () => {
    const carried = (datacontenttype: string, text: string): string | undefined =>
        refusal(() => {
            expect(binary({ datacontenttype, data: Data.text(text) }).body()).toEqual(utf8(text));
        });
    expect(carried('text/plain', '\u00e9')).toBeUndefined();
    expect(carried('text/plain; charset=UTF-8', '\u00e9')).toBeUndefined();
    expect(carried('text/plain; charset=us-ascii', 'e')).toBeUndefined();
    expect(carried('text/plain; charset=us-ascii', '\u00e9')).toBe('charset datacontenttype');
    expect(carried('text/plain; charset=iso-8859-1', 'e')).toBe('charset datacontenttype');
    // Bytes are carried as they are, whatever their type says of them.
    const bytes = {
        datacontenttype: 'text/plain; charset=iso-8859-1',
        data: Data.bytes(utf8('e')),
    };
    expect(refusal(() => binary(bytes))).toBeUndefined();
});

test('a message is handed out as a copy, and shows no value', () => {
    const message = binary({ datacontenttype: 'text/plain', data: Data.text('hunter2') });
    message.headers()[0]?.fill('changed');
    message.body().fill(0);
    expect(message.headers()[0]).toEqual(['ce-specversion', '1.0']);
    expect(message.body()).toEqual(utf8('hunter2'));
    const names = ['ce-specversion', 'ce-id', 'ce-source', 'ce-type', 'content-type'];
    expect(message.toJSON()).toEqual({ headers: names, body: 7 });
    expect(inspect(message)).toMatch(/^Message \{/);
});

test('an event goes over HTTP and is read as it was', () => {
    const event = new CloudEvent({
        id: '7f3a',
        source: '/orders',
        type: 'com.example.order.placed',
        time: '2026-12-26T09:30:00Z',
        extensions: { tenant: 'acme' },
        data: Data.json('{"total":1250}'),
    });
    const message = Message.binary(event);
    const { mode, events } = received(message.headers(), message.body());
    expect(mode).toBe('binary');
    expect(events[0]?.type).toBe('com.example.order.placed');
    expect(events[0]?.data()?.text()).toBe('{"total":1250}');
});
