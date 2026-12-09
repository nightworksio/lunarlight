// A document that was read: its values, each where it is written.

import { utf8 } from '@nightworksio/lunarlight-bytes';

/** What a value is, with a collection as its items or its members. @internal */
export type Held =
    | { readonly kind: 'null' }
    | { readonly kind: 'bool'; readonly value: boolean }
    | { readonly kind: 'integer'; readonly value: bigint }
    | { readonly kind: 'float'; readonly value: number }
    | {
          readonly kind: 'string';
          readonly value: string;
          readonly style: Style;
          readonly anchored: boolean;
      }
    | { readonly kind: 'sequence'; readonly items: readonly Stored[] }
    | { readonly kind: 'mapping'; readonly members: readonly Member[] };

/** A member of a mapping: its key, where the key starts, and its value. @internal */
export interface Member {
    readonly name: string;
    readonly at: number;
    readonly value: Stored;
}

/**
 * A value as a document keeps it: where it starts, and what it is. A sequence or a mapping is
 * known as one when it starts, and what it holds when it ends. An alias is the very value its
 * anchor is on. @internal
 */
export interface Stored {
    readonly at: number;
    held: Held;
    /** The tag a scalar is written with, as written, where tags are taken. */
    tag?: string;
}

/**
 * How a text value is written, so that a program that shows it, or writes a new one in its place,
 * can say so: without quotes, between `'`, between `"`, as a block that keeps its line ends after
 * `|`, or as one that folds its lines after `>`.
 */
export type Style = 'plain' | 'single' | 'double' | 'literal' | 'folded';

/**
 * What a value is: `null`, a boolean, an integer as a `bigint`, a float as a `number`, text, a
 * {@link Sequence} or a {@link Mapping}.
 *
 * A scalar written without quotes is what the core schema of YAML 1.2 says it is; one written in
 * quotes or as a block is text. An integer is 64 bits, signed, which a `number` does not hold
 * exactly, so an integer and a float are told apart by their type: `1` is `1n`, and `1.0` is `1`.
 */
export type Value = null | boolean | bigint | number | string | Sequence | Mapping;

/** The kind of a value: `null`, `bool`, `integer`, `float`, `string`, `sequence` or `mapping`. */
export type Kind = Held['kind'];

/**
 * One YAML document, read.
 *
 * Its values are one list, in the order they start in the text, and a sequence or a mapping names
 * the ones it holds. An alias is no value of its own: where one is written, the sequence or
 * mapping holds the value the alias names, the same one its anchor is on. So a document takes the
 * memory its text does however its aliases multiply, and nothing makes a call for each level to
 * read it. What it holds is private: neither an inspector nor `JSON.stringify` shows it.
 */
export class Document {
    readonly #root: Stored;
    readonly #length: number;

    /** @internal */
    constructor(root: Stored, length: number) {
        this.#root = root;
        this.#length = length;
    }

    /** The document's own value. */
    root(): Node {
        return new Node(this.#root);
    }

    /**
     * How many values are written in the document. An alias writes none, and neither does a key.
     * No document that was read has none: one that says nothing is a null.
     */
    get length(): number {
        return this.#length;
    }
}

/** A value of a document, and where it starts. */
export class Node {
    readonly #stored: Stored;

    /** @internal */
    constructor(stored: Stored) {
        this.#stored = stored;
    }

    /** What the value is. */
    value(): Value {
        const held = this.#stored.held;
        switch (held.kind) {
            case 'null':
                return null;
            case 'sequence':
                return new Sequence(held.items);
            case 'mapping':
                return new Mapping(held.members);
            default:
                return held.value;
        }
    }

    /**
     * The tag the value is written with, as it is written: `!secret`, `!!str`,
     * `!<tag:example.com,2026:x>`. Only a scalar has one, and only where the options take tags;
     * such a scalar is text, whatever its tag says.
     */
    tag(): string | undefined {
        return this.#stored.tag;
    }

    /** How a text value is written: plainly, in quotes or as a block. Nothing for any other value. */
    style(): Style | undefined {
        const held = this.#stored.held;
        return held.kind === 'string' ? held.style : undefined;
    }

    /**
     * Where the value's own text starts in `text`, the text the document was read from, in bytes of
     * UTF-8: at its quote or its block mark, past its anchor, its tag and the white space and
     * comments that may stand between them and it. A text value written as nothing after its
     * properties, as `a: !secret` is with tags taken, is where a new one would be written, after
     * them. Any other value is at {@link Node.at}.
     *
     * The document keeps no text, so a reader that shows where a value is written, past what only
     * labels it, hands the text back.
     */
    textAt(text: string): number {
        const { at, held, tag } = this.#stored;
        if (held.kind !== 'string') {
            return at;
        }
        const bytes = utf8(text);
        if (held.style === 'plain' && held.value === '') {
            // Only its own properties: what follows a value written as nothing may be the next key's.
            return properties(bytes, at, (tag === undefined ? 0 : 1) + (held.anchored ? 1 : 0));
        }
        // What a text's properties start at is never white space or a comment.
        return blanks(bytes, properties(bytes, at, Infinity));
    }

    /** The kind of the value. */
    get kind(): Kind {
        return this.#stored.held.kind;
    }

