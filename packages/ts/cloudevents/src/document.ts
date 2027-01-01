// The JSON event format: one event as an object, and a batch as an array of them (CloudEvents'
// JSON format, sections 3 and 4).

import { textOf, thrownAs } from '@nightworksio/lunarlight-shared';
import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import { type Node, itemised, parseUnique, quoted } from '@nightworksio/lunarlight-json';

import { Data, unread } from './data.ts';
import { CloudEventError } from './error.ts';
import { type CloudEvent, SPEC_VERSION, SPECVERSION, assembled, isJson } from './event.ts';
import { Limits } from './limits.ts';
import { type Value, integer, named } from './value.ts';

/** The media type of one event in the JSON format. */
export const EVENT_JSON = 'application/cloudevents+json';

/** The media type of a batch of events in the JSON format. */
export const BATCH_JSON = 'application/cloudevents-batch+json';

/** The member a document holds data that is bytes in, as base64. */
const DATA_BASE64 = 'data_base64';

/**
 * The event the bytes of a JSON document write.
 *
 * A member that is `null` is an attribute that is not set, and `null` in `data` is the value of
 * JSON. A member no attribute has the name of is an extension, and is kept.
 *
 * @throws {@link CloudEventError}, which names the attribute it is about
 */
export function readEvent(document: Uint8Array, limits: Limits = new Limits()): CloudEvent {
    return one(document, root(document, limits), limits);
}

/**
 * The events the bytes of a JSON document of a batch write, in their order. An array of none is a
 * batch of none. A batch is read whole or not at all.
 *
 * @throws {@link CloudEventError}, which names the attribute it is about and the place of its event
 */
export function readBatch(document: Uint8Array, limits: Limits = new Limits()): CloudEvent[] {
    return eventsOf(root(document, limits), limits).map((event, place) => {
        try {
            return one(document, event, limits);
        } catch (error) {
            throw placed(error, place);
        }
    });
}

/**
 * The answer for each event the bytes of a JSON document of a batch write, in their order: the
 * event, or why it is none.
 *
 * {@link readBatch} reads a batch whole or not at all, so one producer's event that is off loses
 * every other in its batch. Here it loses itself alone, whether it breaks a rule, nests past the
 * limits, writes a name twice or is no JSON inside. A caller that acknowledges the batch has dealt
 * with the refused ones too, as nobody sends them again.
 *
 * @throws {@link CloudEventError} where there is no batch to read events from: the document is too
 *     large, no JSON around its events or no array, or has more events than the limits allow
 */
export function readEachOfBatch(
    document: Uint8Array,
    limits: Limits = new Limits(),
): (CloudEvent | CloudEventError)[] {
    const batch = reading(() => itemised(document, limits.json()));
    return eventsOf(batch.outer().root(), limits).map((event, place) => {
        try {
            const item = batch.item(event);
            if (item === undefined) {
                // What stands for no item is a scalar.
                throw new CloudEventError('not_an_event');
            }
            return one(item.bytes(), reading(() => item.read()).root(), limits);
        } catch (error) {
            return placed(error, place);
        }
    });
}

/** The values of the batch that `batch` is, no more than `limits` allow. */
function eventsOf(batch: Node, limits: Limits): readonly Node[] {
    if (batch.kind !== 'array') {
        throw new CloudEventError('not_a_batch');
    }
    if (batch.children.length > limits.mostEvents()) {
        throw new CloudEventError('too_many_events');
    }
    return batch.children;
}

/** `error`, why an event is none, of the event at `place` of its batch. */
function placed(error: unknown, place: number): CloudEventError {
    // Nothing else is thrown of an event that is being read.
    const { kind, attribute } = thrownAs(error, CloudEventError);
    return new CloudEventError(kind, attribute, place);
}

/** What `read` reads of a document, refused as the reader of JSON refuses it. */
function reading<T>(read: () => T): T {
    try {
        return read();
    } catch (error) {
        throw new CloudEventError(unread(error));
    }
}

/**
 * `event` as a JSON document, compact: the version, the specification's attributes that are set,
 * the extensions by name, and the data, a value of JSON as its producer wrote it.
 */
export function writeEvent(event: CloudEvent): string {
    const attributes = event
        .attributes()
        .map(([name, value]) => member(name, typeof value === 'string' ? quoted(value) : value));
    const members = [
        member(SPECVERSION, quoted(SPEC_VERSION)),
        ...attributes,
        ...payload(event.data()),
    ];
    return `{${members.join(',')}}`;
}

/** `events` as the JSON document of a batch, each as {@link writeEvent} writes it. */
export function writeBatch(events: readonly CloudEvent[]): string {
    return `[${events.map(writeEvent).join(',')}]`;
}

/** The member `name` of an object, whose value `value` writes. */
function member(name: string, value: string | number | boolean): string {
    return `${quoted(name)}:${String(value)}`;
}

/** The member a document holds `data` in, where there is any. */
function payload(data: Data | undefined): string[] {
    if (data === undefined) {
        return [];
    }
    const text = data.text();
    if (text === undefined) {
        return [member(DATA_BASE64, quoted(base64(data.bytes())))];
    }
    return [member('data', data.kind === 'json' ? text : quoted(text))];
}

/** The value the bytes of a document write, each name in it once, within `limits`. */
function root(document: Uint8Array, limits: Limits): Node {
    if (document.length > limits.mostBytes()) {
        throw new CloudEventError('too_large');
    }
    const text = textOf(document);
    if (text === undefined) {
        throw new CloudEventError('json');
    }
    return reading(() => parseUnique(text, limits.json()).root());
}

/** The event `node` of `document` writes. */
function one(document: Uint8Array, node: Node, limits: Limits): CloudEvent {
    if (node.kind !== 'object') {
        throw new CloudEventError('not_an_event');
    }
    const attributes = new Map<string, Value>();
    let plain: Node | undefined;
    let encoded: Node | undefined;
    for (const child of node.children) {
        const name = child.name();
        if (name === 'data') {
            plain = child;
        } else if (name === DATA_BASE64) {
            encoded = child;
        } else {
            named(name);
            // A member that is `null` is an attribute that is not set.
            if (child.kind !== 'null') {
                attributes.set(name, attribute(name, child));
            }
        }
    }
    return assembled(attributes, limits, (media) => {
        if (encoded !== undefined) {
            if (plain !== undefined) {
                throw new CloudEventError('both_data', 'data');
            }
            return decoded(encoded);
        }
        return plain === undefined ? undefined : said(document, plain, media);
    });
}

/** The value of the attribute `name` that `node` writes. */
function attribute(name: string, node: Node): Value {
    if (node.kind === 'number') {
        return integer(name, String(node.said));
    }
    if (node.said === undefined) {
        throw new CloudEventError('type', name);
    }
    // What a text holds is asked as the event is made, once every name is one.
    return node.said;
}

/** The data the member `data_base64`, `node`, writes. */
function decoded(node: Node): Data {
    const bytes = node.kind === 'string' ? fromBase64(String(node.said)) : undefined;
    if (bytes === undefined) {
        throw new CloudEventError('base64', DATA_BASE64);
    }
    return Data.bytes(bytes);
}

/** The data of the media type `media` that the member `data`, `node` of `document`, writes. */
function said(document: Uint8Array, node: Node, media: string | undefined): Data {
    if (isJson(media)) {
        return Data.of(document, node);
    }
    if (node.kind !== 'string') {
        throw new CloudEventError('data', 'data');
    }
    return Data.text(String(node.said));
}
