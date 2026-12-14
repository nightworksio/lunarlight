// A frame read as one JSON object, as the Rust crate reads one through `lunarlight-json`, and the
// JSON a frame is written in.

import { Limits as BytesLimits, lossy, trimmed, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    type Document,
    JsonError,
    Limits as JsonLimits,
    type Node,
    parse as parseJson,
    parseUnique,
} from '@nightworksio/lunarlight-json';

import { GatewayError } from './error.ts';

export type { Node } from '@nightworksio/lunarlight-json';

/** 4 MiB, the most bytes of a frame read by default, in UTF-8. */
export const BYTES: number = 4 * 1024 * 1024;

/** The most arrays and objects inside each other read by default. */
export const DEPTH = 128;

/**
 * The most a session reads of one frame it receives: how many bytes, and how deep.
 *
 * By default 4 MiB, nested 128 deep. Discord's largest dispatch is the guild a bot is in, with its
 * channels, roles and members, which runs to a few hundred kilobytes for a large community and past
 * a megabyte only for the largest; Slack's envelopes are smaller still. 128 is the depth most JSON
 * readers stop at, so whatever reads a dispatch's data next reads it too. A caller that holds a
 * connection to a larger guild raises it.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
export class Limits extends BytesLimits {
    /** At most `bytes` bytes, at most `depth` deep: a `RangeError` where either is no count. */
    constructor(bytes: number = BYTES, depth: number = DEPTH) {
        super(bytes, depth);
    }
}

/**
 * `text` read as one JSON value within `bytes` bytes and `depth` arrays and objects inside each
 * other: `too_large`, `too_deep` or `unreadable`, at the byte where it is wrong, where it is not.
 */
export function parse(text: string, bytes: number, depth: number): Document {
    try {
        return parseJson(text, new JsonLimits().bytes(bytes).depth(depth));
    } catch (error) {
        throw refusal(error);
    }
}

/**
 * `text` read as one JSON object within `limits`, no member of which, at any depth, is named twice.
 *
 * A member named twice is read as the first by some readers and the last by others, so a frame that
 * has one means two things, and is refused as `repeated` at the later of the two keys.
 */
export function read(text: string, limits: Limits): Node {
    let document: Document;
    try {
        document = parseUnique(
            text,
            new JsonLimits().bytes(limits.mostBytes()).depth(limits.mostDepth()),
        );
    } catch (error) {
        throw refusal(error);
    }
    const root = document.root();
    if (root.kind !== 'object') {
        throw new GatewayError('malformed', { offset: 0 });
    }
    return root;
}

/** Why the JSON reader refused a frame, as the gateway names it, at the byte where it is wrong. */
function refusal(error: unknown): GatewayError {
    // Nothing else is thrown: the depth is bounded before it could reach the stack's.
    const { kind, at } = error as JsonError;
    const named = kind === 'too_large' || kind === 'too_deep' || kind === 'repeated';
    return new GatewayError(named ? kind : 'unreadable', { offset: at });
}

/** The member `key` of `object`, where it is an object that has one. */
export function member(object: Node | undefined, key: string): Node | undefined {
    return object?.kind === 'object'
        ? object.children.findLast((child) => child.name() === key)
        : undefined;
}

/**
 * What a member that may be missing or `null` holds, read by `readAs`: nothing where it is missing
 * or `null`, or `malformed` at the member where `readAs` finds it of another type.
 */
export function optional<T>(
    object: Node,
    key: string,
    readAs: (node: Node) => T | undefined,
): T | undefined {
    const node = member(object, key);
    if (node === undefined || node.kind === 'null') {
        return undefined;
    }
    const read = readAs(node);
    if (read === undefined) {
        throw new GatewayError('malformed', { offset: node.span[0] });
    }
    return read;
}

/**
 * A whole number as JSON writes one, digits alone, where it is one a number holds exactly: no more
 * than 2^53 − 1, where Rust reads up to 2^64 − 1.
 */
export function count(node: Node | undefined): number | undefined {
    const written = node?.kind === 'number' ? node.said : undefined;
    if (typeof written !== 'string' || !/^\d+$/.test(written)) {
        return undefined;
    }
    const read = Number(written);
    return Number.isSafeInteger(read) ? read : undefined;
}

/** `text`, which is JSON, without the spaces JSON allows around a value. */
export function unspaced(text: string): string {
    return trimmed(text, ' \t\n\r');
}

/** What `node` says, where it is a string. */
export function textOf(node: Node | undefined): string | undefined {
    return node?.kind === 'string' && typeof node.said === 'string' ? node.said : undefined;
}

/** What `node` says, where it is a bool. */
export function boolOf(node: Node | undefined): boolean | undefined {
    return node?.kind === 'bool' && typeof node.said === 'boolean' ? node.said : undefined;
}

/** The text `node` is written as in `text`, or `null` where there is none. */
export function raw(text: string, node: Node | undefined): string {
    if (node === undefined) {
        return 'null';
    }
    const [start, end] = node.span;
    return lossy(utf8(text).subarray(start, end));
}
