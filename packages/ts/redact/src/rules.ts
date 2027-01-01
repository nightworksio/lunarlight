// Where in a text the rules match, and writing it without what they matched.

import { append, debugQuoted, joined, utf8 } from '@nightworksio/lunarlight-shared';

import { Looked, aboveHeld } from './above.ts';
import { type Beyond, beyond } from './beyond.ts';
import {
    type Open,
    FULL,
    LONGEST_EDGE,
    RUN,
    bodyIn,
    bodyStart,
    firstEnd,
    keysIn,
    lineOf,
    passed,
    wordCount,
} from './block.ts';
import { afterKey, runStart } from './body.ts';
import { isBreak, isWithinLine, lines } from './breaks.ts';
import { anyOf, isBlank } from './bytes.ts';
import { LONGEST_ESCAPE, MOST_PER_BYTE, quiet, readings } from './decoded.ts';
import { DRAWN, DRAWN_LENGTH, type MarkerKey, drawnAt } from './drawn.ts';
import { RuleError } from './error.ts';
import { Exact } from './exact.ts';
import { type Opener, fieldsIn } from './fields.ts';
import { Filter } from './filter.ts';
import { type Entry, isSetting, position } from './keys.ts';
import { type Marked, leftOpen, marked } from './marked.ts';
import { REPLACEMENT, SHORTEST_MARKER, beginsWithin, isToldApart, standsAlone } from './marker.ts';
import { shownBy } from './named.ts';
import { type Report, count } from './report.ts';
import { type Range, back } from './scan.ts';
import type { Compiled } from './shape.ts';
import { MARKER, OVERLONG, type Span } from './span.ts';
import { Places as Held, Spared } from './spared.ts';
import { type LeftOpen, type Mark, Places, type Shown, type Taken, longest } from './taken.ts';
import { holdsWhole, meets, together, wholeLines } from './whole.ts';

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

const isSpace = anyOf(' \t');

/** What a line leaves to the next one, which is all that is remembered of it. */
export interface Carried {
    /** The private key that has begun and not ended. */
    open?: Open | undefined;
    /** The values that go on past their lines. */
    beyond?: Beyond | undefined;
    /** The same, by the shorter reading of each line. */
    shorter?: Beyond | undefined;
    /**
     * Whether what the rules took holds the last break: what the next line leaves is written on the
     * line before it.
     */
    joined?: boolean;
    /** How much of the front of the text a marker stands for that a stream has already written. */
    covered?: number;
    /** Whether the text before ended within a line, so that what is next is not at its margin. */
    within?: boolean;
}

/** What the rules took of a text, and the keys whose value may go on past its line, in order. */
interface Gathered {
    readonly spans: Span[];
    readonly openers: Opener[];
}

/** A secret that this process holds, its value and name written out, as a `Secret` holds them. */
export interface Known {
    readonly value: string;
    /** What a report calls it. */
    readonly name?: string | undefined;
    /** The text it is replaced by, where it has one of its own. */
    readonly replacement?: string | undefined;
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
    /** The texts that known values are replaced by, each once. */
    readonly #replacements: ReadonlySet<string>;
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
     * @throws {@link RuleError} where the marker or a text that replaces a known value cannot stand for
     * a credential.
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
        const { walls, shown } = shownBy(marker, named, set);
        const drawn = key === undefined ? [] : [utf8(DRAWN)];
        this.#marker = utf8(marker);
        const others = [...walls, ...drawn];
        const own = set.flatMap(({ replacement }) => replacement ?? []);
        this.#replacements = new Set(own.filter((text) => text !== marker));
        for (const text of this.#replacements) {
            if (!isToldApart(text, [this.#marker, ...others])) {
                throw new RuleError('replacement', REPLACEMENT);
            }
        }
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
        // A text that holds a known value would show it wherever it is written.
        for (const text of this.#replacements) {
            const bytes = utf8(text);
            if (this.#exactly(bytes).known.length > 0 || this.#decoded(bytes, []).length > 0) {
                throw new RuleError('replacement', REPLACEMENT);
            }
        }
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

    /**
     * Whether `value`, a text a document holds, is a marker already, or the text a known value is
     * replaced by.
     */
    isMarker(value: string): boolean {
        return (
            value === this.marker ||
            this.#replacements.has(value) ||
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
            append(standIn, above.reverse());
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
        append(known, this.#decoded(text, known));
        // A marker of one's own may share text with a named one. Where two walls do, they are one.
        // A known value that holds a marker whole goes with it, or a secret with the marker in it
        // would be shown; one that holds a part of one is a value the wall cuts.
        const apart = together(markers);
        const spans = known.filter(
            ({ start, end }) => start < until && holdsWhole(apart, start, end),
        );
        const walls = apart.filter(([start]) => start < until);
        if (this.byLine) {
            const gathered: Gathered = { spans, openers: [] };
            let from = 0;
            for (const [start, end] of walls) {
                // In a line that is not read, a marker is text like the rest of it.
                if (!meets(unread, start, start + 1)) {
                    this.#read(text, [from, start], carried, unread, cut, gathered);
                    from = end;
                    // No private key goes on past a marker. A value below its key does: what it is
                    // ends where its indentation does.
                    carried.open = undefined;
                }
            }
            const floor = this.#read(text, [from, until], carried, unread, cut, gathered);
            const [wall = text.length] = apart.find(([start]) => start >= until) ?? [];
            append(spans, this.#endsAfter(text, floor, [until, wall], unread, looked));
            const parts = beyond(
                text.subarray(0, until),
                spans.map(({ start, end }): Range => [start, end]),
                walls,
                (at) => meets(unread, at, at + 1),
                gathered.openers,
                carried,
            );
            for (const { key, value } of parts) {
                spans.push({ start: value[0], end: value[1], order: this.#firstKey + key });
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
     * the automaton looks for can lie across. What lies whole in what was read was found then, and is
     * not added again: it is asked whether it meets what was not, and not whether its end is past it,
     * as one added twice would be a step no answer tells apart.
     */
    #exactly(text: Uint8Array, looked: Looked = new Looked()): { known: Span[]; markers: Range[] } {
        const read = Math.min(looked.read, text.length);
        const from = Math.max(read - this.#longest + 1, 0);
        for (const { which, range } of this.#exact.found(text.subarray(from))) {
            const placed: Range = [from + range[0], from + range[1]];
            if (meets([placed], read, Infinity)) {
                looked.found.push({ which, range: placed });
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
        gathered: Gathered,
    ): number {
        const { spans } = gathered;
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
                this.#fields(text, [start, end], carried.within, gathered);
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

    /**
     * Adds what is under a key in a line, and the keys whose value may go on past it, where the text
     * starts `within` a line or not.
     */
    #fields(
        text: Uint8Array,
        [start, end]: Range,
        within: boolean | undefined,
        { spans, openers }: Gathered,
    ): void {
        // Where a marker follows, the last word here was not the last of its line. Read as if it
        // were, each marker would uncover another one, and a line of nothing but keys would be read
        // once for every key.
        const isEnded = end === text.length || isBreak(text[end]);
        const line = text.subarray(start, isEnded ? back(text, isSpace, end, start) : end);
        // What is after a marker is not at the margin, whatever is before it.
        const isAtMargin = start === 0 ? !within : isBreak(text[start - 1]);
        const { found, openers: opening } = fieldsIn(line, this.#keys, this.#spared.references, {
            starts: isAtMargin,
            ends: isEnded,
        });
        append(
            openers,
            opening.map((opener) => ({ ...opener, at: start + opener.at })),
        );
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
        // with nothing beside them. So what each reading starts with is nothing.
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

