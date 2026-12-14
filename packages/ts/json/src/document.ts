// A text read as JSON: each of its values, where it stands, and each key an object has twice.

import { inspectedAs } from '@nightworksio/lunarlight-secret';
import { readDecimalDuration, type TimeUnit } from '@nightworksio/lunarlight-units';

import { Planner, type Step } from './edit.ts';
import type { Edits } from './edits.ts';
import { JsonError } from './error.ts';
import type { Marks } from './marks.ts';
import type { NewValue } from './new.ts';
import type { Limits } from './parse.ts';
import { type Layout, Style } from './style.ts';

/**
 * A number, as it is written: `3600`, `3.5` and `1e3` say different things to a reader that wants
 * a whole number, and a double would lose the difference.
 */
export class JsonNumber {
    readonly written: string;

    constructor(written: string) {
        this.written = written;
    }

    /** Nothing: what it is is its class, and what it says is not shown. */
    toJSON(): object {
        return {};
    }
}

inspectedAs(JsonNumber, 'JsonNumber', (one) => one.toJSON());

/** An object's members, in the order they are written, each key once. */
export class JsonObject {
    readonly #members: ReadonlyMap<string, Json>;

    constructor(members: ReadonlyMap<string, Json>) {
        this.#members = members;
    }

    /**
     * The value of the member `name`, where it has one that is not `null`: a writer that writes
     * `null` means it has no value to give.
     */
    member(name: string): Json | undefined {
        return this.#members.get(name) ?? undefined;
    }

    /** Whether it has the member `name`, `null` or not. */
    has(name: string): boolean {
        return this.#members.has(name);
    }

