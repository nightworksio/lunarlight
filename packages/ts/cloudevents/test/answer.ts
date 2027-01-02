// What this package answers for a vector of `vectors/cloudevents/`, whose shapes are written at the
// head of `crates/lunarlight-cloudevents/tests/vectors.rs`. The kind of a case is its first two
// directories, which `cases.ts` hands over as `kind`.

import { textOf, utf8 } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';

import {
    type Fields,
    type Places,
    base64Bytes,
    fields,
    list,
    number,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import {
    CloudEvent,
    type CloudEventError,
    Data,
    Limits,
    Message,
    type Value,
    readBatch,
    readEachOfBatch,
    readEvent,
    received,
    writeEvent,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'json/read':
            return parts(readEvent(...document(rest)));
        case 'json/batch':
            return readBatch(...document(rest)).map(parts);
        case 'json/each':
            return readEachOfBatch(...document(rest)).map((read) =>
                read instanceof CloudEvent ? { ok: parts(read) } : refusal(read),
            );
        case 'json/write':
            return writeEvent(event(fields(rest, ['event'])['event']));
        case 'http/read':
            return read(fields(rest, ['headers', 'body', 'body_base64', 'limits']));
        case 'http/write':
            return write(fields(rest, ['mode', 'events']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** Why one event of a batch is none, as a vector writes it. */
function refusal({ kind, attribute, event: place }: CloudEventError): unknown {
    return {
        error: kind,
        ...(attribute !== undefined && { attribute }),
        event: place,
    };
}

/** What a refusal names beside its kind: the attribute, and the event of a batch. */
export const places: Places = placesNamed('attribute', 'event');

/** The bytes and the limits of a case that reads a document. */
function document(input: Fields): [Uint8Array, Limits] {
    const given = fields(input, ['document', 'document_base64', 'limits']);
    return [either(given['document'], given['document_base64']), limits(given['limits'])];
}

/** The bytes of `plain`, a text, or those `encoded` writes in base64. */
function either(plain: unknown, encoded: unknown): Uint8Array {
    return encoded === undefined ? utf8(text(plain)) : base64Bytes(encoded);
}

/** The limits a vector sets, each its default where it sets none. */
function limits(given: unknown): Limits {
    const set = fields(given ?? {}, ['bytes', 'depth', 'extensions', 'events']);
    const of = (name: string): number | undefined =>
        set[name] === undefined ? undefined : number(set[name]);
    return new Limits(of('bytes'), of('depth'), of('extensions'), of('events'));
}

/** The event a vector writes as its parts. */
function event(given: unknown): CloudEvent {
    const { id, source, type, extensions, data, ...others } = fields(given, [
        'id',
        'source',
        'type',
        'datacontenttype',
        'dataschema',
        'subject',
        'time',
        'extensions',
        'data',
    ]);
    return new CloudEvent({
        id: text(id),
        source: text(source),
        type: text(type),
        datacontenttype: optional(others['datacontenttype']),
        dataschema: optional(others['dataschema']),
        subject: optional(others['subject']),
        time: optional(others['time']),
        extensions: fields(extensions ?? {}) as Readonly<Record<string, Value>>,
        data: data === undefined ? undefined : payload(data),
    });
}

/** The data a vector writes. */
function payload(given: unknown): Data {
    const data = fields(given, ['json', 'text', 'base64']);
    if (data['json'] !== undefined) {
        return Data.json(text(data['json']));
    }
    return data['text'] === undefined
        ? Data.bytes(base64Bytes(data['base64']))
        : Data.text(text(data['text']));
}

/** `event` as a vector writes it. */
function parts(event: CloudEvent): unknown {
    const { extensions, data, ...own } = event.parts();
    return {
        ...own,
        ...(event.extensions().length > 0 && { extensions }),
        ...(data !== undefined && {
            data:
                data.kind === 'bytes'
                    ? { base64: base64(data.bytes()) }
                    : { [data.kind]: data.text() },
        }),
    };
}

/** What a message carried. */
function read(input: Fields): unknown {
    const headers = list(input['headers']).map((one): [string, string] => {
        const [name, value] = list(one);
        return [text(name), text(value)];
    });
    const body = either(input['body'], input['body_base64']);
    const { mode, events } = received(headers, body, limits(input['limits']));
    return { mode, events: events.map(parts) };
}

/** The message that carries the events of `input`. */
function write(input: Fields): unknown {
    const message = carrying(text(input['mode']), list(input['events']).map(event));
    const body = message.body();
    const plain = textOf(body);
    return {
        headers: message.headers(),
        ...(plain === undefined ? { body_base64: base64(body) } : { body: plain }),
    };
}

/** `events` in the mode `mode`. */
function carrying(mode: string, events: readonly CloudEvent[]): Message {
    if (mode === 'batched') {
        return Message.batched(events);
    }
    if (mode !== 'binary' && mode !== 'structured') {
        throw new TypeError(`no mode ${mode}`);
    }
    const [one, ...others] = events;
    if (one === undefined || others.length > 0) {
        throw new TypeError(`one event in the mode ${mode}`);
    }
    return Message[mode](one);
}
