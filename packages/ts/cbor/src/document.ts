// One CBOR item read whole, in one walk over its bytes with a stack of its own, as the Rust crate
// reads it.

import { bytewise, textOf } from '@nightworksio/lunarlight-shared';

import { CborError } from './error.ts';
import { Limits } from './limits.ts';

/** What an item is. */
export type Shape = 'integer' | 'bytes' | 'text' | 'array' | 'map' | 'bool' | 'null';

/**
 * A CBOR integer: from −2⁶⁴ to 2⁶⁴ − 1, as major types 0 and 1 write them, which no number holds
 * whole. It is held as major type 1 holds it, a sign and a magnitude.
 */
export class Integer {
    readonly #negative: boolean;
    readonly #magnitude: bigint;

    /** @internal */
    constructor(negative: boolean, magnitude: bigint) {
        this.#negative = negative;
        this.#magnitude = magnitude;
    }

    /** Whether it is below zero. */
    isNegative(): boolean {
        return this.#negative;
    }

    /** The integer, which a bigint always holds. */
    toBigInt(): bigint {
        return this.#negative ? -1n - this.#magnitude : this.#magnitude;
    }

    /** The integer, where a number holds it exactly, as every label and algorithm of COSE is held. */
    toNumber(): number | undefined {
        const value = this.toBigInt();
        return value >= BigInt(Number.MIN_SAFE_INTEGER) && value <= BigInt(Number.MAX_SAFE_INTEGER)
            ? Number(value)
            : undefined;
    }

    /** The integer in decimal, with a `-` before one below zero. */
    toString(): string {
        return this.toBigInt().toString();
    }
}

/** One item as the walk reads it. */
interface Node {
    readonly shape: Shape;
    /** The integer, the bytes or the text it is, or the boolean. */
    readonly value: Integer | Uint8Array<ArrayBuffer> | string | boolean | null;
    /** How many items it holds, a key and its value two. */
    readonly count: number;
    /** The first byte of its head. */
    readonly start: number;
    /** The byte after its last. */
    end: number;
    /** The index of the node after it and all it holds. */
    next: number;
}

/** A node no read item is: what an index past the nodes would name, which no item is made with. */
const NOWHERE: Node = { shape: 'null', value: null, count: 0, start: 0, end: 0, next: 0 };

/** A map or an array the walk is inside of. */
interface Open {
    readonly node: Node;
    left: number;
    readonly map: boolean;
    keyNext: boolean;
    lastKey: Uint8Array | undefined;
}

/** One item of a `Document`: the outermost, or one a map or an array holds. */
export class Item {
    readonly #bytes: Uint8Array<ArrayBuffer>;
    readonly #nodes: readonly Node[];
    readonly #node: Node;
    readonly #index: number;

    /** @internal */
    constructor(bytes: Uint8Array<ArrayBuffer>, nodes: readonly Node[], index: number) {
        this.#bytes = bytes;
        this.#nodes = nodes;
        this.#index = index;
        this.#node = nodes.at(index) ?? NOWHERE;
    }

    /** What it is. */
    shape(): Shape {
        return this.#node.shape;
    }

    /** The bytes it is written in, head and all it holds, as they were handed over. */
    raw(): Uint8Array<ArrayBuffer> {
        return this.#bytes.slice(this.#node.start, this.#node.end);
    }

    /** The integer it is, where it is one. */
    integer(): Integer | undefined {
        const { value } = this.#node;
        return value instanceof Integer ? value : undefined;
    }

    /** The bytes of the byte string it is, where it is one. */
    bytes(): Uint8Array<ArrayBuffer> | undefined {
        const { value } = this.#node;
        return value instanceof Uint8Array ? value.slice() : undefined;
    }

    /** The text it is, where it is a text string. */
    text(): string | undefined {
        const { value } = this.#node;
        return typeof value === 'string' ? value : undefined;
    }

    /** The items of the array it is, in order, where it is one. */
    array(): Item[] | undefined {
        return this.#node.shape === 'array' ? this.#following() : undefined;
    }

