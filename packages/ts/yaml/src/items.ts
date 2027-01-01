// An item of a sequence added or taken out, with every other character of the text as it was, as the
// Rust crate's `edit::items` edits one.
//
// In a block sequence an item is a line of its own, its `-` at the column of the others. It goes
// right after the lines of the item before it, and after the comments written deeper than the `-`
// straight below them, which are that item's. So a comment above an item stays above it, and an
// item added first goes above the comment that stands right above the first. In brackets an item
// goes right before the one whose index it takes, or after the last, on the same line, or on one of
// its own where the items beside it are. An item that is a sequence or a mapping starts right after
// its `-`, and its further lines are indented past it. A value written as nothing where the sequence
// would be is made one of the one item. Keys added before a member of a block mapping, by
// `Yaml.putAt`, go where an item would.
//
// The text that would be written is read again, and it is handed back only where it says what the
// old one did but for the one item. Where it does not, as where a comment left behind would be read
// as a line of the block above it, the edit is refused as `layout`.

import { itemAt, stepIndex, utf8 } from '@nightworksio/lunarlight-shared';

import {
    afterDash,
    type Change,
    checked,
    edited,
    isNull,
    opening,
    type Read,
    readsOf,
    refusal,
    writes,
} from './edit.ts';
import type { Document } from './document.ts';
import type { YamlError } from './error.ts';
import { blockOf, flowOf, holdsSome, ITEM, type Layout, layoutOf } from './layout.ts';
import type { Event } from './parser.ts';
import { afterLine, column, lineEnd, opensFlow, scalarEnd, unindented } from './places.ts';
import { BLANKS, blanks, own } from './properties.ts';
import { type Options, read } from './read.ts';
import { scalar } from './spell.ts';
import { type Piece, pieces, type Tree, unsound } from './tree.ts';

/**
 * @internal `text`, which holds a document, without the item at `index`, from 0, of the sequence at
 * `path`, whatever the item is; and the document the text it writes reads as.
 *
 * It takes its own lines, and a comment at the end of the last of them. Every other comment and
 * every blank line stays, and `[]` is left of a block sequence whose last item goes.
 *
 * @throws {YamlError} as `Yaml.removeAt` says
 */
export function removedItem(
    text: string,
    path: readonly string[],
    index: number,
    options: Options,
): [string, Document] {
    const list = new List(text, path, options);
    const item = list.items[index];
    if (item === undefined) {
        throw list.refused('no_path');
    }
    const shared = list.events.slice(item.first, item.past).find(({ event }) => anchored(event));
    if (shared !== undefined) {
        throw refusal('shared', list.chars, shared.start);
    }
    return list.written(list.without(index), item.first, item.past, (fresh) => fresh.length === 0);
}

/**
 * @internal `text`, which holds a document, with `value` added at `index` of the sequence at
 * `path`, or after its last item where there is no index; and the document the text it writes
 * reads as. A null there is made a sequence of the one item.
 *
 * @throws {YamlError} as `Yaml.push` and `Yaml.insertAt` say
 */
export function addedItem(
    text: string,
    path: readonly string[],
    index: number | undefined,
    value: Tree,
    options: Options,
): [string, Document] {
    const chars = Array.from(text);
    const [events, whole] = tree(chars);
    const held = valueAt(chars, whole, path);
    if (events.slice(held.first, held.first + 1).some(({ event }) => isNull(event))) {
        return intoNothing(text, held, path, index, value, options);
    }
    const list = new List(text, path, options);
    const count = list.items.length;
    const at = index ?? count;
    if (!Number.isInteger(at) || at < 0 || at > count) {
        throw list.refused('no_path');
    }
    const added = pieces([], value);
    const reason = unsound(added, list.open !== undefined, options);
    if (reason !== undefined) {
        throw list.refused(reason);
    }
    // It comes before the next item's first event, or the sequence's end.
    const place = list.items[at]?.first ?? list.end;
    return list.written(list.with(at, added), place, place, (fresh, now) =>
        writes(fresh, now, added, options.quoting()),
    );
}

