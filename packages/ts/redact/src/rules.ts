// Where in a text the rules match, and writing it without what they matched.

import { debugQuoted, joined, same, utf8 } from '@nightworksio/lunarlight-bytes';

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
    mayBeBodyIn,
    passed,
    wordCount,
} from './block.ts';
import { anyOf, isBlank, noneOf } from './bytes.ts';
import { DRAWN, DRAWN_LENGTH, type MarkerKey, drawnAt } from './drawn.ts';
import { RuleError } from './error.ts';
import { Exact } from './exact.ts';
import { type Below, fieldsIn, partOf } from './fields.ts';
import { Filter } from './filter.ts';
import { type Entry, isSetting, position } from './keys.ts';
import { shownBy } from './named.ts';
import { type Report, count } from './report.ts';
import { type Range, back, firstOf, run } from './scan.ts';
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

/** The bytes a line ends with. No shape matches across one, which is what lets a stream let go. */
const isBreak = anyOf('\n\r');
const isWithinLine = noneOf('\n\r');
const isSpace = anyOf(' \t');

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

/** A secret that this process holds. */
export interface Known {
    readonly value: string;
    /** What a report calls it. */
    readonly name?: string | undefined;
}

/**
 * Where the last line of `text` starts: just past its last break, or at its start where it has
 * none.
 */
export function lastLine(text: Uint8Array): number {
    return back(text, isWithinLine, text.length);
}

/** Where the first line from `from` on ends. The end of the text, where it does not. */
export function lineEnd(text: Uint8Array, from: number): number {
    return run(text, isWithinLine, from);
}

/**
 * The lines between `from` and `to`, without their breaks. Where `to` is before `from`, nothing is
 * between them, which is one empty line.
 */
