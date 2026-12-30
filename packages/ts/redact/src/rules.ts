// Where in a text the rules match, and writing it without what they matched.

import { debugQuoted, isWellFormed, joined, same, utf8 } from '@nightworksio/lunarlight-shared';

import {
    type Open,
    FULL,
    LONGEST_EDGE,
    RUN,
    bodyEnd,
    bodyIn,
    bodyStart,
    firstEnd,
    keepsKey,
    keysIn,
    lineOf,
    passed,
    wordCount,
} from './block.ts';
import { afterKey, previous, runStart } from './body.ts';
import { isBreak, isWithinLine, lines } from './breaks.ts';
import { anyOf, isBlank, noneOf } from './bytes.ts';
import { LONGEST_ESCAPE, MOST_PER_BYTE, quiet, readings } from './decoded.ts';
import { DRAWN, DRAWN_LENGTH, type MarkerKey, drawnAt } from './drawn.ts';
import { RuleError } from './error.ts';
import { Exact } from './exact.ts';
import { type Below, fieldsIn, partOf, took } from './fields.ts';
import { Filter } from './filter.ts';
import { type Entry, isSetting, position } from './keys.ts';
import { shownBy } from './named.ts';
import { type Report, count } from './report.ts';
import { type Range, back, firstOf } from './scan.ts';
import type { Compiled } from './shape.ts';
import { Places as Held, Spared } from './spared.ts';
import {
    type LeftOpen,
    type Mark,
    Places,
    type Shown,
    type Taken,
    type Value,
    longest,
    shownWith,
} from './taken.ts';

/**
 * The order of the rule for a line too long to be read whole. Before every other, so that where
 * such a line begins nothing else is counted for it.
 */
export const OVERLONG = 0;

/**
 * The order of the marker, which is found like a known value and written back as it was. The known
 * values follow it, then the keys, then the shapes.
 */
const MARKER = 1;

/**
 * How many times a text is read. A reading that removes something may leave something for the next,
 * and this is what keeps a text from being read once for everything in it. Few texts need a second.
 */
export const READINGS = 8;

/**
 * The most lines a stream holds back for an end still to come: those one end runs back over, and as
 * many again above an end that stands among them.
 */
const MOST_HELD = 2 * RUN;

/**
 * The most bytes of the lines of a body a stream holds for an end still to come: as many lines as
 * it holds, each four times as long as PEM writes one, which leaves room for what a log writes
 * before it. It bounds what is held and never what is shown: a line of a body above that is let go
 * of with the marker in place of its word, as an end may still run back over it.
 */
export const MOST_HELD_BYTES = 65_536;

/**
 * The fewest bytes a marker has. A shorter one is a sign text is full of, `*` or `-`, which a known
 * value holds more often than not, and a reader searching a log for it finds everywhere.
 */
export const SHORTEST_MARKER = 3;

const isSpace = anyOf(' \t');
const isWord = noneOf(' \t');

/** Something a rule matched, and the order of the rule. */
export interface Span {
    readonly start: number;
    readonly end: number;
    readonly order: number;
    /**
     * Whether it goes on from a span that ends where it starts, and needs no marker of its own.
     */
    readonly joins?: boolean;
    /** The quote its marker is written between, where it stands for exactly this span. */
    readonly quote?: Range;
    /**
     * Whether it is a part of a value alone: the line a private key goes on past, or one that is left
     * after the last reading. No marker is drawn from it.
     */
    readonly part?: boolean;
}

/** What a line leaves to the next one, which is all that is remembered of it. */
export interface Carried {
    /** The private key that has begun and not ended. */
    open?: Open | undefined;
    /** The key whose value is the lines below it. */
    below?: Below | undefined;
    /**
     * Whether the text was read before. A key at the margin was at the margin then, and what is
     * read again may start within a line.
     */
    readonly again?: boolean;
}

/**
 * What a stream has looked for in what it holds, so that what arrives is looked through once, and
 * not again for each line let go of while it is held. A whole text is looked through once, and
 * starts with nothing.
 */
export class Looked {
    /** Each text the automaton found, and where. */
    found: { readonly which: number; readonly range: Range }[] = [];
    /** How much of what is held the automaton has read. */
    read = 0;
    /** Where the first line begins that is not known yet to end no private key. */
    ended = 0;
    /** What each line read for a body still to come is to it, by where the line after it begins. */
    above: [number, Above][] = [];

    /**
     * Forgets the first `length` bytes of what is held, as they are let go of: what starts within
     * them, and where the rest is moves up by them.
     */
    forget(length: number): void {
        this.found = this.found
            .filter(({ range: [start] }) => start >= length)
            .map(({ which, range: [start, end] }) => ({
                which,
                range: [start - length, end - length],
            }));
        this.above = this.above
            .filter(([, { start }]) => start >= length)
            .map(([next, above]) => [next - length, { ...above, start: above.start - length }]);
        this.read = Math.max(this.read - length, 0);
        this.ended = Math.max(this.ended - length, 0);
    }
}

/**
 * What a line above an end still to come is to the body the end may run back over: where it begins,
 * and its last word where the line can be one of a body.
 */
interface Above {
    readonly start: number;
    readonly word?: {
        /**
         * How long it is, with a byte more where a word stands right before it: a marker may be
         * written between quotes, and the one after it is of the word then.
         */
        readonly length: number;
        /** Where it begins in its line. */
        readonly at: number;
        /** Whether a word stands right before it, with no space between. */
        readonly isTop: boolean;
        /** Whether the end of a key stands before it. */
        readonly isEnd: boolean;
        /** Whether a key begins in the line and goes on past it. */
        readonly keeps: boolean;
    };
}

