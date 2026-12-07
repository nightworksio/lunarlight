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

import { type Bytes, textOf, utf8 } from '@nightworksio/lunarlight-bytes';

import { refused } from './error.ts';
import { Ids } from './id.ts';
import { type Json, JsonNumber, type JsonObject, parse, isObject } from './json.ts';
import { STREAMS, STREAMS_HTTP } from './media.ts';

/** A body as it was received: bytes, or text that is written as UTF-8. */
export type Body = Uint8Array | string;

/**
 * How much of a document is read: its bytes, and how deep its arrays and objects nest. By default
 * 256 KiB, 32 deep: far past any actor's document, and small enough that a request naming a
 * hostile document costs its reader little.
 */
export class Limits {
    readonly bytes: number;
    readonly depth: number;

    constructor(bytes: number = 256 * 1024, depth = 32) {
        this.bytes = bytes;
        this.depth = depth;
    }
}

/**
 * How a document that names no `@context` is read: refused, as any JSON a server answers may be
 * one, or read as if it named Activity Streams, as Activity Streams 2.0 asks of a document served
 * as `application/activity+json`.
 */
export type Context = 'required' | 'assumed';

/** What a document is read within: its limits, the ids it and the documents it names may have, and how one without a context is read. */
export interface Rules {
    readonly limits: Limits;
    readonly ids: Ids;
    readonly context: Context;
}

/** The default limits, HTTPS ids with no port, and a context required, with what `given` says instead. */
export function rules(given: Partial<Rules> = {}): Rules {
    return { limits: new Limits(), ids: new Ids(), context: 'required', ...given };
}

/** The most a count is read as: what every language holds exactly as a number. */
export const MOST_COUNT: number = Number.MAX_SAFE_INTEGER;

/** `body` as bytes. */
export function bytesOf(body: Body): Bytes {
    return typeof body === 'string' ? utf8(body) : Uint8Array.from(body);
}

/** `body` read as a JSON object within `limits`, with no key written twice. */
export function object(body: Body, limits: Limits): JsonObject {
    const bytes = bytesOf(body);
    if (bytes.length > limits.bytes) {
        throw refused('too_large');
    }
    const text = textOf(bytes);
    const parsed = text === undefined ? 'not_json' : parse(text, limits.depth);
    if (typeof parsed === 'string') {
        throw refused(parsed);
    }
    if (parsed.repeated) {
        throw refused('repeated');
    }
    if (!isObject(parsed.value)) {
        throw refused('not_object');
    }
    return parsed.value;
}

/**
 * `body` read as an Activity Streams document within `rules`: an object that names the Activity
 * Streams context, or, where the rules assume it, names none.
 */
export function streams(body: Body, given: Rules): JsonObject {
    const root = object(body, given.limits);
    const context = root.get('@context');
    const named = (node: Json | undefined): boolean => node === STREAMS || node === STREAMS_HTTP;
    const holds =
        context === undefined
            ? given.context === 'assumed'
            : Array.isArray(context)
              ? context.some(named)
              : named(context);
    if (!holds) {
        throw refused('context');
    }
    return root;
}

/** The member `key` of `node`: nothing where it is missing or `null`, as JSON-LD reads a `null`. */
export function member(node: Json | undefined, key: string): Json | undefined {
    return isObject(node) ? (node.get(key) ?? undefined) : undefined;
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
    const id = isObject(node) ? node.get('id') : undefined;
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
    const raw = found instanceof JsonNumber ? found.raw : '';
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
