// A JSON text while it is edited: a tree each edit changes in place, as the Rust crate keeps one.
//
// Each edit is planned on the text as the edits before it left it. Reading the text again for each
// would take time for all of it each time, however small the edit, so what is read once is kept
// here and changed: an edit takes time for what it writes and what it takes out, and for the depth
// of the value it is made at.
//
// The members of an object, or the elements of an array, are a binary tree in the order they are
// written. Each knows how long it and those below it are, and how many there are, so the one at an
// index and the bytes before one are found in as many steps as the tree has levels, which is about
// the logarithm of what it holds: where two trees meet, chance says whose top goes above, each as
// likely as it is large.

import { append, byBytes, joined, lossy, utf8 } from '@nightworksio/lunarlight-shared';

import type { Kind, ReadNode, Source } from './document.ts';
import { JsonError, type Reason } from './error.ts';
import { after, type Extent, NONE, requoted, Span, type Text, Three } from './extent.ts';
import { Limits, parse } from './parse.ts';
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
export class Value {
    /** The space after the value before it, and the comma after that: the first has neither. */
    trail: Span = NONE;
    comma: Span = NONE;
    /** The space before it, or before its key, after the bracket or comma before it. */
    gap: Span = NONE;
    /** What its key says. An element has none. */
    name = '';
    key: Text = NONE;
    /** What is between its key and it, the colon included. */
    colon: Span = NONE;
    inner: Inner;

    /** The array or object it is in, where it is the topmost there. */
    holder: Value | undefined;
    /** The one above it among those next to it, and the topmost of those below it on each side. */
    up: Value | undefined;
    earlier: Value | undefined;
    later: Value | undefined;

    // What it and those below it come to, which {@link refresh} counts before any is read.
    /** How many it and those below it are. */
    count = 1;
    /** What they come to, with everything in them. */
    total: Extent = NONE;
    /** Whether one of them, or one in them, has a key. */
    declare keyed: boolean;
    /** Whether one of them, or one in them, follows a comma with no line's end between. */
    declare inline: boolean;
    /** The first and the last name among them, and whether all are in order. */
    declare first: string;
    declare last: string;
    declare sorted: boolean;

    constructor(inner: Inner) {
        this.inner = inner;
    }
}

/** A part of a value's text: for a value, it and those below it. */
type Piece = Text | Value;

/**
 * How many of {@link pieces} are before the space before a value, its key, the value itself, the
 * space before its closing bracket, and the comma after it.
 */
export const GAP = 2;
export const KEY = 3;
export const INNER = 5;
export const ROOM = 7;
export const END = 9;

/** The parts of the text of `value`, in order. */
function pieces(value: Value): Piece[] {
    const { trail, comma, gap, key, colon, inner } = value;
    const { text, top, room, close } = inner;
    return [trail, comma, gap, key, colon, text, top ?? NONE, room, close];
}

/** What `parts` come to, one after another. */
function extent(parts: readonly Piece[]): Extent {
    return parts.reduce<Extent>(
        (all, part) => after(all, part instanceof Value ? part.total : part),
        NONE,
    );
}

/** The runs of bytes `parts` are, in order. One of no bytes is nowhere in a text. */
function spans(parts: readonly Piece[]): Span[] {
    const found: Span[] = [];
    // What is left, the last of it first, rather than a call for each level.
    const left = [...parts].reverse();
    for (let next = left.pop(); next !== undefined; next = left.pop()) {
        if (next instanceof Span) {
            if (next.bytes > 0) {
                found.push(next);
            }
        } else if (next instanceof Three) {
            append(left, [...next.parts].reverse());
        } else {
            append(left, [next.later ?? NONE, ...pieces(next).reverse(), next.earlier ?? NONE]);
        }
    }
    return found;
}

function bytesOf(parts: readonly Piece[]): Uint8Array {
    return joined(spans(parts).map((span) => span.slice()));
}

/** How many values are in the tree under `top`. */
function count(top: Value | undefined): number {
    return top?.count ?? 0;
}

/** Counts again what `value` and those below it come to. */
function refresh(value: Value): void {
    const { earlier, later, name, inner } = value;
    const itself = pieces(value);
    value.count = count(earlier) + 1 + count(later);
    value.total = extent([earlier ?? NONE, ...itself, later ?? NONE]);
    value.first = earlier?.first ?? name;
    value.last = later?.last ?? name;
    value.keyed = isKeyed(value);
    value.inline = isInline(value);
    value.sorted =
        byBytes(earlier?.last ?? name, name) <= 0 && byBytes(name, later?.first ?? name) <= 0;
    for (const below of [earlier, later]) {
        if (below !== undefined) {
            below.up = value;
            value.sorted &&= below.sorted;
        }
    }
    for (const part of [earlier, later, inner.top]) {
        value.keyed ||= part?.keyed === true;
        value.inline ||= part?.inline === true;
    }
}