/** A secret that this process holds, its value and name written out, as a `Secret` holds them. */
export interface Known {
    readonly value: string;
    /** What a report calls it. */
    readonly name?: string | undefined;
}

/** The rules: the marker, the known values, the keys and the shapes, and what is spared them. */
export class Rules {
    readonly marker: string;
    /**
     * Whether a line is read whole or not at all, which is so when there are shapes or keys, as a
     * pattern has no length to hold back, and when values are handed, as whether one stands alone
     * is said by the bytes on either side of it, and a line's start has none before it however the
     * text was cut.
     */
    readonly byLine: boolean;
    /** How much to keep of the end of a line that is too long. */
    readonly kept: number;
    readonly #marker: Uint8Array;
    /** How each known value is shown, by its place among them. */
    readonly #shown: readonly Shown[];
    readonly #keys: readonly Entry[];
    readonly #shapes: readonly Compiled[];
    /** Whether a line may have one of the shapes. */
    readonly #filter: Filter;
    /** The marker, the known values, the named markers, and what a drawn marker begins with. */
    readonly #exact: Exact;
    /** How many bytes the longest of those has. */
    readonly #longest: number;
    /** Which of those is what a drawn marker begins with, where markers are drawn. */
    readonly #drawn: number | undefined;
    /** How many known values there are. */
    readonly #known: number;
    /** What a report calls each rule, by its order. A marker that was there is none. */
    readonly #names: readonly (string | undefined)[];
    readonly #firstKey: number;
    readonly #firstShape: number;
    /**
     * How many bytes at the end of an unfinished text may belong to a known value, or to a marker
     * that keeps one from counting.
     */
    readonly #reach: number;
    /** The references and the values handed, which no key or shape takes. */
    readonly #spared: Spared;
    /** The key markers are drawn with, where they are. */
    readonly #key: MarkerKey | undefined;