export function* lines(text: Uint8Array, from: number, to: number): Generator<Range> {
    const piece = text.subarray(from, to);
    let start = 0;
    for (const [at, byte] of piece.entries()) {
        if (isBreak(byte)) {
            yield [from + start, from + at];
            start = at + 1;
        }
    }
    yield [from + start, from + piece.length];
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
                `${debugQuoted(marker)} cannot stand in place of a credential; use one line of text that does not end the way it or another marker begins, such as [REDACTED]`,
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
        this.#exact = new Exact([this.#marker, ...values, ...walls, ...drawn]);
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
        // can lie across one. A named marker is as much a wall as the marker is.
        const across = this.byLine ? values.filter((value) => value.some(isBreak)) : values;
        const wall = walls.reduce(
            (most, { length }) => Math.max(most, length),
            Math.max(this.#marker.length, key === undefined ? 0 : DRAWN_LENGTH),
        );
        this.#reach = across.reduce((reach, value) => Math.max(reach, value.length + wall), 0);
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
     */
    settled(text: Uint8Array, ended: number, broken: number): number {
        const seen = Math.max(text.length - this.#reach, 0);
        if (!this.byLine) {
            return seen;
        }
        // Where the last break is in what is seen, the look back ends right at it.
        const end = back(text, isWithinLine, Math.min(seen, broken), ended);
        return end > ended ? end : 0;
    }

    /**
     * Where to let go of an unfinished `text` instead of at `until`, the start of a line: before the
     * lines of a key's body that an end in a line still to come could run back over. The lines of a
     * key that was open before `text`, as `carried` says, are none of those.
     *
     * A body may begin right after a marker, or after a known value that is one once the text is read
     * again, and not at the start of a word. What is `covered` of the front of `text` is one that was
     * written already. Where an end comes before it on its line, the lines that end runs back over are
     * held with it, as many as one end runs back over in all.
     */
    heldBack(
        text: Uint8Array,
        covered: number,
        until: number,
        carried: Carried | undefined,
    ): number {
        if (!this.#shapes.some((shape) => shape.isBlock)) {
            return until;
        }
        const floor = afterKey(text.subarray(0, until), carried?.open);
        let left = RUN;
        const body = ([from, to]: Range): Range | undefined => {
            const read = (at: number): Range | undefined => {
                const word = mayBeBodyIn(text.subarray(at, to));
                return word && [at - from + word[0], at - from + word[1]];
            };
            left--;
            return left < 0
                ? undefined
                : (read(from) ?? read(this.#bodyAfter(text, covered, [from, to])));
        };
        let held = until;
        let start = runStart(text, floor, held, body);
        while (start !== undefined) {
            // The line it is in is let go of whole.
            held = back(text, isWithinLine, start);
            start = firstEnd(text.subarray(held, start)) && runStart(text, floor, held, body);
        }
        return held;
    }

    /**
     * The first place in a line of `text` that a marker or a known value ends at and that a line of a
     * key's body may begin at, or where nothing of the line is left. What is after a later one is of
     * that body too, so the first is halved to. One that begins on a line before is no longer than is
     * held back.
     */
    #bodyAfter(text: Uint8Array, covered: number, [start, end]: Range): number {
        const from = Math.max(start - this.#reach, 0);
        const { known, markers } = this.#exactly(text.subarray(from, end));
        const ends = [...known.map((span) => span.end), ...markers.map(([, last]) => last)]
            .map((last) => from + last)
            .concat(covered)
            .map((last) => Math.max(last, start))
            .toSorted((one, other) => one - other);
        const first = firstOf(ends, (at) => {
            const rest = text.subarray(at, end);
            return mayBeBodyIn(rest) !== undefined || wordCount(rest) === 0;
        });
        return ends[first] ?? end;
    }

    /**
     * Everything the rules match in `text` that starts before `until`.
     *
     * The known values are looked for as they overlap, because the end of one may be the start of
     * another, and the leftmost alone would leave the rest of the second.
     *
     * `carried` is what the line before `text` left it and, after, what the line before `until`
     * leaves. The lines in `unread` are too long to be read, and where `text` is `cut`, the first of
     * them began before it.
     */
    spans(
        text: Uint8Array,
        until: number,
        carried: Carried,
        unread: readonly Range[] = [],
        cut?: boolean,
    ): Span[] {
        const { known, markers } = this.#exactly(text);
        // A marker of one's own may share text with a named one. Where two walls do, they are one.
        const apart = together(markers);
        const spans = known.filter(({ start, end }) => start < until && !meets(apart, start, end));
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
            this.#read(text, [from, until], carried, unread, cut, spans);
        }
        return [
            ...this.#spare(text, spans),
            ...walls.map(([start, end]) => ({ start, end, order: MARKER })),
        ];
    }

    /** The known values and the markers in `text`, also where they overlap. */
    #exactly(text: Uint8Array): { known: Span[]; markers: Range[] } {
        const known: Span[] = [];
        const markers: Range[] = [];
        for (const { which, range } of this.#exact.found(text)) {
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
     */
    #read(
        text: Uint8Array,
        [from, to]: Range,
        carried: Carried,
        unread: readonly Range[],
        cut: boolean | undefined,
        spans: Span[],
    ): void {
        // Where the lines of a key that was open end, as an end with no beginning runs back over none
        // of them: they are its own.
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
    }

    /**
     * Adds the private key that ends in a line of `text` that is of no key open before it: the lines
     * of its body right above it, after `floor`, and its end.
     */
    #runBack(
        text: Uint8Array,
        floor: number,
        [start, end]: Range,
        unread: readonly Range[],
        spans: Span[],
    ): void {
        const index = this.#shapes.findIndex((shape) => shape.isBlock);
        const last = index < 0 ? undefined : firstEnd(text.subarray(start, end));
        if (!last) {
            return;
        }
        const before = wordCount(text.subarray(start, start + last[0]));
        const first = runStart(text, floor, start, ([from, to]) =>
            meets(unread, from, from + 1) ? undefined : bodyIn(text.subarray(from, to), before),
        );
        if (first !== undefined) {
            spans.push({ start: first, end: start + last[1], order: this.#firstShape + index });
        }
    }

    /** Adds what is under a key in a line. */
    #fields(text: Uint8Array, [start, end]: Range, carried: Carried, spans: Span[]): void {
        // Where a marker follows, the last word here was not the last of its line. Read as if it
        // were, each marker would uncover another one, and a line of nothing but keys would be read
        // once for every key.
        const isEnded = end === text.length || isBreak(text[end]);
        const line = text.subarray(start, isEnded ? back(text, isSpace, end, start) : end);
        const { found, below } = fieldsIn(line, this.#keys, this.#spared.references);
        if (carried.below) {
            const value = partOf(carried.below, line);
            if (!value) {
                carried.below = undefined;
            } else if (value[1] > value[0]) {
                found.push({ key: carried.below.key, value });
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
        const last = found.marks.at(-1);
        if (covered === 0 || found.joined || last === undefined || typeof last.shown === 'string') {
            this.#writeMarks(text, to, found, out, report);
            return { covered, open: undefined };
        }
        found.marks.pop();
        this.#writeMarks(text, last.start, found, out, report);
        const drawn = this.#written(text, { ...last, shown: 'plain' });
        return { covered, open: { ...last, shown: last.shown, drawn } };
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
            places?.read(read.marks, text.length, (mark) => {
                const quote = mark.quote ? mark.quote[1] - mark.quote[0] : 0;
                return this.#written(text, mark).length + 2 * quote;
            });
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
    ): Uint8Array | undefined {
        return this.#readingMarked(text, before, carried, report)?.out;
    }

    /** As {@link reading}, with where each marker it wrote stands in `text`. */
    #readingMarked(
        text: Uint8Array,
        before: number,
        carried: Carried,
        report: Report,
    ): { readonly out: Uint8Array; readonly marks: readonly Mark[] } | undefined {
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
        return { out: joined(out), marks: found.marks };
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
 * Has `last`, the last mark of `found`, stand for `span` as well. A marker that was there shares no
 * text with what a rule took, so what a mark goes on with was taken as the mark was.
 */
function goesOn(found: Marked, last: Mark, span: Span, shown: (order: number) => Shown): void {
    last.end = found.covered;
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

/**
 * Where the lines of `text` that are of the key that is `open` before it end: at the first that is not
 * one, or at the end of `text`.
 */
function afterKey(text: Uint8Array, open: Open | undefined): number {
    if (!open) {
        return 0;
    }
    let key = open;
    for (const [start, end] of lines(text, 0, text.length)) {
        const read = lineOf(text.subarray(start, end), key);
        if (read.is !== 'within') {
            return start;
        }
        key = read.open;
    }
    return text.length;
}

/**
 * Where the body of a key begins whose lines end right above the line at `at`, read back from it as
 * far as `floor` and as `RUN` lines: at the last word of the first of them. `body` is where that word
 * is in a line that can be of one. The nearest may be of any length, as a key's last line is; the
 * others are full. Nothing where none is, as a word on a line of its own is no key.
 */
function runStart(
    text: Uint8Array,
    floor: number,
    at: number,
    body: (line: Range) => Range | undefined,
): number | undefined {
    let first: number | undefined;
    let next = at;
    for (let taken = 0; taken < RUN; taken++) {
        const line = previous(text, floor, next);
        const word = body(line);
        if (!word) {
            break;
        }
        const isFull = word[1] - word[0] >= FULL;
        if (taken > 0 && !isFull) {
            break;
        }
        // The nearest line alone may be short, and a short one is no start.
        if (isFull) {
            first = line[0] + word[0];
        }
        next = line[0];
    }
    return first;
}

/**
 * The line before the one that starts at `at`, where it starts at `floor` or after it. Where `at` is
 * `floor`, that is an empty line at `floor`, which is of no body.
 */
function previous(text: Uint8Array, floor: number, at: number): Range {
    // A Windows break is one.
    const isWindows = text[at - 1] === 0x0a && text[at - 2] === 0x0d;
    const end = Math.max(isWindows ? at - 2 : at - 1, floor);
    return [back(text, isWithinLine, end, floor), end];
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
        whole.push(...(span ? [{ start, end, order: span.order, part: true }] : found));
    }
    return whole;
}

/** Whether one of `ranges`, which are in order and apart, shares text with `start` to `end`. */
function meets(ranges: readonly Range[], start: number, end: number): boolean {
    const next = ranges[firstOf(ranges, ([, last]) => last > start)];
    return (next?.[0] ?? Infinity) < end;
}

/**
 * Whether `marker` can be told from what is around it: one line, not blank, and not ending the way it
 * begins. `***` beside an asterisk could be found in two places, and a second pass would read another
 * text than the first wrote.
 *
 * It is text, with no half of a pair of surrogates, as it is in every language: a marker is what a
 * reader searches a log for.
 */
function standsAlone(marker: string): boolean {
    const bytes = utf8(marker);
    return (
        !/\p{Surrogate}/u.test(marker) &&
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
