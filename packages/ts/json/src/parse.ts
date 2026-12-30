// The reader: a text, as the bytes of its UTF-8, read into a document as the Rust crate reads it.

import {
    Limits as BytesLimits,
    first,
    isDigit,
    longerThan,
    lossy,
    textOf,
    utf8,
    validUpTo,
} from '@nightworksio/lunarlight-shared';

import {
    Document,
    type Json,
    type Key,
    type Kind,
    type Node,
    ReadKey,
    ReadNode,
    unique,
} from './document.ts';
import type { Step } from './edit.ts';
import { JsonError, type Reason } from './error.ts';
import { Marks } from './marks.ts';
import { step } from './new.ts';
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

/** Where a value stands: its step from the value it is in, its key, and where its space begins. */
interface Place {
    readonly step: Step | undefined;
    readonly key: Key | undefined;
    readonly gap: number;
}

/**
 * An array or an object being read: its slot, and for an object the key of each member read so
 * far, with the member and the key's span.
 */
interface Open {
    readonly slot: Slot;
    readonly seen: Seen | undefined;
}

/** The members of an object read so far, by their keys: the last with each, and its key's span. */
type Seen = Map<string, readonly [Slot, readonly [number, number]]>;

/** A value being read, before its span and its children are known. */
interface Slot {
    kind: Kind;
    span: [number, number];
    /** Its key's name, or its index in its array; nothing for the document's own value. */
    readonly step: Step | undefined;
    readonly key: Key | undefined;
    readonly said: Said;
    /** Where it is among the values, in the order they start. */
    readonly index: number;
    readonly children: Slot[];
    shadowed: boolean;
    /** Where the space before it, or before its key, begins: just after the `[`, `{` or `,` before it. */
    readonly gap: number;
}

/**
 * `text` read as one JSON value, its spans counted in the bytes of its UTF-8. A byte order mark at
 * its start is passed over. It throws a {@link JsonError} where the text is longer or deeper than
 * `limits`, or is not JSON. What an edit adds where the text shows no layout of its own is laid out
 * as `layout` says, and a layout whose indent is wider than `MOST_INDENT` spaces is refused as
 * `too_wide` before the text is read.
 */