/** Whether `value` itself has a key. */
function isKeyed(value: Value): boolean {
    return value.key.bytes > 0;
}

/** Whether `value` itself follows a comma with no line's end between. */
function isInline(value: Value): boolean {
    return value.comma.bytes > 0 && !value.gap.newline;
}

/** Counts again what holds `value`, which has changed: every one above it, and all it is in. */
function changed(value: Value): void {
    for (let at: Value | undefined = value; at !== undefined; at = at.up ?? at.holder) {
        refresh(at);
    }
}

/** Makes `top` the topmost of what `holder` has. */
function hold(holder: Value, top: Value | undefined): void {
    holder.inner.top = top;
    if (top !== undefined) {
        top.holder = holder;
        top.up = undefined;
    }
}

/** The values under `top` in two trees, the first `index` of them and the rest. */
function split(
    top: Value | undefined,
    index: number,
): readonly [Value | undefined, Value | undefined] {
    if (top === undefined) {
        return [undefined, undefined];
    }
    const ahead = count(top.earlier);
    if (index <= ahead) {
        const [one, other] = split(top.earlier, index);
        top.earlier = other;
        refresh(top);
        return [one, top];
    }
    const [one, other] = split(top.later, index - ahead - 1);
    top.later = one;
    refresh(top);
    return [top, other];
}

/** How many of those beside `value` are before it. */
export function place(value: Value): number {
    let ahead = count(value.earlier);
    for (let at = value; at.up !== undefined; at = at.up) {
        if (at.up.later === at) {
            ahead += at.up.count - at.count;
        }
    }
    return ahead;
}

/** Adds the member `value` to `names`, among those of its key in the order they are written. */
function named(names: Map<string, Value[]>, value: Value): void {
    const all = [...(names.get(value.name) ?? []), value];
    names.set(
        value.name,
        all.toSorted((one, other) => place(one) - place(other)),
    );
}

/** Adds `value` to `names` under `name`, after the values of that name read before it. */
function listed(names: Map<string, Value[]>, name: string, value: Value): void {
    const twins = names.get(name);
    if (twins === undefined) {
        names.set(name, [value]);
    } else {
        twins.push(value);
    }
}

/** A JSON text that is edited in place. */
export class Live {
    /** The text's own value. */
    readonly root: Value;
    /** What follows it. */
    readonly #rest: Span;
    readonly #source: Source;
    /** What chance is drawn from. Any start but 0 will do, and the same one answers alike. */
    #seed = 1;

    constructor(source: Source) {
        const { bytes, root } = source;
        this.#source = source;
        this.root = this.#built(source);
        this.root.gap = new Span(bytes, 0, root.span[0]);
        this.#rest = new Span(bytes, root.span[1]);
        refresh(this.root);
    }

    /** The limits it is read and edited within. */
    get limits(): Limits {
        return this.#source.limits;
    }

    /** How many bytes it is. */
    get size(): number {
        return this.#whole().bytes;
    }

