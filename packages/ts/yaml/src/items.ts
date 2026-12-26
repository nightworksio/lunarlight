// An item of a sequence added or taken out, with every other character of the text as it was, as the
// Rust crate's `edit::items` edits one.
//
// In a block sequence an item is a line of its own, its `-` at the column of the others. It goes
// right after the lines of the item before it, and after the comments written deeper than the `-`
// straight below them, which are that item's. So a comment above an item stays above it, and an
// item added first goes above the comment that stands right above the first. In brackets an item
// goes right before the one whose index it takes, or after the last, on the same line, or on one of
// its own where the items beside it are.
//
// The text that would be written is read again, and it is handed back only where it says what the
// old one did but for the one item. Where it does not, as where a comment left behind would be read
// as a line of the block above it, the edit is refused as `layout`.

import { wellFormed } from '@nightworksio/lunarlight-bytes';

import {
    afterDash,
    afterLine,
    column,
    index as indexOf,
    lineEnd,
    opening,
    opensFlow,
    parsed,
    refusal,
    scalarEnd,
    unindented,
} from './edit.ts';
import type { YamlError } from './error.ts';
import type { Event } from './parser.ts';
import { BLANKS, blanks, own } from './properties.ts';
import { Options, read } from './read.ts';
import { type Scalar, scalar } from './spell.ts';
import type { ScalarStyle, Span } from './tokens.ts';

/**
 * `text` with `value` added as an item after the last of the sequence at `path`: a line of its own at
 * the column of the others, or in the brackets they stand in.
 *
 * @throws {YamlError} whatever {@link read} refuses the text for; `no_path` where a key or an index
 * on the path is not there, `mismatch` where the path steps into a scalar, names an item by what is
 * no index or names what is no sequence, `shared` where it reaches the sequence through an alias or
 * an anchor, and `layout` where the item cannot be written there with every other value as it is;
 * and the bounds over the text that would be written
 */
export function push(
    text: string,
    path: readonly string[],
    value: Scalar,
    options: Options = new Options(),
): string {
    return added(text, path, undefined, value, options);
}

/**
 * `text` with `value` added to the sequence at `path` as its item at `index`, from 0, before the one
 * that has it. The number of its items is the index after its last.
 *
 * @throws {YamlError} as {@link push}, and `no_path` where `index` is none of those
 */
export function insertAt(
    text: string,
    path: readonly string[],
    index: number,
    value: Scalar,
    options: Options = new Options(),
): string {
    return added(text, path, index, value, options);
}

/**
 * `text` without the item at `index`, from 0, of the sequence at `path`, whatever the item is.
 *
 * It takes its own lines, and a comment at the end of the last of them. Every other comment and
 * every blank line stays, and `[]` is left of a block sequence whose last item goes.
 *
 * @throws {YamlError} as {@link push}, `no_path` where the sequence has no such item, and `shared`
 * where the item holds an anchor, which an alias elsewhere may name
 */
export function removeAt(
    text: string,
    path: readonly string[],
    index: number,
    options: Options = new Options(),
): string {
    const list = new List(text, path, options);
    const item = list.items[index];
    if (item === undefined) {
        throw list.refused('no_path');
    }
    const shared = list.events.slice(item.first, item.past).find(({ event }) => anchored(event));
    if (shared !== undefined) {
        throw refusal('shared', list.chars, shared.start);
    }
    const kept = said(list.events).toSpliced(item.first, item.past - item.first);
    return list.written(list.without(index), kept);
}

/** `text` with `value` added at `index` of the sequence at `path`, or after its last item. */
function added(
    text: string,
    path: readonly string[],
    index: number | undefined,
    value: Scalar,
    options: Options,
): string {
    const list = new List(text, path, options);
    const count = list.items.length;
    const at = index ?? count;
    if (!Number.isInteger(at) || at < 0 || at > count) {
        throw list.refused('no_path');
    }
    // An unpaired surrogate is written as the U+FFFD that UTF-8 holds in its place.
    const held = typeof value === 'string' ? wellFormed(value) : value;
    const spelled = scalar(held, undefined, list.open !== undefined, options.quoting());
    const fresh: Event = {
        kind: 'Scalar',
        text: typeof held === 'string' ? held : spelled,
        style: QUOTED.get(spelled.charAt(0)) ?? 'plain',
        anchor: 0,
        tagged: false,
    };
    // It comes before the next item's first event, or the sequence's end.
    const place = list.items[at]?.first ?? list.end;
    const wanted = said(list.events).toSpliced(place, 0, JSON.stringify(fresh));
    return list.written(list.with(at, spelled), wanted);
}

/** The style of a scalar by what it starts with, where it is in quotes. */
const QUOTED: ReadonlyMap<string, ScalarStyle> = new Map<string, ScalarStyle>([
    ["'", 'single'],
    ['"', 'double'],
]);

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

/** An event of the parser, and where it starts. */
interface Read {
    readonly event: Event;
    readonly start: number;
}

/** What each of `events` says, wherever it is. */
function said(events: readonly Read[]): string[] {
    // Every event of a kind is made with its fields in one order.
    return events.map(({ event }) => JSON.stringify(event));
}

