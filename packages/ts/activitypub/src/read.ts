// A document read within bounds, as plain JSON.
//
// ActivityPub's documents are JSON-LD, and no JSON-LD processor reads them here: a document is
// read as the JSON it is written as, by the names Activity Streams gives its members, once it
// names the Activity Streams context. That needs no fetch of a context and no expansion whose size
// a stranger chooses.
//
// A document is read whole before anything is taken from it, so its size and its depth are
// bounded, and one in which an object has a key twice is refused: two readers of it could each
// keep a different one.

import type { MediaReading } from '@nightworksio/lunarlight-http';
import { type Bytes, counts, textOf, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    type Json,
    type JsonError,
    JsonNumber,
    JsonObject,
    Limits as JsonLimits,
    parse,
} from '@nightworksio/lunarlight-json';

import { refused } from './error.ts';
import { Ids } from './id.ts';
import { STREAMS, STREAMS_HTTP } from './media.ts';

/** A body as it was received: bytes, or text that is written as UTF-8. */
export type Body = Uint8Array | string;

/**
 * How much of a document is read: its bytes, and how deep its arrays and objects nest. By default
 * 256 KiB, 32 deep: far past any actor's document, and small enough that a request naming a
 * hostile document costs its reader little.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #depth: number;

    /**
     * At most `bytes` bytes of a document, its arrays and objects nested at most `depth` deep.
     *
     * @throws {RangeError} where either is not a whole number, or is negative
     */
    constructor(bytes: number = 256 * 1024, depth = 32) {
        [this.#bytes, this.#depth] = counts(bytes, depth);
    }

    /**
     * The same limits, reading at most `bytes` bytes of a document.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(bytes, this.#depth);
    }

    /**
     * The same limits, reading arrays and objects nested at most `depth` deep.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    depth(depth: number): Limits {
        return new Limits(this.#bytes, depth);
    }

    /** The most bytes of a document read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The deepest arrays and objects nest in a document read. */
    mostDepth(): number {
        return this.#depth;
    }
}

/**
 * How a document that names no `@context` is read: refused, as any JSON a server answers may be
 * one, or read as if it named Activity Streams, as Activity Streams 2.0 asks of a document served
 * as `application/activity+json`.
 */
export type Context = 'required' | 'assumed';

/**
 * What a document is read within: its limits, the ids it and the documents it names may have, how
 * one without a context is read, and how the media type it is answered as is read.
 */
export interface Rules {
    readonly limits: Limits;
    readonly ids: Ids;
    readonly context: Context;
    /**
     * How the `Content-Type` a document is answered with is read: strictly, as RFC 9110 writes one,
     * unless a caller that has to take what some servers write asks for a lenient reading.
     */
    readonly media: MediaReading;
}

/**
 * The default limits, HTTPS ids with no port, a context required and a media type read strictly,
 * with what `given` says instead.
 */
export function rules(given: Partial<Rules> = {}): Rules {
    return { limits: new Limits(), ids: new Ids(), context: 'required', media: 'strict', ...given };
}

/** The most a count is read as: what every language holds exactly as a number. */
export const MOST_COUNT: number = Number.MAX_SAFE_INTEGER;

/** Whether `node` is an object. */
export function isObject(node: Json | undefined): node is JsonObject {
    return node instanceof JsonObject;
}

/** `body` as bytes. */
export function bytesOf(body: Body): Bytes {
    return typeof body === 'string' ? utf8(body) : Uint8Array.from(body);
}

/** `body` read as a JSON object within `limits`, with no key written twice. */
export function object(body: Body, limits: Limits): JsonObject {
    // The bytes are held to the bound here, before the JSON reader is asked; a text of more UTF-16
    // code units than the bound is longer in bytes too, and is refused before it is encoded.
    if (typeof body === 'string' && body.length > limits.mostBytes()) {
        throw refused('too_large');
    }
    const bytes = bytesOf(body);
    if (bytes.length > limits.mostBytes()) {
        throw refused('too_large');
    }
    const text = textOf(bytes);
    if (text === undefined) {
        throw refused('not_json');
    }
    const within = new JsonLimits()
        .bytes(limits.mostBytes())
        .depth(Math.max(0, limits.mostDepth()));
    let document;
    try {
        document = parse(text, within);
    } catch (error) {
        // The JSON reader refuses a text with a `JsonError`, and nothing else.
        const { kind } = error as JsonError;
        throw refused(kind === 'too_large' || kind === 'too_deep' ? kind : 'not_json');
    }
    if (document.duplicates.length > 0) {
        throw refused('repeated');
    }
    const root = document.value();
    if (!isObject(root)) {
        throw refused('not_object');
    }
    return root;
}

/**
 * `body` read as an Activity Streams document within `rules`: an object that names the Activity
 * Streams context, or, where the rules assume it, names none.
 */
export function streams(body: Body, given: Rules): JsonObject {
    const root = object(body, given.limits);
    const context = root.member('@context');
    const named = (node: Json | undefined): boolean => node === STREAMS || node === STREAMS_HTTP;
    let holds = given.context === 'assumed';
    if (root.has('@context')) {
        holds = Array.isArray(context) ? context.some(named) : named(context);
    }
    if (!holds) {
        throw refused('context');
    }
    return root;
}

/** The member `key` of `node`: nothing where it is missing or `null`, as JSON-LD reads a `null`. */
export function member(node: Json | undefined, key: string): Json | undefined {
    return isObject(node) ? node.member(key) : undefined;
}

/** The text of the member `key` of `node`, where it has one; refused where it is not a string. */
export function text(node: Json | undefined, key: string): string | undefined {
    const found = member(node, key);
    if (found !== undefined && typeof found !== 'string') {
        throw refused('shape');
    }
    return found;
}

/** The text of the member `key` of `node`, which it must have. */
export function required(node: Json | undefined, key: string): string {
    const found = text(node, key);
    if (found === undefined) {
        throw refused('missing');
    }
    return found;
}

/** The id `node` names: itself where it is a string, or its `id` where it is an object that has one. */
export function idOf(node: Json | undefined): string | undefined {
    if (typeof node === 'string') {
        return node;
    }
    const id = isObject(node) ? node.member('id') : undefined;
    return typeof id === 'string' ? id : undefined;
}

/** The id the member `key` of `node` names; refused where it is there and names no id. */
export function reference(node: Json | undefined, key: string): string | undefined {
    const found = member(node, key);
    const id = idOf(found);
    if (found !== undefined && id === undefined) {
        throw refused('shape');
    }
    return id;
}

/** A count of the member `key` of `node`: a whole number from zero, as far as {@link MOST_COUNT}. */
export function count(node: Json | undefined, key: string): number | undefined {
    const found = member(node, key);
    if (found === undefined) {
        return undefined;
    }
    const raw = found instanceof JsonNumber ? found.written : '';
    if (!/^\d+$/.test(raw) || Number(raw) > MOST_COUNT) {
        throw refused('shape');
    }
    return Number(raw);
}

/** The strings `node`, a list, holds; refused where it is not a list of strings. */
export function strings(node: Json | undefined): string[] {
    if (!Array.isArray(node) || !node.every((item) => typeof item === 'string')) {
        throw refused('shape');
    }
    return [...(node as readonly string[])];
}