export function parse(text: string, limits: Limits = new Limits(), layout: Layout = {}): Document {
    // A layout past what an indent may be is refused before the text is read, as the Rust crate
    // refuses it before it has options to read with.
    if (layout.indent !== undefined) {
        step(layout.indent);
    }
    const most = limits.mostBytes();
    // A text past the bound is not encoded whole. Each character is at least one byte, so the byte
    // at the bound is within one character more than the bound counts bytes, and that character is
    // for the line the error names, as a `\r` just before the bound ends no line where a `\n`
    // follows it.
    if (longerThan(text, most)) {
        throw new JsonError('too_large', utf8(first(text, most + 1)), most, most);
    }
    return new Reader(utf8(text), limits, layout).document();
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
 * `bytes` read as one JSON object, as {@link parseUnique} reads a text: its bytes as UTF-8, each key
 * once and an object at the root, in one call. What a stranger sends, an answer, a delivery or a
 * record, is read for its members by name, so this is the one step every reader of one takes,
 * within the size and the depth of its own limits: a value that is no object names no member, and
 * a key written twice names two. It is the Rust crate's `parse_object`.
 *
 * It throws a {@link JsonError} of `too_large` for more bytes than `limits` allow, before any is
 * read, as {@link parse} refuses a text; `unexpected` at the first byte that is no part of a UTF-8
 * character, as JSON is written in UTF-8; as {@link parseUnique} for the text; and `not_an_object`
 * at the value, where it is no object.
 */
export function parseObject(
    bytes: Uint8Array,
    limits: Limits = new Limits(),
    layout: Layout = {},
): Document {
    const most = limits.mostBytes();
    if (bytes.length > most) {
        throw new JsonError('too_large', bytes, most, most);
    }
    const text = textOf(bytes);
    if (text === undefined) {
        throw new JsonError('unexpected', bytes, validUpTo(bytes));
    }
    const document = parseUnique(text, limits, layout);
    const root = document.root();
    if (root.kind !== 'object') {
        throw new JsonError('not_an_object', bytes, root.span[0]);
    }
    return document;
}

/** Why a text is no frame, as {@link parseFrame} tells its reader. */
export type FrameRefusal = 'too_large' | 'too_deep' | 'repeated' | 'unreadable' | 'not_an_object';

/**
 * `text` read as one JSON object of at most `mostBytes` bytes, nested `mostDepth` deep, no member
 * of which, at any depth, is named twice: what arrives over a connection a message at a time, a
 * frame. It is the Rust crate's `parse_frame`, and answers the object.
 *
 * What is wrong with a frame is one of its reader's own reasons, so it throws what `refused` makes
 * of why and of the byte the text is wrong at: `too_large`, `too_deep` and `repeated` where
 * {@link parseUnique} says so, `unreadable` for any other text that is no JSON, and
 * `not_an_object`, at the start, for JSON that is no object.
 */
export function parseFrame(
    text: string,
    mostBytes: number,
    mostDepth: number,
    refused: (why: FrameRefusal, at: number) => Error,
): Node {
    let root: Node;
    try {
        root = parseUnique(text, new Limits().bytes(mostBytes).depth(mostDepth)).root();
    } catch (error) {
        // A bound that is no whole number is the caller's fault, not the text's.
        if (!(error instanceof JsonError)) {
            throw error;
        }
        const { kind, at } = error;
        const named = kind === 'too_large' || kind === 'too_deep' || kind === 'repeated';
        throw refused(named ? kind : 'unreadable', at);
    }
    if (root.kind !== 'object') {
        throw refused('not_an_object', 0);
    }
    return root;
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
        const root = this.#tree();
        this.#space();
        if (this.#at < this.#bytes.length) {
            throw this.#wrong('trailing', this.#at);
        }
        // A repeat is found as its later key is read, so they are in the order those are written.
        for (const [earlier] of this.#repeats) {
            earlier.shadowed = true;
        }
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
     * The value here and every value within it. The arrays and objects open are kept in a list, the
     * innermost last, rather than as a call for each level: a caller's limits may let a text be
     * deeper than the stack is.
     */
    #tree(): Slot {
        const open: Open[] = [];
        const root = this.#begin({ step: undefined, key: undefined, gap: this.#at }, open);
        for (let inner = open.at(-1); inner !== undefined; inner = open.at(-1)) {
            const { slot, seen } = inner;
            const { children } = slot;
            const gap = this.#more(seen === undefined ? 0x5d : 0x7d, children.length === 0);
            if (gap === undefined) {
                slot.span[1] = this.#at;
                open.pop();
            } else if (seen === undefined) {
                children.push(this.#begin({ step: children.length, key: undefined, gap }, open));
            } else {
                const key = this.#key();
                const child = this.#begin({ step: key.name, key, gap }, open);
                children.push(child);
                const earlier = seen.get(key.name);
                if (earlier !== undefined) {
                    this.#repeats.push([earlier[0], child, earlier[1], key.span]);
                }
                seen.set(key.name, [child, key.span]);
            }
        }
        return root;
    }

    /**
     * The value here, standing at `place`, inside the arrays and objects of `open`. A scalar is
     * read whole; an array or an object is read to just past its bracket, and put on `open` for
     * its values to be read.
     */
    #begin(place: Place, open: Open[]): Slot {
        this.#space();
        const start = this.#at;
        const byte = this.#byte();
        if (byte === 0x7b || byte === 0x5b) {
            if (open.length >= this.#depth) {
                throw this.#wrong('too_deep', start, this.#depth);
            }
            const object = byte === 0x7b;
            const slot = this.#slot(object ? 'object' : 'array', start, place, undefined);
            const seen: Seen | undefined = object ? new Map() : undefined;
            this.#at++;
            open.push({ slot, seen });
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
        const slot = this.#slot(kind, start, place, said);
        slot.span[1] = this.#at;
        return slot;
    }

    /** A slot of `kind` saying `said`, from `start`, standing at `place`. */
    #slot(kind: Kind, start: number, { step, key, gap }: Place, said: Said): Slot {
        return {
            kind,
            span: [start, start],
            step,
            key,
            said,
            index: this.#count++,
            children: [],
            shadowed: false,
            gap,
        };
    }

    /** The key of the member here, and the colon after it, passed. */
    #key(): ReadKey {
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
        return key;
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
        if (high < 0xd800 || high >= 0xe000) {
            this.#at = start + 6;
            this.#marks.escaped(high, false);
            return String.fromCodePoint(high);
        }
        // A second half with no first before it.
        if (high >= 0xdc00) {
            throw this.#wrong('surrogate', start);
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

/**
 * The node `slot` is, and each value within it, each put in `values` at its place. A node is made
 * before its children, which keep it as the value they are in, from a list of what is left rather
 * than a call for each level.
 */
function freeze(slot: Slot, values: ReadNode[]): ReadNode {
    const made = (one: Slot, parent: ReadNode | undefined): [ReadNode, ReadNode[]] => {
        const children: ReadNode[] = [];
        const node = new ReadNode({
            kind: one.kind,
            span: one.span,
            key: one.key,
            said: one.said,
            shadowed: one.shadowed,
            gap: one.gap,
            step: one.step,
            children,
            parent,
        });
        values[one.index] = node;
        return [node, children];
    };
    const [root, children] = made(slot, undefined);
    const left: (readonly [Slot, ReadNode, ReadNode[]])[] = [[slot, root, children]];
    for (let next = left.pop(); next !== undefined; next = left.pop()) {
        const [one, node, into] = next;
        for (const child of one.children) {
            const [frozen, within] = made(child, node);
            into.push(frozen);
            left.push([child, frozen, within]);
        }
    }
    return root;
}