/** `text` with the null `held` at `path` made a sequence of `value`, the only index of which is 0. */
function intoNothing(
    text: string,
    held: Value,
    path: readonly string[],
    index: number | undefined,
    value: Tree,
    options: Options,
): [string, Document] {
    if (index !== undefined && index !== 0) {
        throw refusal('no_path', Array.from(text), held.start);
    }
    return edited(text, true, path, [value], options, 'nothing');
}

/**
 * @internal The values the mapping whose event is the `event`th of `chars` holds: its keys and their
 * values in turn.
 */
export function membersOf(chars: readonly string[], event: number): readonly Value[] {
    let [, value] = tree(chars);
    while (value.first !== event) {
        // The event is that of a value, which every value around it holds.
        value = itemAt(
            value.held,
            value.held.findLastIndex(({ first }) => first <= event),
        );
    }
    return value.held;
}

/**
 * @internal The text with the members of the mapping `written` is added before the member at `index`
 * of the block mapping of `members`, its keys and their values in turn, whose first key is marked at
 * `first`.
 */
export function withKeys(
    chars: readonly string[],
    first: number,
    members: readonly Value[],
    index: number,
    written: readonly Piece[],
    layout: Layout,
    options: Options,
): string {
    // The value of the member before it, where there is one.
    const before = members[index * 2 - 1];
    const past = before === undefined ? undefined : ends(chars, before, 0)[1];
    const deep = column(chars, first);
    const room = options.limits().mostBytes();
    const lines = blockOf(written, layout, deep, room, lineEnd(chars), options.quoting());
    return applied(chars, [lined(chars, first, past, lines)]);
}

/**
 * The cut that writes `lines`, without the margin of the first and the line end of the last, among
 * the entries of a block whose first is at `first`: after the one that ends at `before`, or before
 * them all.
 */
function lined(
    chars: readonly string[],
    first: number,
    before: number | undefined,
    lines: string,
): Cut {
    const deep = column(chars, first);
    const margin = ' '.repeat(deep);
    const end = lineEnd(chars);
    if (before !== undefined) {
        const past = pastComments(chars, afterLine(chars, before), deep);
        const [from, to, lead] = opening(chars, past);
        return [from, to, `${lead}${margin}${lines}${end}`];
    }
    const line = first - deep;
    if (isSpaces(chars.slice(line, first))) {
        const at = above(chars, line);
        return [at, at, `${margin}${lines}${end}`];
    }
    return [first, first, `${lines}${end}${margin}`];
}

/** Characters of a text, from the first to past the last, and what is written in their place. */
type Cut = readonly [from: number, to: number, text: string];

/** `chars` with each of `cuts` made, which are in the text's order. */
function applied(chars: readonly string[], cuts: readonly Cut[]): string {
    let written = '';
    let from = 0;
    for (const [start, end, text] of cuts) {
        written += chars.slice(from, start).join('') + text;
        from = end;
    }
    return written + chars.slice(from).join('');
}

/** Where what a text says ends, and the same past the blank lines a block may read as its own. */
type Reach = readonly [last: number, tail: number];

/**
 * A value of a text, or the text itself, which holds the document's own value as its only item.
 * @internal
 */
export class Value {
    readonly kind: Event['kind'];
    readonly anchor: number;
    /** What it says, for a scalar. */
    readonly text: string | undefined;
    readonly start: number;
    /** The value that holds it; the text holds itself. */
    readonly holder: Value;
    readonly held: Value[] = [];
    /** Where its bracket opens, where it has one. */
    readonly open: number | undefined;
    /** Where what the text says before it ends. */
    readonly before: number;
    /** Where what the text says up to its end ends. */
    reach: Reach;
    /** Its first event, and past its last. */
    readonly first: number;
    past: number;

