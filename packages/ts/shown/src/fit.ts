// Text held to the width of a terminal: how many columns it takes, and it cut with an ellipsis or
// wrapped into lines. A text is written as it is shown before it is counted, so that what is
// counted is what the terminal is sent, and is taken apart into pieces none of which is broken
// where it need not be: a grapheme cluster, or one escape.

import { classOf, textOf, trimmedEnd, trimmedWhiteEnd } from '@nightworksio/lunarlight-shared';

import { WIDTH } from './data.ts';
import { escaped, shown } from './shown.ts';

/** What {@link shownWithin} writes where it cuts a text short: `…`, one column wide. */
export const ELLIPSIS = '\u2026';

/** The fewest columns {@link wrapped} wraps to, those of the widest character. */
export const LEAST_COLUMNS = 2;

/** Where a text's grapheme clusters end, in every locale alike. */
const CLUSTERS = new Intl.Segmenter();

/** The variation selector that has the character before it drawn as an emoji, two columns wide. */
const EMOJI = '\ufe0f';

/** The table from its second line on, so that the set `classOf` reads is that of two columns. */
const WIDE_TABLE = WIDTH.slice(WIDTH.indexOf('\n') + 1);

/** A character that takes no column, and one that takes two. */
const NONE = new RegExp(`^[${classOf(WIDTH)}]$`, 'u');
const WIDE = new RegExp(`^[${classOf(WIDE_TABLE)}]$`, 'u');

/** How many columns `character` takes alone. */
function columnsOf(character: string): number {
    if (NONE.test(character)) {
        return 0;
    }
    return WIDE.test(character) ? 2 : 1;
}

/**
 * How many columns of a terminal `text` takes, on one line.
 *
 * An ideograph, a syllable of Hangul and an emoji take two, a combining mark and a format character
 * none, and any other character one. A character of ambiguous width, such as `…`, takes one. The
 * characters of one grapheme cluster are counted each, so a family of emoji joined into one is as
 * wide as its members, as a terminal that does not join them draws it: where two terminals differ,
 * the larger is counted. A control character is counted as one, so a text from elsewhere is written
 * as {@link shown} writes it first.
 *
 * ```ts
 * columns('名前'); // 4
 * ```
 */
export function columns(text: string): number {
    let sum = 0;
    for (const { segment } of CLUSTERS.segment(text)) {
        const each = Array.from(segment, columnsOf).reduce((most, wide) => most + wide, 0);
        sum += segment.includes(EMOJI) ? Math.max(each, 2) : each;
    }
    return sum;
}

/** The escape of a byte that is no text. */
function noText(byte: number): string {
    return String.raw`\x${byte.toString(16)}`;
}

/**
 * How many bytes the character that starts with `byte` has, where it starts one: as many as `byte` has
 * leading bits set, and one for ASCII, which has none.
 */
function lengthFrom(byte: number): number {
    return Math.max(Math.clz32(~byte << 24), 1);
}

/** `bytes` a character at a time, and a byte, as its number, wherever none starts. */
function* charactersOf(bytes: Uint8Array): Generator<string | number> {
    // Where the character that was read last ends.
    let read = 0;
    for (const [at, first] of bytes.entries()) {
        if (at >= read) {
            const end = at + lengthFrom(first);
            const character = textOf(bytes.subarray(at, end));
            read = character === undefined ? read : end;
            yield character ?? first;
        }
    }
}

/** How `character`, or a byte that is none, is written where it is not written as itself. */
function hiddenAs(character: string | number): string | undefined {
    if (typeof character === 'number') {
        return noText(character);
    }
    return escaped(Number(character.codePointAt(0))) ? shown(character) : undefined;
}

/** `text` as it is shown, a piece at a time: a grapheme cluster, or an escape. */
function* pieces(text: string | Uint8Array): Generator<string> {
    let run = '';
    for (const character of typeof text === 'string' ? text : charactersOf(text)) {
        const hidden = hiddenAs(character);
        if (hidden === undefined) {
            run += String(character);
        } else {
            yield* clusters(run);
            yield hidden;
            run = '';
        }
    }
    yield* clusters(run);
}

/** The grapheme clusters of `run`. */
function clusters(run: string): string[] {
    return Array.from(CLUSTERS.segment(run), ({ segment }) => segment);
}

/**
 * Bytes, such as a file's name, that should be text in UTF-8 and need not be, written as
 * {@link shown} writes a value, with each byte that is no text as `\x` and its two hexadecimal
 * digits. Nothing is replaced: two names that differ in a byte are shown as two names, where U+FFFD
 * in the place of each such byte would show them as one.
 *
 * ```ts
 * shownBytes(Uint8Array.of(0x61, 0xff)); // 'a\\xff'
 * ```
 */
export function shownBytes(bytes: Uint8Array): string {
    let written = '';
    for (const character of charactersOf(bytes)) {
        written += hiddenAs(character) ?? String(character);
    }
    return written;
}

/**
 * One value, such as a name or a path, text or the bytes of one, written as {@link shown} and
 * {@link shownBytes} write it and held to `most` columns of a terminal: as it is where it fits, and
 * otherwise cut, with {@link ELLIPSIS} after what is kept, counted in `most`.
 *
 * The cut is never within a grapheme cluster or an escape, and white space before it is left out.
 * Where nothing fits beside the ellipsis it stands alone, and in no columns at all nothing is
 * written. The bound is on columns: marks piled on one character take none, and are all kept.
 * A `most` that is no whole number from 0 throws a `RangeError`.
 *
 * ```ts
 * shownWithin('feature/login', 9); // 'feature/…'
 * ```
 */