    /** The entries of the map it is, where it is one. */
    map(): Entries | undefined {
        if (this.#node.shape !== 'map') {
            return undefined;
        }
        const pairs: (readonly [Item, Item])[] = [];
        let next = this.#index + 1;
        for (let left = this.#node.count; left > 0; left -= 2) {
            const key = new Item(this.#bytes, this.#nodes, next);
            const value = new Item(this.#bytes, this.#nodes, key.#node.next);
            pairs.push([key, value]);
            next = value.#node.next;
        }
        return new Entries(pairs);
    }

    /** The boolean it is, where it is `false` or `true`. */
    boolean(): boolean | undefined {
        const { value } = this.#node;
        return typeof value === 'boolean' ? value : undefined;
    }

    /** Whether it is `null`. */
    isNull(): boolean {
        return this.#node.shape === 'null';
    }

    /** The items after its head, each after all the one before holds. */
    #following(): Item[] {
        const items: Item[] = [];
        let next = this.#index + 1;
        for (let left = this.#node.count; left > 0; left--) {
            const item = new Item(this.#bytes, this.#nodes, next);
            items.push(item);
            next = item.#node.next;
        }
        return items;
    }
}

/**
 * The entries of a map, each key with its value, the keys in the order they are written in, which
 * is the order of their bytes. No key is written twice, so a key looked up has one value at most.
 */
export class Entries {
    readonly #pairs: readonly (readonly [Item, Item])[];

    /** @internal */
    constructor(pairs: readonly (readonly [Item, Item])[]) {
        this.#pairs = pairs;
    }

    /** Each key with its value, in order. */
    pairs(): readonly (readonly [Item, Item])[] {
        return this.#pairs;
    }

    /** How many keys the map has. */
    get size(): number {
        return this.#pairs.length;
    }

    /**
     * The value of the key that is the integer `key`, where the map has one. A number that is no
     * integer, `NaN` among them, is the key of nothing.
     */
    integer(key: number | bigint): Item | undefined {
        if (typeof key === 'number' && !Number.isInteger(key)) {
            return undefined;
        }
        const wanted = BigInt(key);
        return this.#pairs.find(([found]) => found.integer()?.toBigInt() === wanted)?.[1];
    }

    /** The value of the key that is the text `key`, where the map has one. */
    text(key: string): Item | undefined {
        return this.#pairs.find(([found]) => found.text() === key)?.[1];
    }
}

/** The head of one item: its major type, its additional information, its number, and its end. */
interface Head {
    readonly major: number;
    readonly info: number;
    readonly argument: bigint;
    readonly end: number;
}

/** One CBOR item, read in deterministic form within `Limits`. */
export class Document {
    readonly #bytes: Uint8Array<ArrayBuffer>;
    readonly #nodes: readonly Node[];
    readonly #length: number;

    private constructor(bytes: Uint8Array<ArrayBuffer>, nodes: readonly Node[], length: number) {
        this.#bytes = bytes;
        this.#nodes = nodes;
        this.#length = length;
    }

    /**
     * The one item `bytes` hold, with nothing after it.
     *
     * @throws {CborError} why the bytes are not one item in deterministic form within `limits`
     */
    static read(bytes: Uint8Array, limits: Limits = new Limits()): Document {
        const document = Document.readPrefix(bytes, limits);
        if (document.#length !== bytes.length) {
            throw new CborError('trailing', document.#length);
        }
        return document;
    }

    /**
     * The item `bytes` begin with, whatever follows it, which `length()` says where it begins.
     * `limits` bounds all of `bytes`, what follows the item among them.
     *
     * @throws {CborError} why the bytes do not begin with an item in deterministic form within `limits`
     */
    static readPrefix(given: Uint8Array, limits: Limits = new Limits()): Document {
        if (given.length > limits.mostBytes()) {
            throw new CborError('too_long', undefined, limits.mostBytes());
        }
        // A copy, so that what was read cannot change under the items that borrow from it.
        const bytes = Uint8Array.from(given);
        const nodes: Node[] = [];
        const open: Open[] = [];
        let at = 0;
        for (;;) {
            const head = readHead(bytes, at);
            check(head, at);
            if (nodes.length >= limits.mostItems()) {
                throw new CborError('items', at, limits.mostItems());
            }
            const node = shape(bytes, head, at, open.length, limits);
            const index = nodes.length;
            node.next = index + 1;
            nodes.push(node);
            const start = at;
            at = node.end;
            if (node.count > 0) {
                open.push({
                    node,
                    left: node.count,
                    map: node.shape === 'map',
                    keyNext: true,
                    lastKey: undefined,
                });
            } else if (closed(bytes, open, nodes.length, start, at)) {
                return new Document(bytes, nodes, at);
            }
        }
    }

    /** The outermost item. */
    root(): Item {
        return new Item(this.#bytes, this.#nodes, 0);
    }

    /** How many bytes the item is written in, from the first. */
    length(): number {
        return this.#length;
    }
}

/**
 * Closes each map and array that the whole item from `start` to `at` was the last item of, the
 * item after them the `next`-th: true where that closed the outermost, so the document is whole.
 */
function closed(
    bytes: Uint8Array<ArrayBuffer>,
    open: Open[],
    next: number,
    start: number,
    at: number,
): boolean {
    let from = start;
    for (let container = open.at(-1); container !== undefined; container = open.at(-1)) {
        if (container.map) {
            if (container.keyNext) {
                const key = bytes.subarray(from, at);
                keyed(container.lastKey, key, from);
                container.lastKey = key;
            }
            container.keyNext = !container.keyNext;
        }
        container.left--;
        if (container.left > 0) {
            return false;
        }
        open.pop();
        const finished = container.node;
        finished.end = at;
        finished.next = next;
        from = finished.start;
    }
    return true;
}

/** The bytes each additional information from 24 to 27 writes its number in. */
const WIDTHS: Readonly<Record<number, number>> = { 24: 1, 25: 2, 26: 4, 27: 8 };

/** The head that begins at the byte `at`. */
function readHead(bytes: Uint8Array<ArrayBuffer>, at: number): Head {
    const first = bytes[at];
    if (first === undefined) {
        throw new CborError('truncated', at);
    }
    const info = first & 0x1f;
    if (info >= 28) {
        throw new CborError(info === 31 ? 'indefinite' : 'reserved', at);
    }
    const width = WIDTHS[info] ?? 0;
    const end = at + 1 + width;
    if (end > bytes.length) {
        throw new CborError('truncated', at);
    }
    let argument = BigInt(info);
    if (width > 0) {
        argument = 0n;
        for (const byte of bytes.subarray(at + 1, end)) {
            argument = (argument << 8n) | BigInt(byte);
        }
    }
    return { major: first >> 5, info, argument, end };
}

/** The fewest each width of number holds: what the narrower cannot. */
const FEWEST: Readonly<Record<number, bigint>> = {
    24: 24n,
    25: 0x100n,
    26: 0x1_00_00n,
    27: 0x1_00_00_00_00n,
};

/** Whether the head at the byte `at` is one this reader reads. */
function check({ major, info, argument }: Head, at: number): void {
    if (major === 7) {
        if (info >= 20 && info <= 22) {
            return;
        }
        throw new CborError(info >= 25 ? 'float' : 'simple', at);
    }
    if (argument < (FEWEST[info] ?? 0n)) {
        throw new CborError('not_minimal', at);
    }
    if (major === 6) {
        throw new CborError('tag', at);
    }
}

/**
 * What the item whose head is `head`, at the byte `at`, holds, inside `depth` maps and arrays: its
 * end is the byte after it, or after its head for a map or an array.
 */
function shape(
    bytes: Uint8Array<ArrayBuffer>,
    head: Head,
    at: number,
    depth: number,
    limits: Limits,
): Node {
    const { major, info, argument, end } = head;
    // Every item takes a byte at least, so no item holds more than the bytes after its head.
    const left = BigInt(bytes.length - end);
    const made = (shaped: Shape, value: Node['value'], count: number, after = end): Node => ({
        shape: shaped,
        value,
        count,
        start: at,
        end: after,
        next: 0,
    });
    switch (major) {
        case 0:
        case 1:
            return made('integer', new Integer(major === 1, argument), 0);
        case 2:
        case 3: {
            if (argument > left) {
                throw new CborError('truncated', at);
            }
            const content = bytes.slice(end, end + Number(argument));
            const after = end + content.length;
            return major === 2
                ? made('bytes', content, 0, after)
                : made('text', textAt(content, at), 0, after);
        }
        case 4:
        case 5: {
            if (depth >= limits.mostDepth()) {
                throw new CborError('depth', at, limits.mostDepth());
            }
            const count = major === 5 ? 2n * argument : argument;
            if (count > left) {
                throw new CborError('truncated', at);
            }
            return made(major === 5 ? 'map' : 'array', null, Number(count));
        }
        default:
            // `check` lets through only false, true and null of major type 7, and refuses every tag.
            return info === 22 ? made('null', null, 0) : made('bool', info === 21, 0);
    }
}

/** `content`, the bytes of the text string whose head is at the byte `at`, as text. */
function textAt(content: Uint8Array, at: number): string {
    const text = textOf(content);
    if (text === undefined) {
        throw new CborError('utf8', at);
    }
    return text;
}

/** Whether `key`, written at the byte `at`, may follow `last`: only where its bytes come after. */
function keyed(last: Uint8Array | undefined, key: Uint8Array, at: number): void {
    if (last === undefined) {
        return;
    }
    const order = bytewise(last, key);
    if (order < 0) {
        return;
    }
    throw new CborError(order === 0 ? 'duplicate_key' : 'unsorted', at);
}
