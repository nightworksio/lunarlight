// An event over HTTP: the binary mode, whose attributes are headers and whose data is the body, and
// the structured and the batched mode, whose body is a document (CloudEvents' HTTP protocol
// binding, section 3).

import { lower, textOf, trimmed, utf8 } from '@nightworksio/lunarlight-shared';
import { percentDecode, percentEncode } from '@nightworksio/lunarlight-encoding';
import { type Headers, MediaType, headerValues } from '@nightworksio/lunarlight-http';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { Data } from './data.ts';
import {
    BATCH_JSON,
    EVENT_JSON,
    readBatch,
    readEvent,
    writeBatch,
    writeEvent,
} from './document.ts';
import { CloudEventError } from './error.ts';
import { type CloudEvent, SPEC_VERSION, SPECVERSION, assembled, isJson } from './event.ts';
import { Limits } from './limits.ts';
import { type Value, named } from './value.ts';

/** What the header of an attribute starts with. */
export const HEADER_PREFIX = 'ce-';

/** The header the media type of a body is in, which is the data's in the binary mode. */
const CONTENT_TYPE = 'content-type';

/** The attribute that is the media type of the data, which the binding has that header say. */
const MEDIA = 'datacontenttype';

/** What the media type of every event format starts with. */
const FORMATS = 'application/cloudevents';

/**
 * The characters of an attribute a header carries as they are, beside the unreserved ones: those of
 * ASCII that print, but the space, the double quote and the percent sign.
 */
const KEPT = "!#$&'()*+,/:;<=>?@[\\]^`{|}";

/**
 * How a message carries events: `binary`, one event with its attributes in headers and its data the
 * body; `structured`, one event, whole in the body as a document; `batched`, any number of events,
 * in the body as one document. A sender uses the last only where its receiver asked for it.
 */
export type Mode = 'binary' | 'structured' | 'batched';

/** Every mode, in the order the Rust crate declares them. */
export const MODES: readonly Mode[] = ['binary', 'structured', 'batched'];

/**
 * The mode of a message whose `Content-Type` is `contentType`, or that has none, as the binding has
 * a receiver tell them apart.
 *
 * @throws {@link CloudEventError} of `mode` for an event format that is not JSON
 */
export function modeOf(contentType?: string): Mode {
    if (contentType === undefined) {
        return 'binary';
    }
    const essence = MediaType.parse(contentType)?.essence();
    if (essence === EVENT_JSON) {
        return 'structured';
    }
    if (essence === BATCH_JSON) {
        return 'batched';
    }
    if (lower(trimmed(contentType, ' \t')).startsWith(FORMATS)) {
        throw new CloudEventError('mode');
    }
    return 'binary';
}

/**
 * The headers and the body that carry events, for a request or a response alike. It shows the names
 * of its headers and the length of its body.
 */
export class Message {
    readonly #headers: Headers;
    readonly #body: Uint8Array<ArrayBuffer>;

    private constructor(headers: Headers, body: Uint8Array) {
        this.#headers = headers;
        this.#body = body.slice();
    }

    /**
     * `event` in the binary mode. Its data is the body, and data that says no media type and is a
     * value of JSON is said to be `application/json`, as it was in JSON without a word.
     *
     * @throws {@link CloudEventError} of `mode` where the media type of the data is an event format's:
     *     whoever receives the message tells its mode by that type alone, and would read the data as
     *     the event, so such an event is sent in the structured mode. Of `charset` where the data is
     *     a text whose media type names a character encoding other than UTF-8: the body would be
     *     bytes of another one than it says. A value of JSON is in UTF-8 whatever its type names
     */
    static binary(event: CloudEvent): Message {
        const data = event.data();
        const media =
            event.datacontenttype ?? (data?.kind === 'json' ? 'application/json' : undefined);
        if (!isReadAsBinary(media)) {
            throw new CloudEventError('mode', MEDIA);
        }
        if (data?.kind === 'text' && !carries(String(media), String(data.text()))) {
            throw new CloudEventError('charset', MEDIA);
        }
        const attributes = event
            .attributes()
            .filter(([name]) => name !== MEDIA)
            .map(([name, value]) => header(name, value));
        const headers = [header(SPECVERSION, SPEC_VERSION), ...attributes];
        return new Message(
            media === undefined ? headers : [...headers, [CONTENT_TYPE, media]],
            data?.bytes() ?? new Uint8Array(),
        );
    }

    /** `event` in the structured mode: the document it writes, whole in the body. */
    static structured(event: CloudEvent): Message {
        return new Message([[CONTENT_TYPE, EVENT_JSON]], utf8(writeEvent(event)));
    }

    /**
     * `events` in the batched mode: the document of the batch in the body. It is sent only to a
     * receiver that asked for batches.
     */
    static batched(events: readonly CloudEvent[]): Message {
        return new Message([[CONTENT_TYPE, BATCH_JSON]], utf8(writeBatch(events)));
    }

    /**
     * The headers: the media type of the body, and in the binary mode each attribute, each a name in
     * lower case and a value of printable ASCII, as `fetch` takes them.
     */
    headers(): [string, string][] {
        return this.#headers.map(([name, value]) => [name, value]);
    }

