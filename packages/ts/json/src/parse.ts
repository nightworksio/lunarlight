// The reader: a text, as the bytes of its UTF-8, read into a document as the Rust crate reads it.

import { Limits as BytesLimits, lossy, utf8 } from '@nightworksio/lunarlight-bytes';

import {
    Document,
    type Json,
    type Key,
    type Kind,
    ReadKey,
    ReadNode,
    unique,
} from './document.ts';
import type { Step } from './edit.ts';
import { JsonError, type Reason } from './error.ts';
import { Marks } from './marks.ts';
import type { Layout } from './style.ts';

/** The most bytes a text may be by default: a megabyte, as in Rust. */
export const BYTES: number = 1024 * 1024;

/** The most arrays and objects open at once by default: 128, as in Rust. */
export const DEPTH = 128;

/**
 * The most a text may be read at: how many bytes of its UTF-8, and how many arrays and objects
 * may be open at once. More than a document kept by hand or a service's answer needs, and little
 * enough that a hostile one costs nothing.
 *
 * `new Limits()` gives {@link BYTES} and {@link DEPTH}, and each method that sets a bound answers
 * new limits.
 */
export class Limits extends BytesLimits {
    /**
     * At most `bytes` bytes of UTF-8, at most `depth` arrays and objects open at once.
     *
     * @throws {RangeError} where either is not a whole number, or is negative
     */
    constructor(bytes: number = BYTES, depth: number = DEPTH) {
        super(bytes, depth);
    }
}

/** What an escape after a backslash stands for, but `\u`. */
const ESCAPES: Readonly<Record<number, string>> = {
    0x22: '"',
    0x5c: '\\',
    0x2f: '/',
    0x62: '\b',
    0x66: '\f',
    0x6e: '\n',
    0x72: '\r',
    0x74: '\t',
};

const WORDS: readonly (readonly [number, string, Kind, boolean | undefined])[] = [
    [0x74, 'true', 'bool', true],
    [0x66, 'false', 'bool', false],
    [0x6e, 'null', 'null', undefined],
];

/** What a scalar says: a string's text, a number as it is written, or a bool; nothing for the rest. */
type Said = string | boolean | undefined;

/** A value being read, before its span and its children are known. */
interface Slot {
    kind: Kind;
    span: [number, number];
    readonly path: readonly Step[];
    readonly key: Key | undefined;
    readonly said: Said;
    /** Where it is among the values, in the order they start. */
    readonly index: number;
    readonly children: Slot[];
    shadowed: boolean;
    /** Where the space before it, or before its key, begins: just after the `[`, `{` or `,` before it. */
    readonly gap: number;
}

const isDigit = (byte: number | undefined): boolean =>
    byte !== undefined && byte >= 0x30 && byte <= 0x39;

/**
 * `text` read as one JSON value, its spans counted in the bytes of its UTF-8. A byte order mark at
 * its start is passed over. It throws a {@link JsonError} where the text is longer or deeper than
 * `limits`, or is not JSON. What an edit adds where the text shows no layout of its own is laid out
 * as `layout` says.
 */
export function parse(text: string, limits: Limits = new Limits(), layout: Layout = {}): Document {
    const most = limits.mostBytes();
    // Each UTF-16 code unit is at least one byte, so a text of more units than the bound is refused
    // before it is encoded; only what reaches the bound is, and one unit past it, for the line the
    // error names: a `\r` just before the bound ends no line where a `\n` follows it.
    if (text.length > most) {
        throw new JsonError('too_large', utf8(text.slice(0, most + 1)), most, most);
    }
    const bytes = utf8(text);
    if (bytes.length > most) {
        throw new JsonError('too_large', bytes, most, most);
    }
    return new Reader(bytes, limits, layout).document();
}

/**
 * `text` read as {@link parse} reads it, and refused as `repeated` where an object in it has a key
 * twice, at the later key of the first such pair, in the order they are written. Of two members
 * with one key, some readers take the first and others the last, so a stranger's text that has
 * one says two things, and whoever reads it next may be told the other. It is the Rust crate's
 * `parse_unique`.
 */
export function parseUnique(
    text: string,
    limits: Limits = new Limits(),
    layout: Layout = {},
): Document {
    return unique(parse(text, limits, layout));
}

/**
 * What `text` says, read as one JSON value: {@link parse}, then {@link Document.value}, which
 * refuses a text with a key written twice as `repeated`.
 */
export function read(text: string, limits: Limits = new Limits()): Json {
    return parse(text, limits).value();
}

class Reader {
    #at = 0;
    readonly #bytes: Uint8Array;
    readonly #limits: Limits;
    readonly #layout: Layout;
    readonly #depth: number;
    #count = 0;
    readonly #repeats: [Slot, Slot, readonly [number, number], readonly [number, number]][] = [];
    /** What the strings show of how the document writes them. */
    readonly #marks = new Marks();

