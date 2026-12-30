// A document that was read: its values, each where it is written.

import { utf8Length } from './input.ts';
import { own, properties } from './properties.ts';
import type { ScalarStyle } from './tokens.ts';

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
          /** Whether it has an anchor, which only text written as nothing but its tag says. */
          readonly anchored?: boolean;
          /** The UTF-16 code unit of the text it was read from that it starts at. */
          readonly unit: number;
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
export type Style = ScalarStyle;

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
export type Kind = 'null' | 'bool' | 'integer' | 'float' | 'string' | 'sequence' | 'mapping';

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
        const { at, held } = this.#stored;
        if (held.kind !== 'string') {
            return at;
        }
        // Only its own properties are passed: what follows a value written as nothing may be the
        // next key's. Such a value is text only by its tag, as a plain scalar of nothing reads as a
        // null, so it has one, and its anchor where it has one.
        const most = held.anchored === true ? 2 : 1;
        const end =
            held.style === 'plain' && held.value === ''
                ? properties(text, held.unit, most).end
                : own(text, held.unit);
        // Bytes are counted over what was passed alone, so a document's every value is found in
        // the time its text takes to read once.
        let crossed = 0;
        for (const c of text.slice(held.unit, end)) {
            crossed += utf8Length(c);
        }
        return at + crossed;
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

/**
 * Each mapping's members by name, built the first time one of its keys is asked for. It is held by
 * the members a document stores, not by a {@link Mapping}, which every {@link Node.value} makes
 * anew, so asking one mapping for many keys builds it once.
 */
const INDEX = new WeakMap<readonly Member[], ReadonlyMap<string, Member>>();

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
     * The value of the key `name`. No mapping has a key twice, so there is one at most. The first
     * key asked of a mapping builds an index of all of them, so the keys after it are found at once.
     */
    get(name: string): Node | undefined {
        const members = this.#members;
        const index = INDEX.get(members) ?? new Map(members.map((member) => [member.name, member]));
        INDEX.set(members, index);
        const member = index.get(name);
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