    /**
     * Where the value starts, in bytes of UTF-8 from the start of the text: at its anchor where it
     * has one, at its quote or its block mark, and for a block collection where its first item or
     * key is marked. A value written as nothing at all is at the `:` it follows, or where the text
     * goes on after its `-`. A value an alias names is where its anchor is, wherever the alias is.
     */
    get at(): number {
        return this.#stored.at;
    }

    /** Whether the value is a null. */
    isNull(): boolean {
        return this.kind === 'null';
    }

    /** The boolean, where the value is one. */
    asBool(): boolean | undefined {
        const value = this.value();
        return typeof value === 'boolean' ? value : undefined;
    }

    /** The integer, where the value is one. A float is none, whatever it says: `1.0` is not `1`. */
    asInteger(): bigint | undefined {
        const value = this.value();
        return typeof value === 'bigint' ? value : undefined;
    }

    /** The float, where the value is one. An integer is none. */
    asFloat(): number | undefined {
        const value = this.value();
        return typeof value === 'number' ? value : undefined;
    }

    /**
     * The text, where the value is text. A number or a boolean is none: what should be text
     * whatever it says is written in quotes.
     */
    asString(): string | undefined {
        const value = this.value();
        return typeof value === 'string' ? value : undefined;
    }

    /** The value of the key `name`, where this is a mapping that has it. */
    get(name: string): Node | undefined {
        const value = this.value();
        return value instanceof Mapping ? value.get(name) : undefined;
    }

    /** The item at `index`, from 0, where this is a sequence that has it. */
    item(index: number): Node | undefined {
        const value = this.value();
        return value instanceof Sequence ? value.get(index) : undefined;
    }
}

/** The items of a sequence. */
export class Sequence {
    readonly #items: readonly Stored[];

    /** @internal */
    constructor(items: readonly Stored[]) {
        this.#items = items;
    }

    /** How many items it has. */
    get length(): number {
        return this.#items.length;
    }

    /** The item at `index`, from 0. */
    get(index: number): Node | undefined {
        const item = this.#items[index];
        return item === undefined ? undefined : new Node(item);
    }

    /** Every item, in the order they are written. */
    items(): Node[] {
        return this.#items.map((item) => new Node(item));
    }
}

/** The members of a mapping. */
export class Mapping {
    readonly #members: readonly Member[];

    /** @internal */
    constructor(members: readonly Member[]) {
        this.#members = members;
    }

    /** How many members it has. */
    get length(): number {
        return this.#members.length;
    }

    /**
     * The value of the key `name`. No mapping has a key twice, so there is one at most. It is found
     * by reading the keys in order: a caller that asks a large mapping for many keys walks
     * {@link Mapping.members} once instead.
     */
    get(name: string): Node | undefined {
        const member = this.#members.find((held) => held.name === name);
        return member === undefined ? undefined : new Node(member.value);
    }

    /** Every member, in the order they are written: its key and its value. */
    members(): [Key, Node][] {
        return this.#members.map((member) => [
            new Key(member.name, member.at),
            new Node(member.value),
        ]);
    }
}

/**
 * A key of a mapping.
 *
 * A key is text: what its scalar says, whether or not it is written in quotes. `1`, `true` and `~`
 * are the keys `"1"`, `"true"` and `"~"`, and a key written as nothing at all is the empty one. Two
 * keys are the same key when they say the same text.
 */
export class Key {
    readonly #name: string;
    /** Where the key starts, in bytes of UTF-8 from the start of the text. */
    readonly at: number;

    /** @internal */
    constructor(name: string, at: number) {
        this.#name = name;
        this.at = at;
    }

    /** What the key says. */
    name(): string {
        return this.#name;
    }
}

/** The white space and the line ends between properties, as bytes; nothing past the text is none. */
const BLANKS: readonly (number | undefined)[] = [0x20, 0x09, 0x0a, 0x0d];

/** What ends a tag or an anchor: white space, a line end, or a flow indicator. */
const ENDS: readonly (number | undefined)[] = [...BLANKS, 0x2c, 0x5b, 0x5d, 0x7b, 0x7d];

/**
 * Where the last of the properties that start at byte `at` of `bytes` ends, an anchor and a tag in
 * either order, white space and comments between them, up to `most` of them: `at` where there are
 * none. A tag is `!` and what follows up to a space, a line end or a flow indicator, or a verbatim
 * tag, `!<` up to its `>`.
 */
function properties(bytes: Uint8Array, at: number, most: number): number {
    let end = at;
    let start = at;
    for (let count = 0; count < most; count++) {
        const first = bytes[start];
        if (first !== 0x21 && first !== 0x26) {
            return end;
        }
        let past = start;
        if (first === 0x21 && bytes[start + 1] === 0x3c) {
            while (past < bytes.length && bytes[past] !== 0x3e) {
                past++;
            }
            past = Math.min(past + 1, bytes.length);
        } else {
            while (past < bytes.length && !ENDS.includes(bytes[past])) {
                past++;
            }
        }
        end = past;
        start = blanks(bytes, past);
    }
    return end;
}

/** Byte `at` of `bytes` moved past white space, line ends and comments. */
function blanks(bytes: Uint8Array, at: number): number {
    let next = at;
    for (;;) {
        while (BLANKS.includes(bytes[next])) {
            next++;
        }
        if (bytes[next] !== 0x23) {
            return next;
        }
        while (next < bytes.length && bytes[next] !== 0x0a && bytes[next] !== 0x0d) {
            next++;
        }
    }
}