/** Where what a text says ends, and the same past the blank lines a block may read as its own. */
type Reach = readonly [last: number, tail: number];

/** A value of a text, or the text itself, which holds the document's own value as its only item. */
class Value {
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

/** Where the bracket of the collection at `span` is, where it opens with one. */
function bracketOf(chars: readonly string[], { start, end }: Span): number | undefined {
    return opensFlow(chars, start.index, end.index) ? own(chars, start.index) : undefined;
}

/** What `chars` reads as, up to what the parser refuses: its events, and its values as a tree. */
function tree(chars: readonly string[]): readonly [Read[], Value] {
    const text = new Value({ kind: 'SequenceStart', anchor: 0 }, 0, 0, 0);
    const events: Read[] = [];
    let open = text;
    let reach = text.reach;
    for (const [event, span] of parsed(chars)) {
        const start = span.start.index;
        const first = events.length;
        events.push({ event, start });
        if (event.kind === 'SequenceEnd' || event.kind === 'MappingEnd') {
            reach = open.ended(first, start, reach);
            open = open.holder;
        } else if ('anchor' in event) {
            const value = new Value(event, start, reach[0], first, open, bracketOf(chars, span));
            reach = reached(chars, event, span, value) ?? reach;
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
 * Where `event`, that of `value`, which is at `span`, ends by what it says. Nothing for a collection,
 * which ends as its last event does, and for a scalar that is no character of its own.
 */
function reached(
    chars: readonly string[],
    event: Event,
    span: Span,
    value: Value,
): Reach | undefined {
    const [start, end] = [span.start.index, span.end.index];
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

    /** The sequence at `path` of `text`. */
    constructor(text: string, path: readonly string[], options: Options) {
        read(text, options);
        this.chars = Array.from(text);
        this.#options = options;
        const [events, whole] = tree(this.chars);
        let value = whole;
        // The document's own value is the first the text holds.
        for (const step of ['0', ...path]) {
            const next = stepIn(value, step);
            if (typeof next === 'string') {
                throw refusal(next, this.chars, value.start);
            }
            value = next;
        }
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
    refused(reason: 'no_path' | 'layout'): YamlError {
        return refusal(reason, this.chars, this.#value.start);
    }

    /** The text with `cuts` made, where it says what `wanted` does, as {@link said} has it. */
    written(cuts: readonly Cut[], wanted: readonly string[]): string {
        const text = applied(this.chars, cuts);
        const [events] = tree(Array.from(text));
        if (JSON.stringify(said(events)) !== JSON.stringify(wanted)) {
            throw this.refused('layout');
        }
        read(text, this.#options);
        return text;
    }

    /** The cuts that write `spelled` as the item at `index`. */
    with(index: number, spelled: string): readonly Cut[] {
        if (this.open === undefined) {
            return this.#withALine(index, spelled);
        }
        const [items, close] = this.#inBrackets(this.open);
        return this.#withInBrackets(this.open, close, items, index, spelled);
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

    /**
     * Where `item` ends, which starts no earlier than `least`, and where the blank lines after it do:
     * a value written as nothing ends past the `:` before it.
     */
    #ends(item: Value, least: number): Reach {
        const [last, tail] = item.reach;
        const said = Math.max(last, least);
        const next = blanks(this.chars, said);
        const end = this.chars[next] === ':' ? next + 1 : said;
        return [end, Math.max(tail, end)];
    }

    /** Each item of a block sequence, by its `-`: none where one is not found. */
    #inLines(): Line[] {
        let before = this.#member ? this.#pastColon() : this.#value.start;
        const placed = this.items.map((item) => {
            const start = blanks(this.chars, before);
            const [end, tail] = this.#ends(item, start + 1);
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
            const [end] = this.#ends(item, start);
            const next = blanks(this.chars, end);
            const comma = this.chars[next] === ',' ? next : undefined;
            before = comma === undefined ? end : comma + 1;
            return { start, comma, past: before };
        });
        return [placed, blanks(this.chars, before)];
    }

    /** The cut that writes `spelled` as a line of a block sequence. */
    #withALine(index: number, spelled: string): readonly Cut[] {
        const { chars } = this;
        const placed = this.#inLines();
        const [first] = placed;
        if (first === undefined) {
            return [];
        }
        const deep = column(chars, first.start);
        const margin = ' '.repeat(deep);
        const end = lineEnd(chars);
        const before = placed[index - 1];
        if (before !== undefined) {
            const past = pastComments(chars, afterLine(chars, before.tail), deep);
            const [from, to, lead] = opening(chars, past);
            return [[from, to, `${lead}${margin}- ${spelled}${end}`]];
        }
        const line = first.start - deep;
        if (isSpaces(chars.slice(line, first.start))) {
            const at = above(chars, line);
            return [[at, at, `${margin}- ${spelled}${end}`]];
        }
        return [[first.start, first.start, `- ${spelled}${end}${margin}`]];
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
        const index = indexOf(step);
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
    const deeper = ' '.repeat(deep + 1);
    const comments = new RegExp(String.raw`^(?:${deeper}[ \t]*#[^\r\n]*(?:\r\n?|\n|$))+`);
    const [found = ''] = comments.exec(chars.slice(at).join('')) ?? [];
    return at + Array.from(found).length;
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