    /** The body. */
    body(): Uint8Array<ArrayBuffer> {
        return this.#body.slice();
    }

    /** The names of its headers, and the length of its body. */
    toJSON(): object {
        return { headers: this.#headers.map(([name]) => name), body: this.#body.length };
    }
}

inspectedAs(Message, 'Message', (message) => message.toJSON());

/** The events a message carried, and how. */
export interface Received {
    /** How the message carried them. */
    readonly mode: Mode;
    /** The events, in their order: one, unless they came as a batch. */
    readonly events: readonly CloudEvent[];
}

/**
 * The events of the message `headers` and `body` are, a request or a response, in whichever mode it
 * is. A `Headers` of the platform is handed over as `[...headers]`.
 *
 * In the binary mode an empty body is no data, and a body of a media type that is not JSON's is
 * bytes. A header whose name does not start with {@link HEADER_PREFIX} is none of the event's, and
 * is passed over.
 *
 * @throws {@link CloudEventError}, which names the attribute it is about
 */
export function received(
    headers: Headers,
    body: Uint8Array,
    limits: Limits = new Limits(),
): Received {
    const types = headerValues(headers, CONTENT_TYPE);
    if (types.length > 1) {
        throw new CloudEventError('repeated', MEDIA);
    }
    const mode = modeOf(types[0]);
    switch (mode) {
        case 'binary':
            return { mode, events: [binary(headers, types[0], body, limits)] };
        case 'structured':
            return { mode, events: [readEvent(body, limits)] };
        case 'batched':
            return { mode, events: readBatch(body, limits) };
    }
}

/** Whether a message whose `Content-Type` is `media` is read as one in the binary mode. */
function isReadAsBinary(media: string | undefined): boolean {
    try {
        return modeOf(media) === 'binary';
    } catch {
        return false;
    }
}

/** The header the attribute `name` is in, its value escaped. */
function header(name: string, value: Value): [string, string] {
    return [`${HEADER_PREFIX}${name}`, percentEncode(String(value), KEPT)];
}

/** The event of a message in the binary mode. */
function binary(
    headers: Headers,
    contentType: string | undefined,
    body: Uint8Array,
    limits: Limits,
): CloudEvent {
    let size = body.length;
    const attributes = new Map<string, Value>();
    for (const [name, value] of headers) {
        const own = lower(name);
        if (!own.startsWith(HEADER_PREFIX)) {
            continue;
        }
        const attribute = own.slice(HEADER_PREFIX.length);
        named(attribute);
        // The media type of the data is the body's own header, and the binding has no other say it.
        if (attribute === MEDIA || attribute === 'data') {
            throw new CloudEventError('name', attribute);
        }
        size += attribute.length + utf8(value).length;
        const text = unescaped(value);
        if (text === undefined) {
            throw new CloudEventError('escape', attribute);
        }
        if (attributes.has(attribute)) {
            throw new CloudEventError('repeated', attribute);
        }
        attributes.set(attribute, text);
    }
    if (size > limits.mostBytes()) {
        throw new CloudEventError('too_large');
    }
    if (contentType !== undefined) {
        attributes.set(MEDIA, trimmed(contentType, ' \t'));
    }
    return assembled(attributes, limits, (media) => {
        if (body.length === 0) {
            return undefined;
        }
        // A body that says no media type is bytes: what a document leaves out for JSON, the binding
        // asks to be said.
        if (media === undefined || !isJson(media)) {
            return Data.bytes(body);
        }
        const text = textOf(body);
        if (text === undefined) {
            throw new CloudEventError('data', 'data');
        }
        return Data.json(text, limits);
    });
}

/**
 * The text the value `value` of an attribute's header writes, or nothing where it writes none: its
 * quoted strings read first, each `\` in one taking the character after it as it is, and then its
 * escapes once.
 *
 * Nothing here quotes, and neither does any writer of version 1.0.2 of the binding. An earlier
 * version wrote a value with a space in it as a quoted string, and a receiver reads those still.
 */
function unescaped(value: string): string | undefined {
    if (/[^\0-\x7f]/.test(value)) {
        return undefined;
    }
    // A quoted string is every other piece between the quotes no `\` in one takes.
    let plain = '';
    let quoted = false;
    let taken = false;
    for (const character of trimmed(value, ' \t')) {
        if (taken) {
            plain += character;
            taken = false;
        } else if (character === '"') {
            quoted = !quoted;
        } else if (quoted && character === '\\') {
            taken = true;
        } else {
            plain += character;
        }
    }
    return quoted ? undefined : textOf(percentDecode(plain));
}

/**
 * Whether a text of the media type `media` is carried by its bytes of UTF-8: where the type names no
 * character encoding or that one, or names ASCII and the text is within it.
 */
function carries(media: string, text: string): boolean {
    const charset = lower(MediaType.parse(media)?.parameter('charset') ?? 'utf-8');
    return charset === 'utf-8' || (charset === 'us-ascii' && !/[^\0-\x7f]/.test(text));
}
