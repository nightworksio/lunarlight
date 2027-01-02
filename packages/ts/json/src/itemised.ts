// A list of many people's things, each item read by itself: one that cannot be read takes none of
// the others with it, as the Rust crate's `itemised` module reads it.
//
// A text is read as its outer part, in which each item of the list a reader is after is only named,
// and each item is read when it is asked for. An item ends where its brackets do, so one that is no
// JSON inside costs no other. The text is walked once for each step of the way to the list, and a
// call is made for each step alone, however deep it nests.

import { textOf, utf8, validUpTo } from '@nightworksio/lunarlight-shared';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Document, Node } from './document.ts';
import { JsonError, type Reason } from './error.ts';
import { Limits, parseObject, parseUnique } from './parse.ts';

const QUOTE = 0x22;
const BACKSLASH = 0x5c;
/** `[` and `{`. A byte past a text's end is neither. */
const OPENS: ReadonlySet<number | undefined> = new Set([0x5b, 0x7b]);
/** `]` and `}`, likewise. */
const CLOSES: ReadonlySet<number | undefined> = new Set([0x5d, 0x7d]);

/** Where a value is: its first byte, and past its last. */
type Span = readonly [number, number];

/**
 * One step of the way from a text's own value to the lists in it that are read item by item: the
 * member of a name, or every member, whatever its name, for `undefined`.
 */
export type Toward = string | undefined;

/** An item of an {@link Itemised}: an array or an object that is not read yet. */
export class Item {
    readonly #bytes: Uint8Array;
    readonly #depth: number;

    /** @internal */
    constructor(bytes: Uint8Array, depth: number) {
        this.#bytes = bytes;
        this.#depth = depth;
    }

    /** Its bytes, as they are written. */
    bytes(): Uint8Array {
        return this.#bytes;
    }

    /** How deep it may nest, for the text it is in to stay within its limits. */
    mostDepth(): number {
        return this.#depth;
    }