    /** Each member, its key and its value, in the order they are written. */
    members(): [string, Json][] {
        return [...this.#members];
    }

    /** How many members it has, and not what they say. */
    toJSON(): { readonly members: number } {
        return { members: this.#members.size };
    }
}

inspectedAs(JsonObject, 'JsonObject', (one) => one.toJSON());

/** What a text says: `null`, a bool, a string, a number as it is written, a list or an object. */
export type Json = null | boolean | string | JsonNumber | readonly Json[] | JsonObject;

/** What kind of value a {@link Node} is. */
export type Kind = 'null' | 'bool' | 'number' | 'string' | 'array' | 'object';

/** The key of a member: what it says, and the bytes it stands at, its quotes included. */
export interface Key {
    readonly name: string;
    readonly span: readonly [number, number];
}

/** A key as the reader gives it, whose JSON and inspection say where it is and not what it says. */
export class ReadKey implements Key {
    readonly name: string;
    readonly span: readonly [number, number];

    /** @internal */
    constructor(name: string, span: readonly [number, number]) {
        this.name = name;
        this.span = span;
    }

    /** Where it is written: an object may be keyed by a token. */
    toJSON(): { readonly span: readonly [number, number] } {
        return { span: this.span };
    }
}

inspectedAs(ReadKey, 'Key', (one) => one.toJSON());

/**
 * A value of a document, and where it stands: its kind, the bytes of its UTF-8 from its first to
 * past its last, the path to it, the key of the member it is the value of, and, for a scalar, what
 * it says: a string's text, a number as it is written, or a bool.
 */
export interface Node {
    readonly kind: Kind;
    readonly span: readonly [number, number];
    readonly path: readonly (string | number)[];
    readonly key: Key | undefined;
    readonly said: string | boolean | undefined;
    /** Its items, or its members' values, in order. */
    readonly children: readonly Node[];
    /** Whether a later member of its object has the same key, and hides it. */
    readonly shadowed: boolean;
    /**
     * What its key says, where it is the value of a member of an object, and nothing for an item
     * of an array or the document's own value: the name a member is looked up by.
     */
    name(): string;
    /**
     * The span of time a number counts in `unit`, as a service names a wait in a body: Discord's
     * `retry_after` in seconds, `1.5`, Matrix's `retry_after_ms` in milliseconds, `2500.5` or
     * `1e3`. It is in nanoseconds, a bigint, as a double would round it, and is read as `units`
     * reads a number of a unit in decimal, as it is written, a part of a nanosecond taken as a
     * whole one, as the Rust crate's `Node::duration` reads it. Nothing for any other value, a
     * number below nothing, or one longer than the Rust crate's `Duration` holds.
     */
    nanoseconds(unit: TimeUnit): bigint | undefined;
}

/**
 * A value as the reader gives it, whose JSON and inspection say its kind and where it is, and not
 * what it says: a string of a token response is the token.
 */
export class ReadNode implements Node {
    readonly kind: Kind;
    readonly span: readonly [number, number];
    readonly path: readonly (string | number)[];
    readonly key: Key | undefined;
    readonly said: string | boolean | undefined;
    readonly children: readonly ReadNode[];
    readonly shadowed: boolean;
    /**
     * Where the space before it, or before its key, begins: just after the `[`, `{` or `,` before
     * it, and for the document's own value after a byte order mark.
     *
     * @internal
     */
    readonly gap: number;

    /** @internal */
    constructor(
        node: Omit<Node, 'name' | 'nanoseconds' | 'children'> & {
            readonly children: readonly ReadNode[];
            readonly gap: number;
        },
    ) {
        this.kind = node.kind;
        this.span = node.span;
        this.path = node.path;
        this.key = node.key;
        this.said = node.said;
        this.children = node.children;
        this.shadowed = node.shadowed;
        this.gap = node.gap;
    }

    /**
     * Where its member or element starts: at its key, where it has one.
     *
     * @internal
     */
    start(): number {
        return this.key?.span[0] ?? this.span[0];
    }

    name(): string {
        return this.key?.name ?? '';
    }

    nanoseconds(unit: TimeUnit): bigint | undefined {
        return this.kind === 'number' && typeof this.said === 'string'
            ? readDecimalDuration(this.said, unit)
            : undefined;
    }

    /** Its kind and its span. */
    toJSON(): { readonly kind: Kind; readonly span: readonly [number, number] } {
        return { kind: this.kind, span: this.span };
    }
}

inspectedAs(ReadNode, 'Node', (one) => one.toJSON());

/**
 * What a document was read from and with: its bytes, its own value, the limits it was read within,
 * the layout of what is added where it shows none, and how it writes its strings, which an edit
 * planned on it reads.
 */
export interface Source {
    readonly bytes: Uint8Array;
    readonly root: ReadNode;
    /** Every value, in the order it starts in the text. */
    readonly values: readonly ReadNode[];
    readonly limits: Limits;
    readonly layout: Layout;
    readonly marks: Marks;
}

/** A text read as JSON. */
export class Document {
    /** Every value, in the order it starts in the text, the root first. */
    readonly values: readonly Node[];
    /** Each key an earlier member of its object has, as the spans of the earlier key and its own. */
    readonly duplicates: readonly (readonly [
        readonly [number, number],
        readonly [number, number],
    ])[];
    /** @internal */
    readonly source: Source;
    #planner: Planner | undefined;

    /** @internal */
    constructor(
        source: Source,
        duplicates: readonly (readonly [readonly [number, number], readonly [number, number]])[],
    ) {
        this.source = source;
        this.values = source.values;
        this.duplicates = duplicates;
    }

    /** The value the text is. */
    root(): Node {
        return this.source.root;
    }

    /**
     * Replaces the value `path` names with `value`, written as this document writes one. A string
     * stays between its own quotes. A value that already says what `value` says, however it is
     * written, is left as it is: `"b"` set to `b` changes nothing.
     *
     * @throws {JsonError} `no_path` or `mismatch` where the path leads nowhere, `spelling` for a
     * number JSON does not spell so or a raw value that is not one JSON value, and `too_large` or
     * `too_deep` where the text would pass the document's limits
     */
    set(path: readonly Step[], value: NewValue): Edits {
        return this.#plan().set(path, value);
    }

    /**
     * Sets the value `path` names, as {@link set} does, and adds the keys on the way that are
     * missing, each as an object within the one before, in the place {@link insert} chooses.
     *
     * @throws {JsonError} as {@link set}; an index that is missing is `no_path`: no element is
     * added to an array
     */
    put(path: readonly Step[], value: NewValue): Edits {
        return this.#plan().put(path, value);
    }

    /**
     * Adds a member of `key` and `value` to the object `path` names, in the object's own layout:
     * on a line of its own where its members are, with their indentation and the space they have
     * around their commas. Where the object has more than one member and their keys are in order,
     * the member goes where its key belongs in that order, and otherwise last.
     *
     * @throws {JsonError} `no_path` or `mismatch` where the path leads to no object, `key_exists`
     * where the object has the key, and as {@link set} for the value
     */
    insert(path: readonly Step[], key: string, value: NewValue): Edits {
        return this.#plan().insert(path, key, value);
    }

    /**
     * Adds a member as {@link insert} does, at `index` among the object's members: 0 for the
     * first, and the number of members for after the last.
     *
     * @throws {JsonError} as {@link insert}, and `no_path` where `index` is past the last member
     * @throws {RangeError} where `index` is not a whole number, or is negative
     */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): Edits {
        return this.#plan().insertAt(path, index, key, value);
    }

    /**
     * Takes out the member or element `path` names, with one comma and the space between it and
     * its neighbour. Every member of its object with the same key goes too, so that no value it hid
     * comes back.
     *
     * @throws {JsonError} `no_path` or `mismatch` where the path leads nowhere, and `no_path` for
     * the empty path: the document's own value is no member or element
     */
    remove(path: readonly Step[]): Edits {
        return this.#plan().remove(path);
    }

    /**
     * Gives the member `path` names the key `key`, written as this document writes one, between
     * the key's own quotes.
     *
     * @throws {JsonError} `no_path` or `mismatch` where the path leads to no member, `key_exists`
     * where another member of the object has `key`, and `duplicate_key` where another has the key
     * it has: that one's value would be read in its place
     */
    rename(path: readonly Step[], key: string): Edits {
        return this.#plan().rename(path, key);
    }

    /** What its edits are planned with, its style read once. */
    #plan(): Planner {
        this.#planner ??= new Planner(this.source, Style.of(this.source, this.source.layout));
        return this.#planner;
    }

    /**
     * What the text says. It throws `repeated` where an object has a key twice: some readers take
     * the first and others the last, so the text says two things.
     */
    value(): Json {
        return valueOf(unique(this).root());
    }

    /** How long the text is and how many values it has, and not what they say. */
    toJSON(): { readonly bytes: number; readonly values: number } {
        return { bytes: this.source.bytes.length, values: this.values.length };
    }
}

inspectedAs(Document, 'Document', (one) => one.toJSON());

/** What `node` says, a key written twice holding the later value. */
export function valueOf(node: Node): Json {
    switch (node.kind) {
        case 'array':
            return node.children.map(valueOf);
        case 'object':
            return new JsonObject(
                new Map(node.children.map((member) => [member.name(), valueOf(member)])),
            );
        case 'number':
            return new JsonNumber(node.said as string);
        default:
            return node.said ?? null;
    }
}

/**
 * `document`, where no object in it has a key twice, and otherwise refused as `repeated` at the
 * later key of the first such pair, in the order they are written.
 */
export function unique(document: Document): Document {
    const [first] = document.duplicates;
    if (first !== undefined) {
        throw new JsonError('repeated', document.source.bytes, first[1][0]);
    }
    return document;
}