    /**
     * The rules over `known`, `keys` and `shapes`, writing `marker`, and for a known value of a name
     * that is shown, where they are `named`, the marker that names it. A name under one of
     * `references` says where a secret lives, where they are given, and each of `handed` is left
     * where it stands alone. Each marker is drawn from its value with `key`, where that is given.
     *
     * @throws {@link RuleError} where the marker cannot stand for a credential.
     */
    constructor(
        marker: string,
        known: readonly Known[],
        keys: readonly Entry[],
        shapes: readonly Compiled[],
        named: boolean,
        spared: Spared,
        key?: MarkerKey,
    ) {
        // A blank value is left out, as a credential that was never set: looked for, it would be
        // found between every two letters.
        const set = known.filter(({ value }) => !isBlank(value));
        const { walls, shown } = named ? shownBy(set) : { walls: [], shown: [] };
        const drawn = key === undefined ? [] : [utf8(DRAWN)];
        this.#marker = utf8(marker);
        const others = [...walls, ...drawn];
        if (!standsAlone(marker) || others.some((other) => beginsWithin(this.#marker, other))) {
            throw new RuleError(
                'marker',
                `${debugQuoted(marker)} cannot stand in place of a credential; use one line of text, ${SHORTEST_MARKER} bytes or more, that does not end the way it or another marker begins, such as [REDACTED]`,
            );
        }
        const values = set.map(({ value }) => utf8(value));
        this.marker = marker;
        this.#shown = shown;
        this.#known = set.length;
        this.#keys = keys;
        this.#shapes = shapes;
        // A body that begins with no line before it is a private key's as well.
        const block = shapes.some((shape) => shape.isBlock) ? [bodyStart] : [];
        this.#filter = new Filter([...shapes.map(({ pattern }) => pattern), ...block]);
        this.#key = key;
        const patterns = [this.#marker, ...values, ...walls, ...drawn];
        this.#exact = new Exact(patterns);
        this.#longest = patterns.reduce((most, { length }) => Math.max(most, length), 0);
        this.#drawn = key && 1 + values.length + walls.length;
        this.#names = [
            'overlong',
            undefined,
            ...set.map(({ name }) => (name === undefined ? 'known' : `known:${name}`)),
            ...keys.map(({ written }) => `key:${written}`),
            ...shapes.map(({ name }) => `shape:${name}`),
        ];
        this.#firstShape = this.#names.length - shapes.length;
        this.#firstKey = this.#firstShape - keys.length;
        this.#spared = spared;
        this.byLine = shapes.length > 0 || keys.length > 0 || spared.hands;
        // A stream that reads by lines lets go at the end of one, and only a value of several lines
        // can lie across one. A named marker is as much a wall as the marker is. Read by its bytes,
        // a value may be escaped, which writes a byte in as many as six, and an escape that ends
        // within reach is read whole.
        const across = this.byLine ? values.filter((value) => value.some(isBreak)) : values;
        const wall = walls.reduce(
            (most, { length }) => Math.max(most, length),
            Math.max(this.#marker.length, key === undefined ? 0 : DRAWN_LENGTH),
        );
        const written = ({ length }: Uint8Array): number =>
            this.byLine ? length : length * MOST_PER_BYTE + LONGEST_ESCAPE;
        this.#reach = across.reduce((reach, value) => Math.max(reach, written(value) + wall), 0);
        this.kept = Math.max(this.#reach, LONGEST_EDGE);
    }

    /** The name of the rule for what is under `key`, if there is one. */
    key(key: string): string | undefined {
        const found = position(this.#keys, key);
        return found < 0 ? undefined : this.#names[this.#firstKey + found];
    }

    /** What a report calls the rule of `order`, which is not the marker's. */
    name(order: number): string {
        return String(this.#names[order]);
    }

    /** The marker of `value`, a text a document holds: drawn from it, where markers are. */
    markerOf(value: string): string {
        return this.#key?.marker(utf8(value)) ?? this.marker;
    }

    /** Whether `value`, a text a document holds, is a marker already. */
    isMarker(value: string): boolean {
        return (
            value === this.marker ||
            (this.#key !== undefined &&
                value.length === DRAWN_LENGTH &&
                drawnAt(utf8(value), 0) !== undefined)
        );
    }

    /** Whether `key` is one of the settings' keys, whose value goes whatever it says. */
    setting(key: string): boolean {
        return isSetting(this.#keys, key);
    }

    /**
     * Changes what is `carried` for `text`, which is of a line too long to be read, and which begins
     * before `text` where it is `cut`.
     */
    passed(text: Uint8Array, cut: boolean | undefined, carried: Carried): void {
        if (this.#shapes.some((shape) => shape.isBlock)) {
            carried.open = passed(text, cut, carried.open);
        }
    }

    /**
     * How much of an unfinished `text` no later text can change the answer for. Its first line ends
     * at `ended`, so nothing before that is looked at, and its last break is just before `broken`, so
     * that a long last line is not looked through again for each piece of it.
     *
     * Read by its bytes, a text is let go of between two escapes, where what is after reads alone
     * as it does in the whole.
     */
    settled(text: Uint8Array, ended: number, broken: number): number {
        const seen = Math.max(text.length - this.#reach, 0);
        if (!this.byLine) {
            return quiet(text, seen);
        }
        // Where the last break is in what is seen, the look back ends right at it.
        const end = back(text, isWithinLine, Math.min(seen, broken), ended);
        return end > ended ? end : 0;
    }

    /**
     * Where to let go of an unfinished `text` instead of at `until`, the start of a line: before each
     * line that the end of a private key may run back over in some reading, an end that is still to
     * come or one that stands in a line that is held.
     *
     * One rule says which those are. A reading takes the front off a word at most, and leaves a
     * marker there, over which no end runs back. So the lines an end reaches in any reading each end
     * as a line of a body does as they arrived, up to the first whose word has more before it. That
     * is asked of the text as it is, and of no rule: what the readings take need not be known.
     *
     * Two things are told from it. What the first reading takes as a key that was open before
     * `text`, as `carried` says, is gone whole. And no more than twice the lines of one end are
     * held: {@link spans} reads the ends in what is held with what is let go of before them.
     *
     * No more than {@link MOST_HELD_BYTES} of them are held either. Of a line that would be held
     * past that, and of each above it that an end may still run back over, the word is put in
     * `standIn`, for the marker to be written in its place: what bounds what is held does not
     * decide what is shown. What each line is to a body is `looked` up, so a line is read for it
     * once however long it is held.
     */
    heldBack(
        text: Uint8Array,
        until: number,
        carried: Carried | undefined,
        looked: Looked = new Looked(),
        standIn: Range[] = [],
    ): number {
        if (!this.#shapes.some((shape) => shape.isBlock)) {
            return until;
        }
        const floor = this.#afterKey(text.subarray(0, until), carried?.open);
        let held = until;
        let next = until;
        // How many lines more the ends below may run back over, and whether the next is the nearest
        // to one of them, which alone may be short.
        let left = RUN;
        let isNearest = true;
        // The words of the lines walked over above the last one held, which stand in for themselves
        // once one is too many bytes to hold.
        let above: Range[] = [];
        let isOver = false;
        for (let taken = 0; taken < MOST_HELD && left > 0; taken++) {
            const { start, word } = aboveHeld(text, floor, next, looked);
            if (word === undefined) {
                break;
            }
            const isFull = word.length >= FULL;
            if (!(isFull || isNearest) || word.keeps) {
                break;
            }
            const from = start + word.at;
            above.push([from, from + word.length - Number(word.isTop)]);
            isOver ||= isFull && until - start > MOST_HELD_BYTES;
            if (isFull && !isOver) {
                held = start;
                above = [];
            }
            left = word.isTop ? 0 : left - 1;
            if (word.isEnd) {
                left = RUN;
            }
            isNearest = word.isEnd;
            next = start;
        }
        if (isOver) {
            standIn.push(...above.reverse());
        }
        return held;
    }

    /**
     * Where the lines of the key that is `open` before `text` end, as {@link afterKey} reads them, or
     * the line of the first marker, as no key goes on past one.
     */
    #afterKey(text: Uint8Array, open: Open | undefined): number {
        if (!open) {
            return 0;
        }
        const { markers } = this.#exactly(text);
        const wall = markers.reduce((first, [start]) => Math.min(first, start), text.length);
        return afterKey(text.subarray(0, back(text, isWithinLine, wall)), open);
    }

    /**
     * Everything the rules match in `text` that starts before `until`.
     *
     * The known values are looked for as they overlap, because the end of one may be the start of
     * another, and the leftmost alone would leave the rest of the second; and in each line as it
     * reads decoded, as well as as it is.
     *
     * `carried` is what the line before `text` left it and, after, what the line before `until`
     * leaves. The lines in `unread` are too long to be read, and where `text` is `cut`, the first of
     * them began before it.
     *
     * Of the lines from `until` on, the ends of private keys are read: one runs back over lines
     * before `until`, which do not wait for it.
     */
    spans(
        text: Uint8Array,
        until: number,
        carried: Carried,
        unread: readonly Range[] = [],
        cut?: boolean,
        looked: Looked = new Looked(),
    ): Span[] {
        const { known, markers } = this.#exactly(text, looked);
        // A known value may be escaped, as a URL, a form or JSON writes it.
        known.push(...this.#decoded(text, known));
        // A marker of one's own may share text with a named one. Where two walls do, they are one.
        // A known value that holds a marker whole goes with it, or a secret with the marker in it
        // would be shown; one that holds a part of one is a value the wall cuts.
        const apart = together(markers);
        const spans = known.filter(
            ({ start, end }) => start < until && holdsWhole(apart, start, end),
        );
        const walls = apart.filter(([start]) => start < until);
        if (this.byLine) {
            let from = 0;
            for (const [start, end] of walls) {
                // In a line that is not read, a marker is text like the rest of it.
                if (!meets(unread, start, start + 1)) {
                    this.#read(text, [from, start], carried, unread, cut, spans);
                    from = end;
                    carried.open = undefined;
                    carried.below = undefined;
                }
            }
            const floor = this.#read(text, [from, until], carried, unread, cut, spans);
            const [wall = text.length] = apart.find(([start]) => start >= until) ?? [];
            for (const span of this.#endsAfter(text, floor, [until, wall], unread, looked)) {
                spans.push(span);
            }
        }
        return [
            ...this.#spare(text, spans),
            ...walls.map(([start, end]) => ({ start, end, order: MARKER })),
        ];
    }

    /**
     * The private keys that begin before `until` and end in a line from there on, before `wall`, the
     * marker that is next. An end below a line that is of no body runs back over nothing above that
     * line, so what it finds begins after `until`, and is none of them.
     *
     * The lines before where `looked` says are known to end no key, as they were read for one while
     * they were held, and are not read again. It is moved past each line that has ended and is
     * known so.
     */
    #endsAfter(
        text: Uint8Array,
        floor: number,
        [until, wall]: Range,
        unread: readonly Range[],
        looked: Looked,
    ): Span[] {
        const spans: Span[] = [];
        let isKnown = true;
        const from = Math.min(Math.max(looked.ended, until), wall);
        for (const [start, end] of lines(text, from, wall)) {
            // A line that is not read ends no key, and no end runs back over it.
            if (meets(unread, start, start + 1)) {
                break;
            }
            const isEnd = this.#runBack(text, floor, [start, end], unread, spans);
            isKnown = isKnown && !isEnd && end < wall && isBreak(text[end]);
            if (isKnown) {
                looked.ended = end + 1;
            }
        }
        return spans.filter(({ start }) => meets([[0, until]], start, start + 1));
    }

    /**
     * The known values and the markers in `text`, also where they overlap, as `looked` has them:
     * what it found before, and what is in what it has not read, with as much before that as a text
     * the automaton looks for can lie across.
     */
    #exactly(text: Uint8Array, looked: Looked = new Looked()): { known: Span[]; markers: Range[] } {
        const read = Math.min(looked.read, text.length);
        const from = Math.max(read - this.#longest + 1, 0);
        for (const { which, range } of this.#exact.found(text.subarray(from))) {
            if (from + range[1] > read) {
                looked.found.push({ which, range: [from + range[0], from + range[1]] });
            }
        }
        looked.read = text.length;
        const known: Span[] = [];
        const markers: Range[] = [];
        for (const { which, range } of looked.found) {
            // Of a drawn marker the beginning alone is looked for, and the rest is read here.
            const marker = which === this.#drawn ? drawnAt(text, range[0]) : range;
            if (which >= 1 && which <= this.#known) {
                known.push({ start: range[0], end: range[1], order: MARKER + which });
            } else if (marker !== undefined) {
                markers.push(marker);
            }
        }
        return { known, markers };
    }

    /**
     * The known values that the lines of `text` hold escaped, each where it was read from, and none
     * that is among `found` already.
     */
    #decoded(text: Uint8Array, found: readonly Span[]): Span[] {
        if (this.#known === 0) {
            return [];
        }
        const placed = ({ start, end, order }: Span): string => `${start}:${end}:${order}`;
        const seen = new Set(found.map(placed));
        const spans: Span[] = [];
        for (const [first, last] of lines(text, 0, text.length)) {
            for (const { bytes, from } of readings(text.subarray(first, last))) {
                for (const { which, range } of this.#exact.found(bytes)) {
                    const head = from[range[0]];
                    const tail = from[range[1] - 1];
                    if (head && tail && which >= 1 && which <= this.#known) {
                        const span = {
                            start: first + head[0],
                            end: first + tail[1],
                            order: MARKER + which,
                        };
                        if (!seen.has(placed(span))) {
                            seen.add(placed(span));
                            spans.push(span);
                        }
                    }
                }
            }
        }
        return spans;
    }

    /**
     * `spans` without what is within a value handed that stands alone in `text`, and what a key or
     * a shape took within a marker that names a secret. A known value is a secret beside a name, so
     * only a value handed spares one.
     */
    #spare(text: Uint8Array, spans: readonly Span[]): Span[] {
        const handed = new Held(this.#spared.handedIn(text));
        const named = new Held(this.#spared.names(text));
        return spans.filter(
            ({ start, end, order }) =>
                order === OVERLONG ||
                !(
                    handed.hold([start, end]) ||
                    (order >= this.#firstKey && named.hold([start, end]))
                ),
        );
    }

    /** Whether `value`, under `key` in a document, is left whole by the key's rule, as it is spared. */
    spares(key: string, value: string): boolean {
        return this.#spared.spares(key, value);
    }

    /**
     * Where a text is cut instead of at `at`, which is within one of `spans` where the two differ:
     * where it starts. What matters is a marker that was there, which is read again whole. A value
     * found across `at` is written whole either way, and shares no text with such a marker.
     *
     * A span is asked whether it meets what comes from `at` on, as {@link meets} asks of a marker,
     * and not whether its end is past `at`: one that ends at `at` is written whole whether it is
     * cut there or at its start, so an end compared here would be a step no answer tells apart.
     */
    static cut(spans: readonly Span[], at: number): number {
        return spans.find(({ start, end }) => meets([[start, end]], at, Infinity))?.start ?? at;
    }

    /**
     * Adds what the keys and the shapes match within a piece of `text`, line by line. Where `text` is
     * `cut`, the line it starts with began before it.
     *
     * It answers where the lines of a key that was open end, as an end with no beginning runs back
     * over none of them: they are its own.
     */
    #read(
        text: Uint8Array,
        [from, to]: Range,
        carried: Carried,
        unread: readonly Range[],
        cut: boolean | undefined,
        spans: Span[],
    ): number {
        let floor = from;
        for (const [start, end] of lines(text, from, to)) {
            // A line within a key goes with its break, or a stream could not let go of the break
            // before it has seen the next line.
            const whole = Math.min(to, end + 1);
            const line = text.subarray(start, end);
            if (meets(unread, start, start + 1)) {
                this.passed(line, start === 0 && cut, carried);
                if (carried.open) {
                    spans.push({ start: end, end: whole, order: OVERLONG, joins: true });
                }
                continue;
            }
            // A line of the key that is open ends none that runs back; any other line may.
            if (goOn(line, start, whole, carried, spans)) {
                floor = whole;
            } else {
                this.#runBack(text, floor, [start, end], unread, spans);
            }
            if (line.length > 0) {
                this.#fields(text, [start, end], carried, spans);
            }
            if (this.#filter.test(line)) {
                this.#shaped(line, start, whole, carried, spans);
            }
        }
        return floor;
    }

    /**
     * Adds the private key that ends in a line of `text` that is of no key open before it: the lines
     * of its body right above it, after `floor`, and its end. Answers whether an end stands in the
     * line, which nothing else can add to: whatever is above it, it is the same line.
     */
    #runBack(
        text: Uint8Array,
        floor: number,
        [start, end]: Range,
        unread: readonly Range[],
        spans: Span[],
    ): boolean {
        const index = this.#shapes.findIndex((shape) => shape.isBlock);
        const last = index < 0 ? undefined : firstEnd(text.subarray(start, end));
        if (!last) {
            return false;
        }
        const before = wordCount(text.subarray(start, start + last[0]));
        const first = runStart(text, floor, start, ([from, to]) =>
            meets(unread, from, from + 1) ? undefined : bodyIn(text.subarray(from, to), before),
        );
        if (first !== undefined) {
            spans.push({ start: first, end: start + last[1], order: this.#firstShape + index });
        }
        return true;
    }

    /** Adds what is under a key in a line. */
    #fields(text: Uint8Array, [start, end]: Range, carried: Carried, spans: Span[]): void {
        // Where a marker follows, the last word here was not the last of its line. Read as if it
        // were, each marker would uncover another one, and a line of nothing but keys would be read
        // once for every key.
        const isEnded = end === text.length || isBreak(text[end]);
        const line = text.subarray(start, isEnded ? back(text, isSpace, end, start) : end);
        const { found, below } = fieldsIn(line, this.#keys, this.#spared.references);
        const above = carried.below;
        if (above) {
            const value = partOf(above, line);
            if (!value) {
                carried.below = undefined;
            } else if (value[1] > value[0]) {
                // A line past the most a value below is read over is `overlong`, and ends it.
                carried.below = took(above);
                if (carried.below) {
                    found.push({ key: above.key, value });
                } else {
                    spans.push({ start: start + value[0], end: start + value[1], order: OVERLONG });
                }
            }
        }
        // What is after a marker is not at the margin, whatever is before it.
        const isAtMargin = start === 0 || isBreak(text[start - 1]);
        if (isAtMargin && !carried.again) {
            carried.below ??= below;
        }
        for (const { key, value, quote } of found) {
            const order = this.#firstKey + key;
            const span: Span = { start: start + value[0], end: start + value[1], order };
            spans.push(quote ? { ...span, quote: [start + quote[0], start + quote[1]] } : span);
        }
    }

    /** Adds what has a shape in a line. */
    #shaped(line: Uint8Array, start: number, whole: number, carried: Carried, spans: Span[]): void {
        for (const [index, shape] of this.#shapes.entries()) {
            const order = this.#firstShape + index;
            if (!shape.isBlock) {
                for (const [from, to] of shape.found(line)) {
                    spans.push({ start: start + from, end: start + to, order });
                }
                continue;
            }
            const { found, open } = keysIn(line);
            if (found.length > 0) {
                carried.open = open;
            }
            for (const [at, [from, to]] of found.entries()) {
                const isOpen = open !== undefined && at === found.length - 1;
                const end = isOpen ? whole : start + to;
                spans.push({ start: start + from, end, order, part: isOpen });
            }
        }
    }

    /**
     * Writes a part of `text` to `out`, with a marker in place of each span, and one for spans that
     * overlap. What comes before the part is already answered for, by a marker written earlier.
     *
     * A marker whose name hangs on what comes after the part is not written: it is left open, for the
     * part after this one, and so is what was left `open` before this one the first of its markers.
     *
     * Answers how far past the part the last marker stands for, and the one left open.
     */
    write(
        text: Uint8Array,
        [from, to]: Range,
        spans: readonly Span[],
        open: LeftOpen | undefined,
        out: Uint8Array[],
        report: Report,
    ): { readonly covered: number; readonly open: LeftOpen | undefined } {
        const found = marked(spans, from, (order) => this.#shownAs(order), open);
        const covered = Math.max(found.covered - to, 0);
        const last = leftOpen(found, to);
        if (last === undefined) {
            this.#writeMarks(text, to, found, out, report);
            return { covered, open: undefined };
        }
        this.#writeMarks(text, last.start, found, out, report);
        const drawn = this.#written(text, { ...last, shown: 'plain' });
        return { covered, open: { ...last, shown: last.shown, drawn } };
    }

    /**
     * Where each part of what {@link write} writes of a part of `text`, with `spans` and the mark left
     * `open` before it, came from in `text`.
     */
    places(
        text: Uint8Array,
        [from, to]: Range,
        spans: readonly Span[],
        open: LeftOpen | undefined,
    ): Places {
        const found = marked(spans, from, (order) => this.#shownAs(order), open);
        const end = leftOpen(found, to)?.start ?? to;
        const places = new Places(end);
        this.#place(places, text, found, end);
        return places;
    }

    /**
     * Moves `places` on over a writing of what is `found` in `text`, up to `end`: what is before
     * where the writing starts is let go of, and each mark stands that much less far into it.
     */
    #place(places: Places, text: Uint8Array, found: Marked, end: number): void {
        const { from } = found;
        const back = ([start, stop]: Range): Range => [start - from, stop - from];
        const marks = found.marks.map((mark): Mark => ({
            ...mark,
            start: mark.start - from,
            end: mark.end - from,
            value: { ...mark.value, end: mark.value.end - from },
            ...(mark.quote === undefined ? {} : { quote: back(mark.quote) }),
        }));
        const part = text.subarray(from);
        places.after(from);
        places.read(marks, Math.max(end - from, 0), (mark) => this.#markerLength(part, mark));
    }

    /**
     * Writes the marker of a mark left open, which a line too long to be read is in as well. No name
     * is written, as none says what such a line holds.
     */
    close({ drawn, order }: LeftOpen, out: Uint8Array[], report: Report): void {
        out.push(drawn);
        this.#count(order, report);
    }

    /**
     * Writes `text` up to `to` to `out`, from where what is `found` starts to be written, with a
     * marker in place of each of its marks, and a marker that was there already written back as it
     * was.
     */
    #writeMarks(
        text: Uint8Array,
        to: number,
        found: Marked,
        out: Uint8Array[],
        report: Report,
    ): void {
        let written = found.from;
        for (const mark of found.marks) {
            out.push(text.subarray(written, mark.start));
            if (mark.taken) {
                const quote = mark.quote ? text.subarray(...mark.quote) : new Uint8Array();
                out.push(quote, this.#written(text, mark), quote);
            } else {
                out.push(text.subarray(mark.start, mark.end));
            }
            this.#count(mark.order, report);
            written = mark.end;
        }
        out.push(text.subarray(written, Math.max(written, to)));
    }

    /** Writes one marker, for the rule of `order`. */
    mark(order: number, out: Uint8Array[], report: Report): void {
        out.push(this.#marker);
        this.#count(order, report);
    }

    /** Counts one marker written for the rule of `order`. A marker that was there is no rule's. */
    #count(order: number, report: Report): void {
        const name = this.#names[order];
        if (name !== undefined) {
            count(report, name);
        }
    }

    /**
     * How a span of the rule of `order` shows in its marker: by its name where it is a known value
     * that is shown so. A line too long to be read holds more than a name could say.
     */
    #shownAs(order: number): Shown {
        return order === OVERLONG ? 'plain' : (this.#shown[order - MARKER - 1] ?? 'open');
    }

    /**
     * The marker a mark in `text` is written as: the one that names it, the one drawn from its value,
     * or the marker.
     */
    #written(text: Uint8Array, { start, shown, value, drawn }: Mark): Uint8Array {
        if (typeof shown !== 'string') {
            return shown;
        }
        if (drawn !== undefined) {
            return drawn;
        }
        return this.#key === undefined || value.part
            ? this.#marker
            : utf8(this.#key.marker(text.subarray(start, value.end)));
    }

    /**
     * `text`, which was read `before` so often, without what the rules match, or nothing where they
     * match nothing.
     *
     * Read again until nothing is left to remove. Few texts leave something for a second reading. A
     * shape of the caller's may: one that asks for the end of a line finds one where a marker
     * stands. What still has something in it after {@link READINGS} goes as a whole line, which
     * leaves nothing.
     */
    redacted(
        text: Uint8Array,
        before: number,
        report: Report,
        places?: Places,
    ): Uint8Array | undefined {
        let redacted: Uint8Array | undefined;
        for (let reading = before; reading <= READINGS; reading++) {
            const again = this.#reading(redacted ?? text, reading, report, places);
            if (!again) {
                break;
            }
            redacted = again;
        }
        return redacted;
    }

    /**
     * The ranges of `text` that each marker {@link redacted} writes in it stands for, in order, where
     * a rule took them, each with the order of the rule it is counted for. A marker that was there
     * already is none of them.
     */
    taken(text: Uint8Array): Taken[] {
        const places = new Places(text.length);
        this.redacted(text, 0, new Map(), places);
        return places.taken();
    }

    /**
     * `text` with each match replaced once, or the line it is in where it was read
     * {@link READINGS} times `before`, or nothing where there is none.
     */
    #reading(
        text: Uint8Array,
        before: number,
        report: Report,
        places: Places | undefined,
    ): Uint8Array | undefined {
        // A whole text is read from a margin each time, and a key at a margin whose value is below
        // it was at one the first time, when the lines below it were taken: they are markers now,
        // which end it. So what each reading starts with is nothing.
        const read = this.#readingMarked(text, before, {}, report);
        if (read !== undefined) {
            places?.read(read.found.marks, text.length, (mark) => this.#markerLength(text, mark));
        }
        return read?.out;
    }

    /**
     * As a reading of `text` that was read `before` times, where `text` goes on from lines that left
     * `carried`, and leaves it to the lines after it.
     */
    reading(
        text: Uint8Array,
        before: number,
        carried: Carried,
        report: Report,
        places?: Places,
    ): Uint8Array | undefined {
        const read = this.#readingMarked(text, before, carried, report);
        if (read !== undefined && places !== undefined) {
            this.#place(places, text, read.found, text.length);
        }
        return read?.out;
    }

    /** How many bytes the marker of a mark in `text` is written as, with the quote it is between. */
    #markerLength(text: Uint8Array, mark: Mark): number {
        const quote = mark.quote ? mark.quote[1] - mark.quote[0] : 0;
        return this.#written(text, mark).length + 2 * quote;
    }

    /** As {@link reading}, with where each marker it wrote stands in `text`. */
    #readingMarked(
        text: Uint8Array,
        before: number,
        carried: Carried,
        report: Report,
    ): { readonly out: Uint8Array; readonly found: Marked } | undefined {
        const spans = this.spans(text, text.length, carried);
        if (spans.every((span) => span.order === MARKER)) {
            return undefined;
        }
        const out: Uint8Array[] = [];
        // A whole line holds more than a name could say.
        const found =
            before === READINGS
                ? marked(wholeLines(text, spans), 0, () => 'plain')
                : marked(spans, 0, (order) => this.#shownAs(order));
        this.#writeMarks(text, text.length, found, out, report);
        return { out: joined(out), found };
    }
}

/** The markers that spans are written as. */
interface Marked {
    /**
     * Where the text starts to be written: past what a span that began before the part covers, as a
     * marker written earlier answers for it.
     */
    from: number;
    readonly marks: Mark[];
    /** How far the last mark, or a span before the part, stands for. */
    covered: number;
    /**
     * Whether the last mark goes on over the lines of a private key after the one the key begins on.
     * What is in those names it no more.
     */
    joined: boolean;
}

/**
 * Takes out the last mark of `found` where it goes on past `end` and is named, and so is not written
 * yet: a value of another name that starts further on and overlaps it would make it the plain marker.
 */
function leftOpen(found: Marked, end: number): (Mark & { readonly shown: Uint8Array }) | undefined {
    const last = found.marks.at(-1);
    if (
        found.covered <= end ||
        found.joined ||
        last === undefined ||
        typeof last.shown === 'string'
    ) {
        return undefined;
    }
    found.marks.pop();
    return { ...last, shown: last.shown };
}

/**
 * The markers `spans` are written as, in a part that starts at `from`. Spans that overlap, or that
 * join the one before, are one marker, shown as each span of it is by `shown`, the order of its rule,
 * but for what is on the lines of a private key after the one it begins on: a stream has written the
 * marker by then. A mark that the text before left `open` goes on from `from`.
 *
 * A marker is written between the quote of a span that asks for one where it stands for exactly that
 * span. Where it stands for more, what is around the span is gone with it, and so is what the quotes
 * were for.
 */
function marked(
    spans: readonly Span[],
    from: number,
    shown: (order: number) => Shown,
    open?: LeftOpen,
): Marked {
    // What follows the last break of a text is a line of nothing. Whether the key goes on there is
    // said by what comes after it.
    const sorted = spans
        .filter(({ start, end, joins }) => joins !== true || start !== end)
        .toSorted((one, other) => one.start - other.start || one.order - other.order);
    const marks: Mark[] = open === undefined ? [] : [{ ...open, start: from, end: from }];
    const found: Marked = { from, marks, covered: from, joined: false };
    // Where in this text the last mark starts: one left open, nowhere.
    let begun: number | undefined;
    // The quote that a span asks the last mark to be written between, and where that span ends.
    let quoted: Quoted | undefined;
    for (const span of sorted) {
        const { start, end, order, joins } = span;
        const taken = order !== MARKER;
        const starts = start > found.covered || (start === found.covered && joins !== true);
        if (found.marks.length === 0 && starts) {
            found.from = found.covered;
        }
        found.covered = Math.max(found.covered, end);
        const last = found.marks.at(-1);
        if (starts) {
            quoteLast(found.marks, quoted);
            quoted = asked(span);
            found.joined = false;
            begun = start;
            found.marks.push({
                start,
                end: found.covered,
                order,
                taken,
                shown: shown(order),
                value: valueOf(span),
            });
        } else if (last !== undefined) {
            if (start === begun) {
                last.value = longest(last.value, valueOf(span));
                quoted = asked(span) ?? quoted;
            }
            goesOn(found, last, span, shown);
        }
    }
    quoteLast(found.marks, quoted);
    if (found.marks.length === 0) {
        found.from = found.covered;
    }
    return found;
}

/**
 * What a marker of `span` is drawn from. What is of a line too long to be read, or of the lines after
 * the one a private key begins on, is a part alone.
 */
function valueOf({ end, order, part }: Span): Value {
    return { end, part: part === true || order === OVERLONG };
}

/** The quote a span asks its mark to be written between, and where the span ends. */
interface Quoted {
    readonly end: number;
    readonly quote: Range;
}

/**
 * Has `last`, the last mark of `found`, stand for `span` as well. A known value that holds a marker
 * from its first byte is what the mark is written and counted for.
 */
function goesOn(found: Marked, last: Mark, span: Span, shown: (order: number) => Shown): void {
    last.end = found.covered;
    if (span.order !== MARKER && !last.taken) {
        last.order = span.order;
        last.taken = true;
    }
    found.joined ||= span.joins === true;
    if (!found.joined) {
        last.shown = shownWith(last.shown, shown(span.order));
    }
}

/** The quote `span` asks its mark to be written between, where it asks for one. */
function asked({ end, quote }: Span): Quoted | undefined {
    return quote && { end, quote };
}

/** Writes the last of `marks` between `quoted`'s quote, where it stands for exactly what ends there. */
function quoteLast(marks: Mark[], quoted: Quoted | undefined): void {
    const last = marks.at(-1);
    if (last !== undefined && quoted?.end === last.end) {
        last.quote = quoted.quote;
    }
}

/** Adds what of a line belongs to the private key that is open, and answers whether any of it does. */
function goOn(
    line: Uint8Array,
    start: number,
    whole: number,
    carried: Carried,
    spans: Span[],
): boolean {
    if (!carried.open) {
        return false;
    }
    const read = lineOf(line, carried.open);
    carried.open = read.is === 'within' ? read.open : undefined;
    if (read.is === 'outside') {
        return false;
    }
    // The first of its line, so that it is what joins the marker before it.
    const end = read.is === 'within' ? whole : start + read.end;
    spans.push({ start, end, order: OVERLONG, joins: true });
    return true;
}

/** `markers`, in the order they start, those that share text made one. */
function together(markers: readonly Range[]): Range[] {
    const sorted = markers.toSorted(([one], [other]) => one - other);
    const apart: [number, number][] = [];
    let last: [number, number] | undefined;
    for (const [start, end] of sorted) {
        if (last !== undefined && start < last[1]) {
            last[1] = Math.max(last[1], end);
        } else {
            last = [start, end];
            apart.push(last);
        }
    }
    return apart;
}

/** The lines of `text` in which one of `spans` starts, and the markers of the others. */
function wholeLines(text: Uint8Array, spans: readonly Span[]): Span[] {
    const sorted = spans.toSorted((one, other) => one.start - other.start);
    const whole: Span[] = [];
    let next = 0;
    for (const [start, end] of lines(text, 0, text.length)) {
        const first = next;
        while ((sorted[next]?.start ?? Infinity) <= end) {
            next++;
        }
        const found = sorted.slice(first, next);
        const span = found.find(({ order }) => order !== MARKER);
        for (const kept of span ? [{ start, end, order: span.order, part: true }] : found) {
            whole.push(kept);
        }
    }
    return whole;
}

/**
 * Whether `start` to `end` holds whole each of `markers`, which are in order and apart, that it
 * shares text with, and is none of them. It is written as one marker with those it holds, in which
 * no reading after finds it again; one that is a marker itself would be found by every reading.
 */
function holdsWhole(markers: readonly Range[], start: number, end: number): boolean {
    const first = firstOf(markers, ([, last]) => last > start);
    return markers
        .slice(first)
        .filter(([from]) => from < end)
        .every(([from, to]) => start <= from && to <= end && !(start === from && end === to));
}

/**
 * The line before the one that starts at `next`, where it starts at `floor` or after it, as
 * `looked` has it where it was read before.
 *
 * What is kept is the whole line: the same for every floor at its start or before it, as no break
 * stands within it. A line read from a floor within it is read again.
 */
function aboveHeld(text: Uint8Array, floor: number, next: number, looked: Looked): Above {
    const at = firstOf(looked.above, ([end]) => end >= next);
    const [end, kept] = looked.above[at] ?? [];
    let whole = end === next ? kept : undefined;
    if (whole === undefined) {
        whole = above(text, 0, next);
        looked.above.splice(at, 0, [next, whole]);
    }
    return whole.start >= floor ? whole : above(text, floor, next);
}

/** What the line before the one that starts at `next`, from `floor` on, is to a body. */
function above(text: Uint8Array, floor: number, next: number): Above {
    const [start, end] = previous(text, floor, next);
    const line = text.subarray(start, end);
    const found = bodyEnd(line);
    if (found === undefined) {
        return { start };
    }
    const ahead = line.subarray(0, found[0]);
    const isTop = isWord(ahead.at(-1));
    const isEnd = firstEnd(ahead) !== undefined;
    // The lines after a key that begins in a line are its own. Holding them is no fault, so it is
    // asked only of a line that would be held for the end of its word.
    const keeps = isTop && !isEnd && keepsKey(line);
    const word = { length: found[1] - found[0] + Number(isTop), at: found[0], isTop, isEnd, keeps };
    return { start, word };
}

/** Whether one of `ranges`, which are in order and apart, shares text with `start` to `end`. */
export function meets(ranges: readonly Range[], start: number, end: number): boolean {
    const next = ranges[firstOf(ranges, ([, last]) => last > start)];
    return (next?.[0] ?? Infinity) < end;
}

/**
 * Whether `marker` can be told from what is around it: one line of at least
 * {@link SHORTEST_MARKER} bytes, not blank, and not ending the way it begins. `***` beside an
 * asterisk could be found in two places, and a second pass would read another text than the first
 * wrote.
 *
 * It is text, with no half of a pair of surrogates, as it is in every language: a marker is what a
 * reader searches a log for.
 */
function standsAlone(marker: string): boolean {
    const bytes = utf8(marker);
    return (
        bytes.length >= SHORTEST_MARKER &&
        isWellFormed(marker) &&
        !isBlank(marker) &&
        !/[\n\r]/.test(marker) &&
        !beginsWithin(bytes, bytes)
    );
}

/**
 * Whether `other` begins within `marker`, past its start, so that the end of `marker` may be the
 * beginning of `other`. Of a marker `x[`, an `x` before `[REDACTED:DB]` would be found as one, and be
 * kept from the rules that take it out where another marker follows.
 */
function beginsWithin(marker: Uint8Array, other: Uint8Array): boolean {
    return marker.some((_, at) => {
        const end = marker.subarray(at, at + other.length);
        return at > 0 && same(end, other.subarray(0, end.length));
    });
}
