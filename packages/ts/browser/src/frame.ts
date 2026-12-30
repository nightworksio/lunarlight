// A frame read as one JSON object, what a frame of either protocol is, and the JSON a command is
// written in, as the Rust crate reads and writes them through `lunarlight-json`.

import { Limits as BytesLimits } from '@nightworksio/lunarlight-shared';
import { type Node, asString, parseFrame, quoted } from '@nightworksio/lunarlight-json';

import { BrowserError } from './error.ts';

// What a node says, where it is a string, as every reader of JSON asks it.
export { type Node, asString } from '@nightworksio/lunarlight-json';

/** 64 MiB, the most bytes of a frame read by default, in UTF-8. */
export const BYTES: number = 64 * 1024 * 1024;

/** The most arrays and objects inside each other read by default. */
export const DEPTH = 64;

/**
 * The most a run reads of one frame it receives: how many bytes, and how deep.
 *
 * By default 64 MiB, nested 64 deep. A screenshot arrives whole in one frame, as base64: a page of a
 * few screens is a megabyte or two, and one of the longest side a run captures, full of
 * photographs, a few tens. 64 is deeper than either protocol nests what it answers a run with. A
 * caller that shoots small pages lowers the bytes, so that a browser gone wrong cannot make it hold
 * more.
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
 * `text` read as one JSON object within `limits`, no member of which, at any depth, is named twice:
 * the root a frame of either protocol is read from, by `cdp.message` or `bidi.message`.
 *
 * A member named twice is read as the first by some readers and the last by others, so a frame that
 * has one means two things, and is refused as `repeated` at the later of the two keys.
 *
 * @throws {BrowserError} `too_large`, `too_deep`, `repeated` or `unreadable` at the byte where the
 * text is wrong, and `malformed` where it is JSON and no object.
 */
export function read(text: string, limits: Limits = new Limits()): Node {
    return parseFrame(
        text,
        limits.mostBytes(),
        limits.mostDepth(),
        (why, at) => new BrowserError(why === 'not_an_object' ? 'malformed' : why, at),
    );
}

/**
 * What a frame a browser sent is, in either protocol.
 *
 * Both protocols say the same three things: a command was carried out, with its result; a command
 * was not; or something happened. What differs is how each is written, which `cdp.message` and
 * `bidi.message` read. An id is a whole number a JavaScript number holds exactly, where Rust reads
 * up to 2^64 − 1; a run's own ids count up from 1.
 */
export type Message =
    /** The command of this id was carried out, in this session where the protocol names one. */
    | {
          readonly is: 'reply';
          readonly id: number;
          readonly session: string | undefined;
          readonly result: Node;
      }
    /**
     * A command was not carried out: its id, none where the browser could not tell, and the
     * error's code, BiDi's word for it or the number the DevTools Protocol gives it, as written.
     */
    | {
          readonly is: 'failure';
          readonly id: number | undefined;
          readonly session: string | undefined;
          readonly code: string | undefined;
      }
    /** Something happened: what, and what it carries, an object, where it carries one. */
    | {
          readonly is: 'event';
          readonly method: string;
          readonly session: string | undefined;
          readonly params: Node | undefined;
      };

/** The member `key` of `object`, where it is an object that has one. */
export function member(object: Node | undefined, key: string): Node | undefined {
    return object?.kind === 'object'
        ? object.children.find((child) => child.name() === key)
        : undefined;
}

/** The items of `node`, where it is a list, and none where it is not. */
export function listOf(node: Node | undefined): readonly Node[] {
    return node?.kind === 'array' ? node.children : [];
}

/** The member `key` of `object`, where it is an object. */
export function objectOf(object: Node | undefined, key: string): Node | undefined {
    const node = member(object, key);
    return node?.kind === 'object' ? node : undefined;
}

/** What the member `key` of `object` says, where it is a string. */
export function stringOf(object: Node | undefined, key: string): string | undefined {
    return asString(member(object, key));
}

/** How a number is written, where `node` is one. */
export function written(node: Node | undefined): string | undefined {
    return node?.kind === 'number' && typeof node.said === 'string' ? node.said : undefined;
}

/**
 * A whole number as JSON writes one, digits alone, where it is one a number holds exactly: no more
 * than 2^53 − 1, where Rust reads up to 2^64 − 1.
 */
export function count(node: Node | undefined): number | undefined {
    const digits = written(node);
    if (digits === undefined || !/^\d+$/.test(digits)) {
        return undefined;
    }
    const read = Number(digits);
    return Number.isSafeInteger(read) ? read : undefined;
}

/**
 * A member that may be missing, read by `readAs`: nothing where it is missing, and `malformed` at
 * the member where `readAs` finds it of another type.
 */
export function optional<T>(
    object: Node,
    key: string,
    readAs: (node: Node) => T | undefined,
): T | undefined {
    const node = member(object, key);
    if (node === undefined) {
        return undefined;
    }
    const value = readAs(node);
    if (value === undefined) {
        throw new BrowserError('malformed', node.span[0]);
    }
    return value;
}

/** `text` as a JSON string, quotes included. */
export function string(text: string): string {
    return quoted(text);
}

/**
 * `hundredths` of a whole, written as JSON writes the number: `150` is `1.5`, `200` is `2` and `125`
 * is `1.25`.
 */
export function hundredths(value: number): string {
    return String(value / 100);
}

/** An argument of a call as JSON writes it. */
export function value(argument: string | number): string {
    return typeof argument === 'string' ? string(argument) : String(argument);
}
