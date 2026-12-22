import { type TimeUnit } from '../../units/src/index.ts';
import { type Integers } from './canonical.ts';
import { type Step } from './edit.ts';
import type { Edits } from './edits.ts';
import type { Marks } from './marks.ts';
import type { NewValue } from './new.ts';
import type { Limits } from './parse.ts';
import type { Layout } from './style.ts';
/**
 * A number, as it is written: `3600`, `3.5` and `1e3` say different things to a reader that wants
 * a whole number, and a double would lose the difference.
 */
export declare class JsonNumber {
    readonly written: string;
    constructor(written: string);
    /** Nothing: what it is is its class, and what it says is not shown. */
    toJSON(): object;
}
/** An object's members, in the order they are written, each key once. */
export declare class JsonObject {
    #private;
    constructor(members: ReadonlyMap<string, Json>);
    /**
     * The value of the member `name`, where it has one that is not `null`: a writer that writes
     * `null` means it has no value to give.
     */
    member(name: string): Json | undefined;
    /** Whether it has the member `name`, `null` or not. */
    has(name: string): boolean;
    /** Each member, its key and its value, in the order they are written. */
    members(): [string, Json][];
    /** How many members it has, and not what they say. */
    toJSON(): {
        readonly members: number;
    };
}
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
export declare class ReadKey implements Key {
    readonly name: string;
    readonly span: readonly [number, number];
    /** @internal */
    constructor(name: string, span: readonly [number, number]);
    /** Where it is written: an object may be keyed by a token. */
    toJSON(): {
        readonly span: readonly [number, number];
    };
}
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
 *
 * It keeps the array or object it is in and its own step from there, and its path is walked up
 * from them when it is asked for, as the Rust crate's `Node::path` is: a value that kept a copy of
 * its whole path would make the memory of a document grow with its depth times its values.
 */
export declare class ReadNode implements Node {
    readonly kind: Kind;
    readonly span: readonly [number, number];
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
    /**
     * The array or object it is in, and nothing for the document's own value.
     *
     * @internal
     */
    readonly parent: ReadNode | undefined;
    /**
     * Its key's name, or its index among its array's items, and nothing for the document's own
     * value.
     *
     * @internal
     */
    readonly step: string | number | undefined;
    /** @internal */
    constructor(node: Omit<Node, 'name' | 'nanoseconds' | 'children' | 'path'> & {
        readonly children: readonly ReadNode[];
        readonly gap: number;
        readonly parent: ReadNode | undefined;
        readonly step: string | number | undefined;
    });
    get path(): readonly (string | number)[];
    /**
     * Where its member or element starts: at its key, where it has one.
     *
     * @internal
     */
    start(): number;
    name(): string;
    nanoseconds(unit: TimeUnit): bigint | undefined;
    /** Its kind and its span. */
    toJSON(): {
        readonly kind: Kind;
        readonly span: readonly [number, number];
    };
}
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
export declare class Document {
    #private;
    /** Every value, in the order it starts in the text, the root first. */
    readonly values: readonly Node[];
    /** Each key an earlier member of its object has, as the spans of the earlier key and its own. */
    readonly duplicates: readonly (readonly [
        readonly [number, number],
        readonly [number, number]
    ])[];
    /** @internal */
    readonly source: Source;
    /** @internal */
    constructor(source: Source, duplicates: readonly (readonly [readonly [number, number], readonly [number, number]])[]);
    /** The value the text is. */
    root(): Node;
    /**
     * Replaces the value `path` names with `value`, written as this document writes one. A string
     * stays between its own quotes. A value that already says what `value` says, however it is
     * written, is left as it is: `"b"` set to `b` changes nothing.
     *
     * @throws {JsonError} `no_path` or `mismatch` where the path leads nowhere, `spelling` for a
     * number JSON does not spell so or a raw value that is not one JSON value, and `too_large` or
     * `too_deep` where the text would pass the document's limits
     */
    set(path: readonly Step[], value: NewValue): Edits;
    /**
     * Sets the value `path` names, as {@link set} does, and adds the keys on the way that are
     * missing, each as an object within the one before, in the place {@link insert} chooses.
     *
     * @throws {JsonError} as {@link set}; an index that is missing is `no_path`: no element is
     * added to an array
     */
    put(path: readonly Step[], value: NewValue): Edits;
    /**
     * Adds a member of `key` and `value` to the object `path` names, in the object's own layout:
     * on a line of its own where its members are, with their indentation and the space they have
     * around their commas. Where the object has more than one member and their keys are in order,
     * the member goes where its key belongs in that order, and otherwise last.
     *
     * @throws {JsonError} `no_path` or `mismatch` where the path leads to no object, `key_exists`
     * where the object has the key, and as {@link set} for the value
     */
    insert(path: readonly Step[], key: string, value: NewValue): Edits;
    /**
     * Adds a member as {@link insert} does, at `index` among the object's members: 0 for the
     * first, and the number of members for after the last.
     *
     * @throws {JsonError} as {@link insert}, and `no_path` where `index` is past the last member
     * @throws {RangeError} where `index` is not a whole number, or is negative
     */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): Edits;
    /**
     * Takes out the member or element `path` names, with one comma and the space between it and
     * its neighbour. Every member of its object with the same key goes too, so that no value it hid
     * comes back.
     *
     * @throws {JsonError} `no_path` or `mismatch` where the path leads nowhere, and `no_path` for
     * the empty path: the document's own value is no member or element
     */
    remove(path: readonly Step[]): Edits;
    /**
     * Gives the member `path` names the key `key`, written as this document writes one, between
     * the key's own quotes.
     *
     * @throws {JsonError} `no_path` or `mismatch` where the path leads to no member, `key_exists`
     * where another member of the object has `key`, and `duplicate_key` where another has the key
     * it has: that one's value would be read in its place
     */
    rename(path: readonly Step[], key: string): Edits;
    /**
     * What the text says. It throws `repeated` where an object has a key twice: some readers take
     * the first and others the last, so the text says two things.
     */
    value(): Json;
    /**
     * Its value written as RFC 8785 writes it, as the Rust crate's `Document::canonical` writes
     * it: members sorted by their keys' UTF-16 code units, no space, strings escaped only where
     * JSON must, and every number as ECMAScript writes the double it reads as. An integer that no
     * double holds is refused unless `integers` is `rounded`.
     *
     * @throws {JsonError} `repeated` for an object with a key more than once, since RFC 8785 asks
     * for each key once and readers differ on which value of two they keep; `overflow` for a number
     * past the largest double; and `inexact` for an integer that `integers` refuses. Each is at the
     * value that has no canonical form.
     */
    canonical(integers?: Integers): string;
    /** How long the text is and how many values it has, and not what they say. */
    toJSON(): {
        readonly bytes: number;
        readonly values: number;
    };
}
/**
 * What `node` says, a key written twice holding the later value.
 *
 * An array or an object is made once what each of its values says is made, from a list of what is
 * left to read and a list of what is made, rather than a call for each level: a caller's limits
 * may let a text be deeper than the stack is.
 */
export declare function valueOf(node: Node): Json;
/**
 * `document`, where no object in it has a key twice, and otherwise refused as `repeated` at the
 * later key of the first such pair, in the order they are written.
 */
export declare function unique(document: Document): Document;