    /**
     * The item, read as {@link parseObject} reads a text of its own.
     *
     * @throws {JsonError} as {@link parseObject}, each place counted in the item's own bytes and the
     * depth in its own levels: to place it in the whole text would read that text again for every
     * item that is off
     */
    read(): Document {
        return parseObject(this.#bytes, new Limits(this.#bytes.length, this.#depth));
    }

    /** How long it is, and nothing of what it says. */
    toJSON(): { readonly bytes: number } {
        return { bytes: this.#bytes.length };
    }
}

inspectedAs(Item, 'Item', (one) => one.toJSON());

/**
 * A text whose lists are read item by item, made by {@link itemised}: its outer part, and each item.
 */
export class Itemised {
    readonly #outer: Document;
    readonly #items: readonly Item[];

    /** @internal */
    constructor(outer: Document, items: readonly Item[]) {
        this.#outer = outer;
        this.#items = items;
    }

    /**
     * The outer part, each item of its lists a value that {@link item} reads. Its spans count in its
     * own text.
     */
    outer(): Document {
        return this.#outer;
    }

    /**
     * The item that `node`, one of a list of the outer part, stands for, and nothing where it stands
     * for none, as it is a scalar.
     */
    item(node: Node): Item | undefined {
        const [named] = node.children;
        return node.kind === 'array' && named?.kind === 'number'
            ? this.#items[Number(named.said)]
            : undefined;
    }

    /** Every item, in the order they are written. */
    items(): readonly Item[] {
        return this.#items;
    }

    /** How many items it has, and nothing of what they say. */
    toJSON(): { readonly items: number } {
        return { items: this.#items.length };
    }
}

inspectedAs(Itemised, 'Itemised', (one) => one.toJSON());

/**
 * `bytes`, within `limits`, taken apart at the lists `way` leads to: the text's own value where it is
 * empty. It is the Rust crate's `Itemised::of`.
 *
 * A service hands over what many strangers wrote in one text, and bounds how long an item is and not
 * how deep it nests. Read as one document, a single item nested past the bound refuses the whole
 * text, and one stranger has stopped everybody's.
 *
 * What lies beside the way is let go of with no look at what it holds, and reads as `0` in the outer
 * part, but for a member of the text's own value that `beside` names, which is kept there as it is
 * written.
 *
 * @throws {JsonError} `too_large` for more bytes than the limits allow, before any is read, and as
 * {@link parseUnique} where the text is not JSON around its items or names a key twice, each place
 * counted in the whole text
 */
export function itemised(
    bytes: Uint8Array,
    limits: Limits = new Limits(),
    way: readonly Toward[] = [],
    beside?: readonly string[],
): Itemised {
    const most = limits.mostBytes();
    if (bytes.length > most) {
        throw new JsonError('too_large', bytes, most, most);
    }
    const depth = limits.mostDepth();
    const within = Math.max(depth - way.length - 1, 0);
    const outer = new Pieces(bytes);
    const items: Item[] = [];
    // Writes the value at `span`, one array or object, to the outer part.
    const take = (
        span: Span,
        steps: readonly Toward[],
        kept?: readonly (string | undefined)[],
    ): void => {
        const held = heldIn(bytes, span);
        const names = namesOf(bytes, span, held, depth);
        let [from] = span;
        for (const [place, one] of held.entries()) {
            outer.copy(from, one[0]);
            if (steps.length === 0) {
                outer.put(utf8(`[${String(items.length)}]`), one[0]);
                items.push(new Item(bytes.subarray(...one), within));
            } else if (steps[0] === undefined || steps[0] === names[place]) {
                take(one, steps.slice(1));
            } else if (kept?.includes(names[place]) === true) {
                outer.copy(...one);
            } else {
                // A number, which is no list and no object.
                outer.put(utf8('0'), one[0]);
            }
            [, from] = one;
        }
        outer.copy(from, span[1]);
    };
    take([0, bytes.length], way, beside);
    return new Itemised(outer.read(depth), items);
}

/** A text written of pieces of another, which knows where each was. */
class Pieces {
    readonly #source: Uint8Array;
    readonly #pieces: Uint8Array[] = [];
    /** Where each piece starts, in the text and in the source. */
    readonly #starts: [number, number][] = [];
    #length = 0;

    constructor(source: Uint8Array) {
        this.#source = source;
    }

    /** Writes the bytes of the source from `start` to `end`. */
    copy(start: number, end: number): void {
        this.put(this.#source.subarray(start, end), start);
    }

    /** Writes `bytes` for what starts at `start` of the source. */
    put(bytes: Uint8Array, start: number): void {
        this.#starts.push([this.#length, start]);
        this.#pieces.push(bytes);
        this.#length += bytes.length;
    }

    /** The text read, each key once and `depth` deep, what is wrong placed in the source. */
    read(depth: number): Document {
        const bytes = new Uint8Array(this.#length);
        for (const [place, piece] of this.#pieces.entries()) {
            bytes.set(piece, this.#starts[place]?.[0]);
        }
        const text = textOf(bytes);
        if (text === undefined) {
            throw this.#refused('unexpected', validUpTo(bytes), 0);
        }
        try {
            return parseUnique(text, new Limits(bytes.length, depth));
        } catch (error) {
            // Nothing else is thrown by a reader whose limits are whole numbers.
            const { kind, at } = error as JsonError;
            throw this.#refused(kind, at, depth);
        }
    }

    /** The refusal of `kind` at the byte `at` of the text. */
    #refused(kind: Reason, at: number, limit: number): JsonError {
        // The first piece starts at the text's start, so one always holds the place.
        const [start, from] = this.#starts.reduce(
            (before, next) => (next[0] <= at ? next : before),
            [0, 0],
        );
        return new JsonError(kind, this.#source, from + at - start, limit);
    }
}

/**
 * Where each array and object directly in the value at `span` of `source` stands. What is in them is
 * passed over by its brackets and its strings alone, so one that is no JSON inside still ends where
 * its brackets do.
 */
function heldIn(source: Uint8Array, [start, end]: Span): Span[] {
    const value = source.subarray(start, end);
    const held: Span[] = [];
    let open = 0;
    let from = 0;
    let at = 0;
    for (let byte = value[at]; byte !== undefined; byte = value[at]) {
        if (byte === QUOTE) {
            at = closing(value, at);
        } else if (OPENS.has(byte)) {
            if (open === 1) {
                from = at;
            }
            open += 1;
        } else if (CLOSES.has(byte)) {
            if (open === 2) {
                held.push([start + from, start + at + 1]);
            }
            open = Math.max(open - 1, 0);
        }
        at += 1;
    }
    return held;
}

/**
 * Where the string whose opening quote is at `start` of `value` closes: at its closing quote, or
 * past the last byte where none closes it.
 */
function closing(value: Uint8Array, start: number): number {
    let at = start + 1;
    for (let byte = value[at]; byte !== undefined && byte !== QUOTE; byte = value[at]) {
        at += byte === BACKSLASH ? 2 : 1;
    }
    return at;
}

/**
 * The name of each array and object directly in the value at `span` of `source`, which stand at
 * `held`: nothing, `''`, for an item of an array. They are read as JSON is, with each of those values
 * empty, so an escape in a name is read and a name written twice is refused. What does not close is
 * not at `held`, and is read as it is, `depth` deep.
 */
function namesOf(
    source: Uint8Array,
    [start, end]: Span,
    held: readonly Span[],
    depth: number,
): string[] {
    const outline = new Pieces(source);
    let from = start;
    for (const one of held) {
        outline.copy(from, one[0]);
        outline.put(utf8('[]'), one[0]);
        [, from] = one;
    }
    outline.copy(from, end);
    return outline
        .read(depth)
        .root()
        .children.filter(({ kind }) => kind === 'array')
        .map((child) => child.name());
}