    constructor(
        event: { readonly kind: Event['kind']; readonly anchor: number; readonly text?: string },
        start: number,
        before: number,
        first: number,
        holder?: Value,
        open?: number,
    ) {
        this.kind = event.kind;
        this.anchor = event.anchor;
        this.text = event.text;
        this.start = start;
        this.holder = holder ?? this;
        this.open = open;
        this.before = before;
        this.reach = [before, before];
        this.first = first;
        this.past = first + 1;
    }

    /**
     * Ends it by the event `event`, which is at `start`: past its bracket where it has one, and where
     * what it holds ends, at `reach`, otherwise. Answers where that is.
     */
    ended(event: number, start: number, reach: Reach): Reach {
        const closed = start + 1;
        this.reach = this.open === undefined ? reach : [closed, closed];
        this.past = event + 1;
        return this.reach;
    }
}

/** Where the bracket of the collection `read` opens is, where it opens with one. */
function bracketOf(chars: readonly string[], { start, end }: Read): number | undefined {
    return opensFlow(chars, start, end) ? own(chars, start) : undefined;
}

/** What `chars` reads as, up to what the parser refuses: its events, and its values as a tree. */
function tree(chars: readonly string[]): readonly [Read[], Value] {
    const text = new Value({ kind: 'SequenceStart', anchor: 0 }, 0, 0, 0);
    const events = readsOf(chars);
    let open = text;
    let reach = text.reach;
    for (const [first, read] of events.entries()) {
        const { event, start } = read;
        if (event.kind === 'SequenceEnd' || event.kind === 'MappingEnd') {
            reach = open.ended(first, start, reach);
            open = open.holder;
        } else if ('anchor' in event) {
            const value = new Value(event, start, reach[0], first, open, bracketOf(chars, read));
            reach = reached(chars, read, value) ?? reach;
            value.reach = reach;
            open.held.push(value);
            if (event.kind === 'SequenceStart' || event.kind === 'MappingStart') {
                open = value;
            }
        }
    }
    return [events, text];
}

/**
 * Where the event of `value` ends by what it says. Nothing for a collection,
 * which ends as its last event does, and for a scalar that is no character of its own.
 */
function reached(
    chars: readonly string[],
    { event, start, end }: Read,
    value: Value,
): Reach | undefined {
    if (event.kind === 'Alias') {
        return [end, end];
    }
    if (event.kind !== 'Scalar') {
        return undefined;
    }
    const { text, style, anchor, tagged } = event;
    if (text === '' && style === 'plain' && anchor === 0 && !tagged) {
        // Written as nothing, it is as long as the `-` it follows.
        const dash = afterDash(chars, start);
        return value.holder.kind === 'SequenceStart' ? [dash, dash] : undefined;
    }
    return [scalarEnd(chars, start, end, style), unindented(chars, end)];
}

/** Whether `event` is a value that has an anchor. */
function anchored(event: Event): boolean {
    return event.kind !== 'Alias' && 'anchor' in event && event.anchor !== 0;
}

/** An item of a block sequence where it is written. */
interface Line {
    /** Its `-`. */
    readonly start: number;
    /** Where what it says ends. */
    readonly end: number;
    /** The same, past the blank lines a block scalar may read as its own. */
    readonly tail: number;
}

/** An item in brackets where it is written. */
interface Entry {
    readonly start: number;
    /** The `,` after it. */
    readonly comma: number | undefined;
    /** Where it ends, past the `,` after it. */
    readonly past: number;
}

/** The sequence an edit is of. */
class List {
    readonly chars: readonly string[];
    readonly events: readonly Read[];
    readonly items: readonly Value[];
    /** The event of its end. */
    readonly end: number;
    /** Where its `[` is, where it has one. */
    readonly open: number | undefined;
    readonly #value: Value;
    /** Whether it is the value of a mapping's key. */
    readonly #member: boolean;
    readonly #options: Options;

