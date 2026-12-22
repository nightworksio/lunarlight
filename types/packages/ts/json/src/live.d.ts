import type { Kind, Source } from './document.ts';
import { JsonError, type Reason } from './error.ts';
import { type Extent, Span, type Text } from './extent.ts';
import { Limits } from './parse.ts';
import { Style } from './style.ts';
/** What a value is, with everything in it and without what is around it. */
interface Inner {
    kind: Kind;
    /** What a scalar says, as a node's `said`. */
    said: string | boolean | undefined;
    /** Its bytes, or the bracket that opens it. */
    text: Text;
    /** The topmost of what it has. */
    top: Value | undefined;
    /** Its members by their keys, those of one key in the order they are written. */
    names: Map<string, Value[]>;
    /** The space before its closing bracket. */
    room: Text;
    close: Span;
}
/** A value of an edited text, and what is before it, from the value or bracket before it on. */
export declare class Value {
    /** The space after the value before it, and the comma after that: the first has neither. */
    trail: Span;
    comma: Span;
    /** The space before it, or before its key, after the bracket or comma before it. */
    gap: Span;
    /** What its key says. An element has none. */
    name: string;
    key: Text;
    /** What is between its key and it, the colon included. */
    colon: Span;
    inner: Inner;
    /** The array or object it is in, where it is the topmost there. */
    holder: Value | undefined;
    /** The one above it among those next to it, and the topmost of those below it on each side. */
    up: Value | undefined;
    earlier: Value | undefined;
    later: Value | undefined;
    /** How many it and those below it are. */
    count: number;
    /** What they come to, with everything in them. */
    total: Extent;
    /** Whether one of them, or one in them, has a key. */
    keyed: boolean;
    /** Whether one of them, or one in them, follows a comma with no line's end between. */
    inline: boolean;
    /** The first and the last name among them, and whether all are in order. */
    first: string;
    last: string;
    sorted: boolean;
    constructor(inner: Inner);
}
/**
 * How many of {@link pieces} are before the space before a value, its key, the value itself, the
 * space before its closing bracket, and the comma after it.
 */
export declare const GAP = 2;
export declare const KEY = 3;
export declare const INNER = 5;
export declare const ROOM = 7;
export declare const END = 9;
/** How many of those beside `value` are before it. */
export declare function place(value: Value): number;
/** A JSON text that is edited in place. */
export declare class Live {
    #private;
    /** The text's own value. */
    readonly root: Value;
    constructor(source: Source);
    /** The limits it is read and edited within. */
    get limits(): Limits;
    /** How many bytes it is. */
    get size(): number;
    /** Each part of it, in order. */
    spans(): Span[];
    /** How it writes what is between its values, and its strings. */
    style(): Style;
    /** The text before `value`, and its first `parts` {@link pieces}. */
    before(value: Value, parts: number): Extent;
    /** How many bytes `value` is. */
    width(value: Value): number;
    /** How many values `holder` has. */
    count(holder: Value): number;
    /** The value at `index` of `holder`. */
    nth(holder: Value, index: number): Value | undefined;
    /**
     * Where a member of `key` goes among those of `object`, which has none of it: where it belongs
     * when there are more than one and their keys are in order, and otherwise after the last. Keys
     * are in order as their UTF-8 is, as the Rust crate orders them.
     */
    ordered(object: Value, key: string): number;
    /** What is wrong with an edit, `kind`, `skip` bytes after the text `ahead`. */
    refused(kind: Reason, ahead: Extent, limit?: number, skip?: number): JsonError;
    /** Writes `text` in place of `value`. */
    write(value: Value, text: string): void;
    /** Writes `text` between the quotes of the string `value`. */
    fill(value: Value, text: string): void;
    /** Writes `text` between the quotes of the key of `value`, a member of `object`. */
    rename(object: Value, value: Value, text: string): void;
    /** Adds a member to `object` before the one at `index`, or after the last. */
    insert(object: Value, index: number, { member, space, trail }: Added): void;
    /** Takes `value` out of `holder`, with one comma and the space between it and its neighbour. */
    remove(holder: Value, value: Value): void;
}
/** A member to add, as it is to be written: `colon` is what is between the key and the value. */
export interface Member {
    readonly key: string;
    readonly colon: string;
    readonly value: string;
}
/** `member` as it is written. */
export declare function written({ key, colon, value }: Member): string;
/**
 * A member to add with a comma between it and its neighbour: `space` goes after that comma, and
 * `trail` before it. In an object that has none they are what is before and after the member.
 */
export interface Added {
    readonly member: Member;
    readonly space: string;
    readonly trail: string;
}
export {};
