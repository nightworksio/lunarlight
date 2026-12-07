// A frame read as one JSON object, as the Rust crate `lunarlight-json` reads one, and the JSON a
// frame is written in.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { GatewayError } from './error.ts';

/**
 * The most a session reads of one frame it receives: how many bytes, and how deep.
 *
 * By default 4 MiB, nested 128 deep. Discord's largest dispatch is the guild a bot is in, with its
 * channels, roles and members, which runs to a few hundred kilobytes for a large community and past
 * a megabyte only for the largest; Slack's envelopes are smaller still. 128 is the depth most JSON
 * readers stop at, so whatever reads a dispatch's data next reads it too. A caller that holds a
 * connection to a larger guild raises it.
 */
export class Limits {
    /** The most bytes of a frame, in UTF-8. */
    readonly bytes: number;
    /** The most arrays and objects inside each other. */
    readonly depth: number;

    /** At most `bytes` bytes, at most `depth` deep: a `RangeError` where either is no count. */
    constructor(bytes: number = 4 * 1024 * 1024, depth = 128) {
        for (const bound of [bytes, depth]) {
            if (!Number.isSafeInteger(bound) || bound < 0) {
                throw new RangeError(`a limit is a count, not ${bound}`);
            }
        }
        this.bytes = bytes;
        this.depth = depth;
    }
}

/** A number of JSON, as it is written. */
export class Written {
    readonly written: string;

    constructor(written: string) {
        this.written = written;
    }
}

/** A value of JSON: an object's members by name, an array's items, a string, a number or a word. */
export type Value = Map<string, Node> | Node[] | string | Written | boolean | null;

/** A value, and where it is written in the text, as indexes of its UTF-16 code units. */
export interface Node {
    readonly start: number;
    readonly end: number;
    readonly value: Value;
}

/** A text read as JSON, with its value. */
export interface Document {
    readonly text: string;
    readonly root: Node;
}

/** How the text that is not JSON is wrong: not JSON, or deeper than is read. */
type Wrong = 'unreadable' | 'too_deep';

/** That a text stopped being read, at a UTF-16 index of it. */
class Stopped extends Error {
    readonly wrong: Wrong;
    readonly at: number;

    constructor(wrong: Wrong, at: number) {
        super(wrong);
        this.wrong = wrong;
        this.at = at;
    }
}

const SIMPLE: Readonly<Record<string, string>> = {
    '"': '"',
    '\\': '\\',
    '/': '/',
    b: '\b',
    f: '\f',
    n: '\n',
    r: '\r',
    t: '\t',
};

const NUMBER = /-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?/y;
const HEX = /^[0-9a-fA-F]{4}$/;

/**
 * `text` read as one JSON value within `bytes` bytes and `depth` arrays and objects inside each
 * other, as RFC 8259 defines it, with every member of an object, at any depth, that names a member
 * before it in that object. A byte order mark at its start is passed over.
 */
export function parse(
    text: string,
    bytes: number,
    depth: number,
): { readonly document: Document; readonly repeated: number | undefined } {
    if (utf8(text).length > bytes) {
        throw new GatewayError('too_large', { offset: bytes });
    }
    let at = text.startsWith('﻿') ? 1 : 0;
    let open = 0;
    let repeated: number | undefined;

    const space = () => {
        while (at < text.length && ' \t\n\r'.includes(text.charAt(at))) {
            at++;
        }
    };
    const hex = (): number => {
        const digits = text.slice(at, at + 4);
        if (!HEX.test(digits)) {
            throw new Stopped('unreadable', at);
        }
        at += 4;
        return Number.parseInt(digits, 16);
    };
    const escape = (): string => {
        const start = at;
        const kind = text.charAt(at + 1);
        at += 2;
        const simple = SIMPLE[kind];
        if (simple !== undefined) {
            return simple;
        }
        if (kind !== 'u') {
            throw new Stopped('unreadable', start);
        }
        const code = hex();
        if (code < 0xd800 || code >= 0xe000) {
            return String.fromCharCode(code);
        }
        if (code >= 0xdc00 || text.slice(at, at + 2) !== '\\u') {
            throw new Stopped('unreadable', start);
        }
        at += 2;
        const low = hex();
        if (low < 0xdc00 || low >= 0xe000) {
            throw new Stopped('unreadable', start);
        }
        return String.fromCharCode(code, low);
    };
    const string = (): string => {
        at++;
        let said = '';
        for (;;) {
            const code = text.charCodeAt(at);
            if (code === 0x22) {
                at++;
                return said;
            }
            if (code === 0x5c) {
                said += escape();
            } else if (Number.isNaN(code) || code < 0x20 || lone(text, at)) {
                // A lone surrogate is no character, and Rust's text cannot hold one.
                throw new Stopped('unreadable', at);
            } else {
                said += text.charAt(at);
                at++;
            }
        }
    };
    const word = (): boolean | null => {
        for (const [written, value] of [
            ['true', true],
            ['false', false],
            ['null', null],
        ] as const) {
            if (text.startsWith(written, at)) {
                at += written.length;
                return value;
            }
        }
        throw new Stopped('unreadable', at);
    };
    const container = (close: string, item: () => void) => {
        if (open >= depth) {
            throw new Stopped('too_deep', at);
        }
        open++;
        at++;
        space();
        if (text.charAt(at) === close) {
            at++;
            open--;
            return;
        }
        for (;;) {
            item();
            space();
            const next = text.charAt(at);
            if (next !== ',' && next !== close) {
                throw new Stopped('unreadable', at);
            }
            at++;
            if (next === close) {
                open--;
                return;
            }
            space();
        }
    };
    const value = (): Node => {
        space();
        const start = at;
        const first = text.charAt(at);
        let found: Value;
        if (first === '{') {
            const members = new Map<string, Node>();
            container('}', () => {
                const key = at;
                if (text.charAt(at) !== '"') {
                    throw new Stopped('unreadable', at);
                }
                const name = string();
                space();
                if (text.charAt(at) !== ':') {
                    throw new Stopped('unreadable', at);
                }
                at++;
                const member = value();
                if (members.has(name)) {
                    repeated ??= key;
                } else {
                    members.set(name, member);
                }
            });
            found = members;
        } else if (first === '[') {
            const items: Node[] = [];
            container(']', () => items.push(value()));
            found = items;
        } else if (first === '"') {
            found = string();
        } else if (first === '-' || (first >= '0' && first <= '9')) {
            NUMBER.lastIndex = at;
            const number = NUMBER.exec(text);
            if (number === null) {
                throw new Stopped('unreadable', at);
            }
            at += number[0].length;
            found = new Written(number[0]);
        } else {
            found = word();
        }
        return { start, end: at, value: found };
    };

    try {
        const root = value();
        space();
        if (at < text.length) {
            throw new Stopped('unreadable', at);
        }
        return {
            document: { text, root },
            repeated: repeated === undefined ? undefined : byteAt(text, repeated),
        };
    } catch (error) {
        // Nothing else is thrown: the depth is bounded before it could reach the stack's.
        const { wrong, at: where } = error as Stopped;
        throw new GatewayError(wrong, { offset: byteAt(text, where) });
    }
}