    /** The sequence at `path` of `text`, which holds a document. */
    constructor(text: string, path: readonly string[], options: Options) {
        this.chars = Array.from(text);
        this.#options = options;
        const [events, whole] = tree(this.chars);
        const value = valueAt(this.chars, whole, path);
        const sequence = value.kind === 'SequenceStart';
        if (value.kind === 'Alias' || (sequence && value.anchor !== 0)) {
            throw refusal('shared', this.chars, value.start);
        }
        if (!sequence) {
            throw refusal('mismatch', this.chars, value.start);
        }
        this.events = events;
        this.items = value.held;
        this.end = value.past - 1;
        this.open = value.open;
        this.#value = value;
        this.#member = value.holder.kind === 'MappingStart';
    }

    /** The refusal of an edit of this sequence. */
    refused(reason: 'no_path' | 'layout' | 'long_key' | 'tag'): YamlError {
        return refusal(reason, this.chars, this.#value.start);
    }

    /**
     * The text with `cuts` made, where it says what the old one does but for the events from `from` up
     * to `to`, which it has as `fresh` takes them, and the document it reads as.
     */
    written(
        cuts: readonly Cut[],
        from: number,
        to: number,
        fresh: Change['fresh'],
    ): [string, Document] {
        const text = applied(this.chars, cuts);
        // What is written stops past the bytes, and is refused for them.
        if (utf8(text).length <= this.#options.limits().mostBytes()) {
            checked(this.chars, this.events, text, { from, to, at: this.#value.start, fresh });
        }
        return [text, read(text, this.#options)];
    }

    /** The cuts that write `written` as the item at `index`. */
    with(index: number, written: readonly Piece[]): readonly Cut[] {
        const { chars, open } = this;
        const quoting = this.#options.quoting();
        const [only] = written;
        const spelled =
            only?.kind === 'scalar'
                ? scalar(only.value, undefined, open !== undefined, quoting)
                : flowOf(written, quoting);
        if (open !== undefined) {
            const [items, close] = this.#inBrackets(open);
            return this.#withInBrackets(open, close, items, index, spelled);
        }
        const placed = this.#inLines();
        const [first] = placed;
        if (first === undefined) {
            return [];
        }
        const layout = layoutOf(chars, this.events);
        const room = this.#options.limits().mostBytes();
        const inside = column(chars, first.start) + ITEM;
        const lines = holdsSome(written)
            ? blockOf(written, layout, inside, room, lineEnd(chars), quoting)
            : spelled;
        return [lined(chars, first.start, placed[index - 1]?.tail, `- ${lines}`)];
    }

    /** The cuts that take the item at `index` out. */
    without(index: number): readonly Cut[] {
        if (this.open === undefined) {
            return this.#withoutItsLines(index);
        }
        const [items, close] = this.#inBrackets(this.open);
        return this.#withoutInBrackets(this.open, close, items, index);
    }

    /** Past the `:` of the key this block sequence is the value of. */
    #pastColon(): number {
        return blanks(this.chars, this.#value.before) + 1;
    }

    /** Each item of a block sequence, by its `-`: none where one is not found. */
    #inLines(): Line[] {
        let before = this.#member ? this.#pastColon() : this.#value.start;
        const placed = this.items.map((item) => {
            const start = blanks(this.chars, before);
            const [end, tail] = ends(this.chars, item, start + 1);
            before = end;
            return { start, end, tail };
        });
        return placed.every(({ start }) => this.chars[start] === '-') ? placed : [];
    }

    /** Each item in the brackets that open at `open`, and where they close. */
    #inBrackets(open: number): readonly [Entry[], number] {
        let before = open + 1;
        const placed = this.items.map((item) => {
            const { start } = item;
            const [end] = ends(this.chars, item, start);
            const next = blanks(this.chars, end);
            const comma = this.chars[next] === ',' ? next : undefined;
            before = comma === undefined ? end : comma + 1;
            return { start, comma, past: before };
        });
        return [placed, blanks(this.chars, before)];
    }

    /**
     * The cuts that take the lines of the item at `index` out of a block sequence, and leave `[]`
     * where it was the only one; none where a comment that is not its own would go with it.
     */
    #withoutItsLines(index: number): readonly Cut[] {
        const { chars } = this;
        const placed = this.#inLines();
        const item = placed[index];
        if (item === undefined) {
            return [];
        }
        const line = item.start - column(chars, item.start);
        const alone = isSpaces(chars.slice(line, item.start));
        const past = afterLine(chars, item.end);
        if (placed.length === 1) {
            if (this.#member && alone) {
                const after = this.#pastColon();
                return [
                    [after, after, ' []'],
                    [line, past, ''],
                ];
            }
            const rest = chars.slice(item.end).findIndex((c) => c === '\n' || c === '\r');
            return [[item.start, rest < 0 ? chars.length : item.end + rest, '[]']];
        }
        if (alone) {
            return [[line, past, '']];
        }
        // The first item of a sequence that starts on the line of what holds it: the next one takes
        // its place there. The item itself is before `past`, and is cut out up to itself, which is
        // nothing; no other but the next has blanks alone before it.
        return placed
            .filter((next) => isBlank(chars.slice(past, next.start)))
            .map((next): Cut => [item.start, next.start, '']);
    }

    /** The cuts that write `spelled` as the item at `index` between the brackets. */
    #withInBrackets(
        open: number,
        close: number,
        items: readonly Entry[],
        index: number,
        spelled: string,
    ): readonly Cut[] {
        const { chars } = this;
        const end = lineEnd(chars);
        const next = items[index];
        if (next !== undefined) {
            const margin = indentation(chars, next.start);
            const parted = margin === undefined ? ', ' : `,${end}${margin}`;
            return [[next.start, next.start, `${spelled}${parted}`]];
        }
        const beside = items.at(-1);
        if (beside === undefined) {
            const from = isBlank(chars.slice(open + 1, close)) ? open + 1 : close;
            return [[from, close, spelled]];
        }
        const { past, comma } = beside;
        const margin = indentation(chars, beside.start);
        if (margin !== undefined && endsLine(chars, past)) {
            const at = afterLine(chars, past);
            const [before, after] = comma === undefined ? [',', ''] : ['', ','];
            return [
                [past, past, before],
                [at, at, `${margin}${spelled}${after}${end}`],
            ];
        }
        return [[past, past, comma === undefined ? `, ${spelled}` : ` ${spelled},`]];
    }

    /** The cuts that take the item at `index` out from between the brackets. */
    #withoutInBrackets(
        open: number,
        close: number,
        items: readonly Entry[],
        index: number,
    ): readonly Cut[] {
        const { chars } = this;
        const comma = items[index - 1]?.comma;
        const next = items[index + 1];
        // From past the bracket or the `,` before it, and up to the next item or the bracket after
        // it, where no comment stands between.
        const opened = (comma ?? open) + 1;
        const closed = next?.start ?? close;
        return items.slice(index, index + 1).flatMap((item) => {
            const { start, past } = item;
            // The last item without a `,` after it leaves one that has none.
            const cuts: Cut[] =
                comma !== undefined && item.comma === undefined ? [[comma, comma + 1, '']] : [];
            const free = isBlank(chars.slice(opened, start));
            // An item on lines of its own takes them whole, a comment at the end of the last with
            // them.
            const margin = endsLine(chars, past) ? indentation(chars, start) : undefined;
            const gone = margin === undefined ? past : afterLine(chars, past);
            const clear = isBlank(chars.slice(gone, closed));
            if (items.length === 1 && free && clear) {
                cuts.push([opened, closed, '']);
            } else if (margin !== undefined) {
                cuts.push([start - margin.length, gone, '']);
            } else if (next !== undefined && clear) {
                cuts.push([start, closed, '']);
            } else {
                cuts.push([free ? opened : start, past, '']);
            }
            return cuts;
        });
    }
}

