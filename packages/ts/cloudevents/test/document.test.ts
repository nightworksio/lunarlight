// An event and a batch as JSON, for what the vectors do not ask and what every mutant is run past.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import {
    CloudEventError,
    Limits,
    readBatch,
    readEvent,
    writeBatch,
    writeEvent,
} from '../src/index.ts';
import { refusal } from './refusal.ts';

const LEAST = '"specversion":"1.0","id":"1","source":"/s","type":"t"';

/** Why the least event with `more` is refused. */
function refused(more: string): string | undefined {
    return refusal(() => readEvent(utf8(`{${LEAST}${more}}`)));
}

/** Why `document` is refused as an event. */
function unread(document: string, limits?: Limits): string | undefined {
    return refusal(() => readEvent(utf8(document), limits));
}

test('an event is written as it was read', () => {
    for (const more of [
        '',
        ',"datacontenttype":"text/plain","data":"a\\nb"',
        ',"data":{"b":1.50,"a":12345678901234567890}',
        ',"data":null',
        ',"data_base64":"AAH/"',
        ',"dataschema":"https://example.com/s","subject":"x \\"y\\"","time":"2018-04-05T17:31:00.5+02:00","a":true,"b":-3,"c":"","data":[ 1 ]',
    ]) {
        const document = `{${LEAST}${more}}`;
        expect(writeEvent(readEvent(utf8(document)))).toBe(document);
    }
});

test('what is null is not set, and what is unknown is kept', () => {
    const event = readEvent(utf8(`{${LEAST},"subject":null,"gone":null,"kept":"v"}`));
    expect(event.subject).toBeUndefined();
    expect(event.extensions()).toEqual([['kept', 'v']]);
});

test('a required attribute is there, a text, and the version is 1.0', () => {
    expect(unread('{}')).toBe('missing specversion');
    expect(unread('{"specversion":"1.0"}')).toBe('missing id');
    expect(unread('{"specversion":"1.0","id":"1"}')).toBe('missing source');
    expect(unread('{"specversion":"1.0","id":"1","source":"/s"}')).toBe('missing type');
    expect(unread('{"specversion":"0.3"}')).toBe('spec_version specversion');
    expect(unread('{"specversion":1}')).toBe('type specversion');
    expect(refused(',"subject":true')).toBe('type subject');
    expect(refused(',"datacontenttype":1')).toBe('type datacontenttype');
    expect(refused(',"dataschema":1')).toBe('type dataschema');
    expect(refused(',"time":1')).toBe('type time');
});

test('a value of no type is refused by its attribute', () => {
    for (const value of ['1.5', '1e2', '5.0', '2147483648', '[]', '{}']) {
        expect(refused(`,"x":${value}`)).toBe('type x');
    }
    expect(refused(',"x":"\\u0001"')).toBe('characters x');
    expect(refused(',"a_b":null')).toBe('name');
    for (const [value, read] of [
        ['0', 0],
        ['-0', 0],
        ['-12', -12],
        ['false', false],
    ] as const) {
        const event = readEvent(utf8(`{${LEAST},"x":${value}}`));
        expect(event.extension('x')).toBe(read);
    }
});

test('of two faults the first is told of, in the order of the specification', () => {
    expect(unread('{"specversion":"1.0","subject":"a\\nb"}')).toBe('missing id');
    expect(unread('{"specversion":"\\u0001"}')).toBe('spec_version specversion');
    expect(unread(`{${LEAST.replace('"1"', '""')},"time":5}`)).toBe('empty id');
    expect(refused(',"x":"\\n","A":1')).toBe('name');
    expect(refused(',"time":5,"subject":""')).toBe('empty subject');
    expect(refused(',"time":5,"dataschema":"/s"')).toBe('uri dataschema');
    expect(refused(',"dataschema":5,"datacontenttype":"text"')).toBe('media_type datacontenttype');
    expect(refused(',"time":"noon","a":"\\n"')).toBe('time time');
    expect(refused(',"z":"\\n","a":"\\n"')).toBe('characters a');
    const document = `{${LEAST},"a":"\\n","b":1}`;
    expect(unread(document, new Limits().extensions(1))).toBe('too_many_extensions');
});

test('the data is as its media type and its member say', () => {
    const text = ',"datacontenttype":"text/plain","data":';
    expect(refused(`${text}1`)).toBe('data data');
    expect(refused(`${text}null`)).toBe('data data');
    expect(refused(',"data":1,"data_base64":"AA=="')).toBe('both_data data');
    for (const base64 of ['1', 'null', 'true', '1234', '"AA"', '"_w=="']) {
        expect(refused(`,"data_base64":${base64}`)).toBe('base64 data_base64');
    }
    expect(readEvent(utf8(`{${LEAST}}`)).data()).toBeUndefined();
});

test('a document that is no event says why', () => {
    expect(unread('{')).toBe('json');
    expect(refusal(() => readEvent(Uint8Array.of(0x22, 0xff, 0x22)))).toBe('json');
    expect(unread('[]')).toBe('not_an_event');
    expect(unread('{"data":{"a":1,"a":2}}')).toBe('repeated');
    expect(refusal(() => readBatch(utf8('{}')))).toBe('not_a_batch');
});

test('each limit is taken at its bound and refused past it', () => {
    const document = `{${LEAST},"a":1,"b":2,"data":[]}`;
    const limits = new Limits();
    expect(unread(document, limits.bytes(document.length))).toBeUndefined();
    expect(unread(document, limits.bytes(document.length - 1))).toBe('too_large');
    expect(unread(document, limits.depth(2))).toBeUndefined();
    expect(unread(document, limits.depth(1))).toBe('too_deep');
    expect(unread(document, limits.extensions(2))).toBeUndefined();
    expect(unread(document, limits.extensions(1))).toBe('too_many_extensions');
    // The bytes are counted before they are read as text.
    expect(refusal(() => readEvent(Uint8Array.of(0xff, 0xff), limits.bytes(1)))).toBe('too_large');

    const batch = utf8(`[{${LEAST}},{${LEAST}}]`);
    expect(readBatch(batch, limits.events(2))).toHaveLength(2);
    expect(refusal(() => readBatch(batch, limits.events(1)))).toBe('too_many_events');
});

test('a batch is read whole, and says which event is off', () => {
    expect(readBatch(utf8('[]'))).toEqual([]);
    expect(writeBatch([])).toBe('[]');
    const batch = `[{${LEAST}},{${LEAST},"data":1}]`;
    expect(writeBatch(readBatch(utf8(batch)))).toBe(batch);

    let caught: unknown;
    try {
        readBatch(utf8(`[{${LEAST}},{}]`));
    } catch (error) {
        caught = error;
    }
    expect(caught).toBeInstanceOf(CloudEventError);
    expect(String(caught)).toBe(
        'CloudEventError: event 1: specversion: a required attribute is missing',
    );
});