/**
 * `text` read as one JSON object within `limits`, no member of which, at any depth, is named twice.
 *
 * A member named twice is read as the first by some readers and the last by others, so a frame that
 * has one means two things, and is refused.
 */
export function read(text: string, limits: Limits): Node {
    const { document, repeated } = parse(text, limits.bytes, limits.depth);
    if (repeated !== undefined) {
        throw new GatewayError('repeated', { offset: repeated });
    }
    if (!(document.root.value instanceof Map)) {
        throw new GatewayError('malformed', { offset: 0 });
    }
    return document.root;
}

/** The member `key` of `object`, where it is an object that has one. */
export function member(object: Node | undefined, key: string): Node | undefined {
    return object?.value instanceof Map ? object.value.get(key) : undefined;
}

/**
 * What a member that may be missing or `null` holds, read by `readAs`: nothing where it is missing
 * or `null`, or `malformed` at the member where `readAs` finds it of another type.
 */
export function optional<T>(
    text: string,
    object: Node,
    key: string,
    readAs: (value: Value) => T | undefined,
): T | undefined {
    const node = member(object, key);
    if (node === undefined || node.value === null) {
        return undefined;
    }
    const read = readAs(node.value);
    if (read === undefined) {
        throw new GatewayError('malformed', { offset: byteAt(text, node.start) });
    }
    return read;
}

/**
 * A whole number as JSON writes one, digits alone, where it is one a number holds exactly: no more
 * than 2^53 − 1, where Rust reads up to 2^64 − 1.
 */
export function count(value: Value): number | undefined {
    if (!(value instanceof Written) || !/^[0-9]+$/.test(value.written)) {
        return undefined;
    }
    const read = Number(value.written);
    return Number.isSafeInteger(read) ? read : undefined;
}

/** A string. */
export function textOf(value: Value): string | undefined {
    return typeof value === 'string' ? value : undefined;
}

/** The text `node` is written as in `text`. */
export function raw(text: string, node: Node | undefined): string {
    return node === undefined ? 'null' : text.slice(node.start, node.end);
}

/**
 * `text`, written as a JSON string, quotes included: a quote, a backslash and a control character
 * escaped, as RFC 8259 asks, and everything else as it is.
 */
export function quoted(text: string): string {
    return `"${text.replace(/["\\\u0000-\u001f]/g, (character) => {
        switch (character) {
            case '"':
                return '\\"';
            case '\\':
                return '\\\\';
            case '\n':
                return '\\n';
            case '\r':
                return '\\r';
            case '\t':
                return '\\t';
            default:
                return `\\u00${character.charCodeAt(0).toString(16).padStart(2, '0')}`;
        }
    })}"`;
}

/** The UTF-8 byte of `text` its UTF-16 index `at` is. */
export function byteAt(text: string, at: number): number {
    return utf8(text.slice(0, at)).length;
}

/** Whether the code unit at `at` of `text` is a surrogate without its other half. */
function lone(text: string, at: number): boolean {
    const code = text.charCodeAt(at);
    if (code >= 0xd800 && code < 0xdc00) {
        const low = text.charCodeAt(at + 1);
        return !(low >= 0xdc00 && low < 0xe000);
    }
    if (code >= 0xdc00 && code < 0xe000) {
        const high = text.charCodeAt(at - 1);
        return !(high >= 0xd800 && high < 0xdc00);
    }
    return false;
}