/**
 * Where `item` ends, which starts no earlier than `least`, and where the blank lines after it do: a
 * value written as nothing ends past the `:` before it.
 */
function ends(chars: readonly string[], item: Value, least: number): Reach {
    const [last, tail] = item.reach;
    const stop = Math.max(last, least);
    const next = blanks(chars, stop);
    const end = chars[next] === ':' ? next + 1 : stop;
    return [end, Math.max(tail, end)];
}

/** The value at `path` of `chars`, which hold `whole`. @throws {YamlError} where it names none */
function valueAt(chars: readonly string[], whole: Value, path: readonly string[]): Value {
    let value = whole;
    // The document's own value is the first the text holds.
    for (const step of ['0', ...path]) {
        const next = stepIn(value, step);
        if (typeof next === 'string') {
            throw refusal(next, chars, value.start);
        }
        value = next;
    }
    return value;
}

/** The value `step` names in `value`, or why it names none. */
function stepIn(value: Value, step: string): Value | 'no_path' | 'mismatch' | 'shared' {
    const { kind, anchor, held } = value;
    if (kind === 'Alias') {
        return 'shared';
    }
    if (kind !== 'SequenceStart' && kind !== 'MappingStart') {
        return 'mismatch';
    }
    if (anchor !== 0) {
        return 'shared';
    }
    if (kind === 'SequenceStart') {
        const index = stepIndex(step);
        return index === undefined ? 'mismatch' : (held[index] ?? 'no_path');
    }
    // A key and its value in turn.
    const key = held.findIndex(({ text }, place) => place % 2 === 0 && text === step);
    return held[key < 0 ? key : key + 1] ?? 'no_path';
}