    /** Each part of it, in order. */
    spans(): Span[] {
        return spans([this.root, this.#rest]);
    }

    /** How it writes what is between its values, and its strings. */
    style(): Style {
        const { newline, crlf } = this.#whole();
        return Style.of(
            {
                newline,
                crlf,
                space: this.nth(this.root, 0)?.gap.text(),
                colon: this.#find('keyed', isKeyed)?.colon.text(),
                comma: this.#find('inline', isInline)?.gap.text(),
            },
            this.#source.marks,
            this.#source.layout,
        );
    }

    /** The text before `value`, and its first `parts` {@link pieces}. */
    before(value: Value, parts: number): Extent {
        let ahead = extent([value.earlier ?? NONE, ...pieces(value).slice(0, parts)]);
        let at = value;
        for (;;) {
            const { up, holder } = at;
            if (up?.later === at) {
                ahead = after(extent([up.earlier ?? NONE, ...pieces(up)]), ahead);
            } else if (up === undefined && holder !== undefined) {
                const opening = pieces(holder).slice(0, INNER + 1);
                ahead = after(extent([holder.earlier ?? NONE, ...opening]), ahead);
            }
            const next = up ?? holder;
            if (next === undefined) {
                return ahead;
            }
            at = next;
        }
    }

    /** How many bytes `value` is. */
    width(value: Value): number {
        return extent(pieces(value).slice(INNER)).bytes;
    }

    /** How many values `holder` has. */
    count(holder: Value): number {
        return count(holder.inner.top);
    }

    /** The value at `index` of `holder`. */
    nth(holder: Value, index: number): Value | undefined {
        let at = holder.inner.top;
        let left = index;
        while (at !== undefined) {
            const ahead = count(at.earlier);
            if (left < ahead) {
                at = at.earlier;
            } else if (left > ahead) {
                left -= ahead + 1;
                at = at.later;
            } else {
                return at;
            }
        }
        return undefined;
    }

    /**
     * Where a member of `key` goes among those of `object`, which has none of it: where it belongs
     * when there are more than one and their keys are in order, and otherwise after the last. Keys
     * are in order as their UTF-8 is, as the Rust crate orders them.
     */
    ordered(object: Value, key: string): number {
        const { top } = object.inner;
        if (count(top) < 2 || top?.sorted === false) {
            return count(top);
        }
        const written = lossy(utf8(key));
        let ahead = 0;
        for (let at = top; at !== undefined;) {
            if (byBytes(at.name, written) < 0) {
                ahead += count(at.earlier) + 1;
                at = at.later;
            } else {
                at = at.earlier;
            }
        }
        return ahead;
    }

    /** What is wrong with an edit, `kind`, `skip` bytes after the text `ahead`. */
    refused(kind: Reason, ahead: Extent, limit = 0, skip = 0): JsonError {
        return new JsonError(kind, ahead.lines + 1, ahead.bytes + skip, limit);
    }

    /** Writes `text` in place of `value`. */
    write(value: Value, text: string): void {
        this.#forget(pieces(value).slice(INNER));
        value.inner = this.#read(text).inner;
        hold(value, value.inner.top);
        changed(value);
    }

    /** Writes `text` between the quotes of the string `value`. */
    fill(value: Value, text: string): void {
        const quotes = value.inner.text;
        this.write(value, `"${text}"`);
        // Its own quotes are as long as those written, so what it comes to is what was counted.
        value.inner.text = requoted(quotes, new Span(utf8(text)));
    }

    /** Writes `text` between the quotes of the key of `value`, a member of `object`. */
    rename(object: Value, value: Value, text: string): void {
        this.#forget([value.key]);
        object.inner.names.delete(value.name);
        value.name = String(this.#read(`"${text}"`).inner.said);
        value.key = requoted(value.key, new Span(utf8(text)));
        named(object.inner.names, value);
        changed(value);
    }

    /** Adds a member to `object` before the one at `index`, or after the last. */
    insert(object: Value, index: number, { member, space, trail }: Added): void {
        const made = this.#read(member.value);
        made.name = String(this.#read(member.key).inner.said);
        made.key = new Span(utf8(member.key));
        made.colon = new Span(utf8(member.colon));
        made.gap = new Span(utf8(space));
        const next = this.nth(object, index);
        const [before, comma] = [new Span(utf8(trail)), new Span(utf8(','))];
        if (this.count(object) === 0) {
            object.inner.room = before;
        } else if (next === undefined) {
            [made.trail, made.comma] = [before, comma];
        } else {
            // It takes the comma before the one it goes before, or as the first, its space.
            [made.trail, made.comma] = [next.trail, next.comma];
            [next.trail, next.comma] = [before, comma];
            if (index === 0) {
                [made.gap, next.gap] = [next.gap, made.gap];
            }
        }
        refresh(made);
        const [one, other] = split(object.inner.top, index);
        hold(object, this.#merged(this.#merged(one, made), other));
        named(object.inner.names, made);
        // Of two next to each other in a tree, one is below the other, so counting again from the
        // lower counts both.
        changed(next ?? made);
    }

    /** Takes `value` out of `holder`, with one comma and the space between it and its neighbour. */
    remove(holder: Value, value: Value): void {
        const index = place(value);
        const next = this.nth(holder, index + 1);
        if (isKeyed(value)) {
            this.#forget([value.key]);
            // Every member of the key goes with it.
            holder.inner.names.delete(value.name);
        }
        this.#forget(pieces(value).slice(INNER));
        const [one, rest] = split(holder.inner.top, index);
        hold(holder, this.#merged(one, split(rest, 1)[1]));
        if (next === undefined) {
            // What is after the one before it is before the bracket.
            holder.inner.room = new Three(NONE, value.trail, holder.inner.room);
        } else {
            next.trail = value.trail;
            if (index === 0) {
                [next.gap, next.comma] = [value.gap, NONE];
            }
        }
        changed(next ?? holder);
    }

    /** What all of it comes to. */
    #whole(): Extent {
        return extent([this.root, this.#rest]);
    }

    /**
     * The first value, at any depth and in the order they are written, that by itself `has` what
     * `flag` says some of those below a value have.
     */
    #find(flag: 'keyed' | 'inline', has: (value: Value) => boolean): Value | undefined {
        let at = this.root.inner.top;
        while (at !== undefined) {
            if (at.earlier?.[flag] === true) {
                at = at.earlier;
            } else if (has(at)) {
                return at;
            } else {
                at = at.inner.top?.[flag] === true ? at.inner.top : at.later;
            }
        }
        return undefined;
    }

    /** `text`, one value as an edit writes it, with what its strings show counted. */
    #read(text: string): Value {
        const source = unbounded(text);
        this.#source.marks.count(source.marks, 1);
        return this.#built(source);
    }

    /** Takes away what the strings of `parts`, a value or a key, show. */
    #forget(parts: readonly Piece[]): void {
        this.#source.marks.count(unbounded(lossy(bytesOf(parts))).marks, -1);
    }

    /** The value `source` is, and everything in it. */
    #built({ bytes, root }: Source): Value {
        const whole = new Value(innerOf(bytes, root));
        const made: [Value, ReadNode, Value[]][] = [[whole, root, []]];
        for (const [value, node, children] of made) {
            let end = node.span[0] + 1;
            for (const child of node.children) {
                const one = childOf(bytes, child, children.length > 0 ? end : undefined);
                if (child.key !== undefined) {
                    listed(value.inner.names, child.key.name, one);
                }
                end = child.span[1];
                children.push(one);
                made.push([one, child, []]);
            }
            if (node.kind === 'array' || node.kind === 'object') {
                value.inner.room = new Span(bytes, end, node.span[1] - 1);
            }
        }
        // What is in a value comes after it, and is whole before what holds it is.
        for (const [value, , children] of made.reverse()) {
            hold(value, grown(children));
        }
        // What holds it counts it once it is in its place.
        return whole;
    }

    /** The values under `one` and then those under `other`, in one tree. */
    #merged(one: Value | undefined, other: Value | undefined): Value | undefined {
        if (one === undefined || other === undefined) {
            return one ?? other;
        }
        if (this.#chance(one.count + other.count) < one.count) {
            one.later = this.#merged(one.later, other);
            refresh(one);
            return one;
        }
        other.earlier = this.#merged(one, other.earlier);
        refresh(other);
        return other;
    }

    /** A whole number below `most`, by Marsaglia's xorshift. */
    #chance(most: number): number {
        this.#seed ^= this.#seed << 13;
        this.#seed ^= this.#seed >>> 17;
        this.#seed ^= this.#seed << 5;
        return (this.#seed >>> 0) % most;
    }
}

/** A member to add, as it is to be written: `colon` is what is between the key and the value. */
export interface Member {
    readonly key: string;
    readonly colon: string;
    readonly value: string;
}

/** `member` as it is written. */
export function written({ key, colon, value }: Member): string {
    return key + colon + value;
}

/**
 * A member to add with a comma between it and its neighbour: `space` goes after that comma, and
 * `trail` before it. In an object that has none they are what is before and after the member.
 */
export interface Added {
    readonly member: Member;
    readonly space: string;
    readonly trail: string;
}

/** `text`, which the plan has held to the limits with what it is put in, read whole. */
function unbounded(text: string): Source {
    return parse(text, new Limits(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER)).source;
}

/**
 * The value `child` is, whose text is in `bytes`, with its key where it has one. One that comes
 * after another has the space after the one before, which ends at `end`, and the comma.
 */
function childOf(bytes: Uint8Array, child: ReadNode, end: number | undefined): Value {
    const { gap, key, span } = child;
    const one = new Value(innerOf(bytes, child));
    if (end !== undefined) {
        one.trail = new Span(bytes, end, gap - 1);
        one.comma = new Span(bytes, gap - 1, gap);
    }
    one.gap = new Span(bytes, gap, child.start());
    if (key !== undefined) {
        one.name = key.name;
        one.key = new Span(bytes, ...key.span);
        one.colon = new Span(bytes, key.span[1], span[0]);
    }
    return one;
}

/** What `node` of `bytes` is, with nothing in it yet. */
function innerOf(bytes: Uint8Array, { kind, said, span: [start, end] }: ReadNode): Inner {
    const holds = kind === 'array' || kind === 'object';
    return {
        kind,
        said,
        text: new Span(bytes, start, holds ? start + 1 : end),
        top: undefined,
        names: new Map<string, Value[]>(),
        room: NONE,
        close: holds ? new Span(bytes, end - 1, end) : NONE,
    };
}

/** `values` in one tree, the one in the middle of them topmost. */
function grown(values: readonly Value[]): Value | undefined {
    const middle = Math.floor(values.length / 2);
    const top = values[middle];
    if (top !== undefined) {
        top.earlier = grown(values.slice(0, middle));
        top.later = grown(values.slice(middle + 1));
        refresh(top);
    }
    return top;
}