    constructor(bytes: Uint8Array, limits: Limits, layout: Layout) {
        this.#bytes = bytes;
        this.#limits = limits;
        this.#layout = layout;
        this.#depth = limits.mostDepth();
    }

    document(): Document {
        if (this.#bytes[0] === 0xef && this.#bytes[1] === 0xbb && this.#bytes[2] === 0xbf) {
            this.#at = 3;
        }
        const root = this.#value([], undefined, 0, this.#at);
        this.#space();
        if (this.#at < this.#bytes.length) {
            throw this.#wrong('trailing', this.#at);
        }
        for (const [earlier] of this.#repeats) {
            earlier.shadowed = true;
        }
        this.#repeats.sort((one, other) => one[1].index - other[1].index);
        const values: ReadNode[] = [];
        const frozen = freeze(root, values);
        return new Document(
            {
                bytes: this.#bytes,
                root: frozen,
                values,
                limits: this.#limits,
                layout: this.#layout,
                marks: this.#marks,
            },
            this.#repeats.map(([, , earlier, later]) => [earlier, later] as const),
        );
    }

    #wrong(reason: Reason, at: number, limit = 0): JsonError {
        return new JsonError(reason, this.#bytes, at, limit);
    }

    #byte(at = this.#at): number | undefined {
        return this.#bytes[at];
    }

    #space(): void {
        for (
            let byte = this.#byte();
            byte === 0x20 || byte === 0x09 || byte === 0x0a || byte === 0x0d;
        ) {
            this.#at++;
            byte = this.#byte();
        }
    }

    /** What is wrong with the byte here, which is not the one JSON wants. */
    #unexpected(): JsonError {
        return this.#wrong(this.#at < this.#bytes.length ? 'unexpected' : 'end', this.#at);
    }

    /**
     * The value here, at `path`, the value of `key` where it is a member's, inside `open` arrays
     * and objects, the space before it beginning at `gap`.
     */
    #value(path: readonly Step[], key: Key | undefined, open: number, gap: number): Slot {
        this.#space();
        const start = this.#at;
        const byte = this.#byte();
        if (byte === 0x7b || byte === 0x5b) {
            if (open >= this.#depth) {
                throw this.#wrong('too_deep', start, this.#depth);
            }
            const slot = this.#slot(
                byte === 0x7b ? 'object' : 'array',
                [start, path, key, gap],
                undefined,
            );
            this.#at++;
            if (byte === 0x7b) {
                this.#object(slot, path, open + 1);
            } else {
                this.#array(slot, path, open + 1);
            }
            slot.span[1] = this.#at;
            return slot;
        }
        let kind: Kind;
        let said: Said;
        if (byte === 0x22) {
            [kind, said] = ['string', this.#string()];
        } else if (byte === 0x2d || isDigit(byte)) {
            [kind, said] = ['number', this.#number()];
        } else {
            [kind, said] = this.#word(byte);
        }
        const slot = this.#slot(kind, [start, path, key, gap], said);
        slot.span[1] = this.#at;
        return slot;
    }

    /** A slot of `kind` saying `said`, from where it starts, its path, its key and its gap. */
    #slot(
        kind: Kind,
        [start, path, key, gap]: readonly [number, readonly Step[], Key | undefined, number],
        said: Said,
    ): Slot {
        return {
            kind,
            span: [start, start],
            path,
            key,
            said,
            index: this.#count++,
            children: [],
            shadowed: false,
            gap,
        };
    }

    /** The members of the object `slot`, whose brace is passed. */
    #object(slot: Slot, path: readonly Step[], open: number): void {
        const seen = new Map<string, [Slot, readonly [number, number]]>();
        const { children } = slot;
        for (let gap = this.#more(0x7d, true); gap !== undefined; gap = this.#more(0x7d, false)) {
            this.#space();
            if (this.#byte() !== 0x22) {
                throw this.#unexpected();
            }
            const start = this.#at;
            const name = this.#string();
            const key = new ReadKey(name, [start, this.#at]);
            this.#space();
            if (this.#byte() !== 0x3a) {
                throw this.#unexpected();
            }
            this.#at++;
            const child = this.#value([...path, name], key, open, gap);
            children.push(child);
            const earlier = seen.get(name);
            if (earlier !== undefined) {
                this.#repeats.push([earlier[0], child, earlier[1], key.span]);
            }
            seen.set(name, [child, key.span]);
        }
    }

    /** The items of the array `slot`, whose bracket is passed. */
    #array(slot: Slot, path: readonly Step[], open: number): void {
        const { children } = slot;
        for (let gap = this.#more(0x5d, true); gap !== undefined; gap = this.#more(0x5d, false)) {
            children.push(this.#value([...path, children.length], undefined, open, gap));
        }
    }

    /**
     * Where the space before the next member or item begins, after the comma it passes; or
     * nothing, after the bracket `close` it passes. Before the first, no comma is wanted, and its
     * space begins just after the bracket that opened.
     */
    #more(close: number, first: boolean): number | undefined {
        const opened = this.#at;
        this.#space();
        const byte = this.#byte();
        if (byte === close) {
            this.#at++;
            return undefined;
        }
        if (first) {
            return opened;
        }
        if (byte !== 0x2c) {
            throw this.#unexpected();
        }
        this.#at++;
        return this.#at;
    }

    /** `true`, `false` or `null`, which the byte `byte` here starts. */
    #word(byte: number | undefined): [Kind, boolean | undefined] {
        const word = WORDS.find(([first]) => first === byte);
        if (word === undefined) {
            throw this.#unexpected();
        }
        const [, written, kind, meant] = word;
        for (let offset = 0; offset < written.length; offset++) {
            if (this.#byte(this.#at + offset) !== written.codePointAt(offset)) {
                throw this.#wrong('unexpected', this.#at);
            }
        }
        this.#at += written.length;
        return [kind, meant];
    }

    /** The number here, as it is written: each part with a digit at least, and no digit after it. */
    #number(): string {
        const start = this.#at;
        let at = start + (this.#byte(start) === 0x2d ? 1 : 0);
        const digits = this.#digits(at);
        at += this.#byte(at) === 0x30 ? 1 : digits;
        let wrong = digits === 0;
        if (this.#byte(at) === 0x2e) {
            const fraction = this.#digits(at + 1);
            wrong ||= fraction === 0;
            at += 1 + fraction;
        }
        if (this.#byte(at) === 0x65 || this.#byte(at) === 0x45) {
            at += this.#byte(at + 1) === 0x2b || this.#byte(at + 1) === 0x2d ? 2 : 1;
            const exponent = this.#digits(at);
            wrong ||= exponent === 0;
            at += exponent;
        }
        if (wrong || isDigit(this.#byte(at))) {
            throw this.#wrong('number', start);
        }
        this.#at = at;
        return lossy(this.#bytes.subarray(start, at));
    }

    #digits(from: number): number {
        let at = from;
        while (isDigit(this.#byte(at))) {
            at++;
        }
        return at - from;
    }

    /** What the string whose quote is here says. */
    #string(): string {
        this.#at++;
        let said = '';
        let run = this.#at;
        for (;;) {
            const byte = this.#byte();
            if (byte === undefined) {
                throw this.#wrong('end', this.#bytes.length);
            }
            if (byte === 0x22 || byte === 0x5c) {
                said += lossy(this.#bytes.subarray(run, this.#at));
                if (byte === 0x22) {
                    this.#at++;
                    return said;
                }
                said += this.#escape();
                run = this.#at;
            } else if (byte < 0x20) {
                throw this.#wrong('control', this.#at);
            } else {
                this.#marks.raw(byte);
                this.#at++;
            }
        }
    }

    /** The character the escape here stands for. */
    #escape(): string {
        const start = this.#at;
        const kind = this.#byte(start + 1);
        if (kind === undefined) {
            throw this.#wrong('end', this.#bytes.length);
        }
        if (kind !== 0x75) {
            const plain = ESCAPES[kind];
            if (plain === undefined) {
                throw this.#wrong('escape', start);
            }
            if (kind === 0x2f) {
                this.#marks.escaped(kind, true);
            }
            this.#at += 2;
            return plain;
        }
        const high = this.#hex(start);
        if (high >= 0xdc00 && high < 0xe000) {
            throw this.#wrong('surrogate', start);
        }
        if (high < 0xd800 || high >= 0xdc00) {
            this.#at = start + 6;
            this.#marks.escaped(high, false);
            return String.fromCodePoint(high);
        }
        if (this.#byte(start + 6) !== 0x5c || this.#byte(start + 7) !== 0x75) {
            throw this.#wrong('surrogate', start);
        }
        const low = this.#hex(start + 6);
        if (low < 0xdc00 || low >= 0xe000) {
            throw this.#wrong('surrogate', start);
        }
        this.#at = start + 12;
        // Of the pair, the first half is as far past ASCII as the character.
        this.#marks.escaped(high, false);
        return String.fromCodePoint(high, low);
    }

    /** The four hexadecimal digits of the `\u` escape at `at`. */
    #hex(at: number): number {
        let code = 0;
        for (let offset = 2; offset < 6; offset++) {
            const byte = this.#byte(at + offset);
            if (byte === undefined) {
                throw this.#wrong('end', this.#bytes.length);
            }
            const digit = Number.parseInt(String.fromCodePoint(byte), 16);
            if (Number.isNaN(digit)) {
                throw this.#wrong('escape', at);
            }
            this.#marks.hex(byte);
            code = code * 16 + digit;
        }
        return code;
    }
}

/** The node `slot` is, its children first, each put in `values` at its place. */
function freeze(slot: Slot, values: ReadNode[]): ReadNode {
    const { children, index, ...rest } = slot;
    const node = new ReadNode({
        ...rest,
        children: children.map((child) => freeze(child, values)),
    });
    values[index] = node;
    return node;
}