/** Whether `chars` are spaces alone. */
function isSpaces(chars: readonly string[]): boolean {
    return chars.every((character) => character === ' ');
}

/** Whether `chars` are white space and line ends alone. */
function isBlank(chars: readonly string[]): boolean {
    return chars.every((character) => BLANKS.includes(character));
}

/** What stands before `at` on its line, where it is white space alone after a line end. */
function indentation(chars: readonly string[], at: number): string | undefined {
    let from = at;
    while (chars[from - 1] === ' ' || chars[from - 1] === '\t') {
        from--;
    }
    const before = chars[from - 1];
    return before === '\n' || before === '\r' ? chars.slice(from, at).join('') : undefined;
}

/** Whether nothing but white space and a comment comes after `at` on its line, and another line does. */
function endsLine(chars: readonly string[], at: number): boolean {
    let past = at;
    while (chars[past] === ' ' || chars[past] === '\t') {
        past++;
    }
    const next = chars[past];
    return next === '#' || next === '\n' || next === '\r';
}

/** `at`, where a line starts, moved past the lines from there on that hold a comment, deeper than `deep`. */
function pastComments(chars: readonly string[], at: number, deep: number): number {
    let past = at;
    for (;;) {
        let first = past;
        while (chars[first] === ' ') {
            first++;
        }
        const margin = first - past;
        while (chars[first] === ' ' || chars[first] === '\t') {
            first++;
        }
        if (margin <= deep || chars[first] !== '#') {
            return past;
        }
        past = afterLine(chars, first);
    }
}

/** `at`, where a line starts, moved up over the lines right above it that hold a comment alone. */
function above(chars: readonly string[], at: number): number {
    const lines = chars
        .slice(0, at)
        .join('')
        .split(/(?<=\n|\r(?!\n))/u);
    let first = at;
    for (const line of lines.reverse()) {
        // A byte order mark that starts the text is no part of its first line.
        const written = line.startsWith('\ufeff') ? line.slice(1) : line;
        if (!/^[ \t]*#/u.test(written)) {
            break;
        }
        first -= Array.from(written).length;
    }
    return first;
}