export function shownWithin(value: string | Uint8Array, most: number): string {
    counted(most);
    let written = '';
    let taken = 0;
    // What fits beside the ellipsis.
    let kept = '';
    for (const piece of pieces(value)) {
        taken += columns(piece);
        if (taken > most) {
            return most > 0 ? trimmedWhiteEnd(kept) + ELLIPSIS : '';
        }
        written += piece;
        if (taken < most) {
            kept = written;
        }
    }
    return written;
}

/**
 * Text of several lines, such as the output of a command, or its bytes, as lines of at most `width`
 * columns of a terminal, each written as {@link shown} and {@link shownBytes} write a value.
 *
 * The text's own lines end where `shownLines` ends them. One that is too wide is broken at the
 * last space that leaves it within the width, and the spaces at the break are left out. A word
 * wider than a line is broken between grapheme clusters and escapes, and one of those wider than a
 * line between its characters. The space a line starts with is kept, and a line that goes on is
 * given none.
 *
 * The widest character is two columns, so a `width` below {@link LEAST_COLUMNS} is read as that.
 * No line is ever wider. A line that goes on is not told from a line of the text, so a caller
 * whose own lines are to be told from a stranger's indents each of these. A `width` that is no
 * whole number from 0 throws a `RangeError`.
 *
 * ```ts
 * wrapped('one two three', 8); // ['one two', 'three']
 * ```
 */
export function wrapped(text: string | Uint8Array, width: number): string[] {
    counted(width);
    const most = Math.max(width, LEAST_COLUMNS);
    return linesOf(text).flatMap((line) => {
        const wrap = new Wrap(most);
        for (const piece of pieces(line)) {
            for (const part of columns(piece) > most ? piece : [piece]) {
                wrap.take(part);
            }
        }
        return wrap.ended();
    });
}

const LINE_FEED = 0x0a;
const RETURN = 0x0d;

/** The lines of `text`, each without its `\n` and a `\r` at its end. */
function linesOf(text: string | Uint8Array): (string | Uint8Array)[] {
    if (typeof text === 'string') {
        return text.split('\n').map((line) => (line.endsWith('\r') ? line.slice(0, -1) : line));
    }
    const lines: Uint8Array[] = [];
    let from = 0;
    for (let end = text.indexOf(LINE_FEED); end >= 0; end = text.indexOf(LINE_FEED, from)) {
        lines.push(text.subarray(from, end));
        from = end + 1;
    }
    lines.push(text.subarray(from));
    return lines.map((line) => (line.at(-1) === RETURN ? line.subarray(0, -1) : line));
}

/** A line of a text being wrapped to `width` columns. */
class Wrap {
    readonly #width: number;
    readonly #lines: string[] = [];
    /** The line as far as it is written, and its columns. */
    #line = '';
    #taken = 0;
    /** Where the word being written starts, in units and in columns, after a space on the line. */
    #word: readonly [number, number] | undefined;
    /** Whether anything but spaces was written, so that a space parts two words. */
    #worded = false;
    /** Whether the line goes on from the one before. */
    #goesOn = false;

    constructor(width: number) {
        this.#width = width;
    }

    /** Writes `piece`, no wider than a line, on this line or the next. */
    take(piece: string): void {
        const wide = columns(piece);
        const space = piece === ' ';
        // A break takes the place of the spaces there.
        if (space && this.#goesOn && this.#line === '') {
            return;
        }
        if (this.#taken + wide > this.#width) {
            if (space) {
                this.#next(this.#line, '', 0);
                return;
            }
            // The word goes to the next line whole, but where it does not fit there with this
            // piece, which then goes alone.
            const [at, before] = this.#word ?? [this.#line.length, this.#taken];
            const carried = this.#taken - before;
            if (carried + wide <= this.#width) {
                this.#next(this.#line.slice(0, at), this.#line.slice(at), carried);
            } else {
                this.#next(this.#line, '', 0);
            }
        }
        this.#line += piece;
        this.#taken += wide;
        if (!space) {
            this.#worded = true;
        } else if (this.#worded) {
            this.#word = [this.#line.length, this.#taken];
        }
    }

    /** Ends the line as `ended`, for one that starts with `line`, of `taken` columns. */
    #next(ended: string, line: string, taken: number): void {
        const written = trimmedEnd(ended, ' ');
        // A line of spaces alone is no line of its own.
        if (written !== '') {
            this.#lines.push(written);
        }
        this.#line = line;
        this.#taken = taken;
        this.#word = undefined;
        this.#goesOn = true;
    }

    /** The lines, the last ended where the text's own does: an empty one only where it is alone. */
    ended(): string[] {
        return this.#line === '' && this.#lines.length > 0
            ? this.#lines
            : [...this.#lines, this.#line];
    }
}

/**
 * Holds a count of columns to what the crate's `usize` holds, so a fraction, a negative number or
 * `NaN` is refused where it would otherwise lift the bound or answer by chance.
 */
function counted(count: number): void {
    if (!Number.isSafeInteger(count) || count < 0) {
        throw new RangeError(`a count of columns is a whole number from 0, not ${count}`);
    }
}
