// Text held to the width of a terminal: cut with an ellipsis or wrapped into lines. A text is
// written as it is shown before it is counted, so that what is counted is what the terminal is
// sent, and is taken apart into pieces none of which is broken where it need not be: a grapheme
// cluster, or one escape. How many columns a piece takes and where a cluster ends are `unicode`'s,
// by the Rust crate's tables: `Intl.Segmenter` cuts by the Unicode of the runtime's ICU, which is
// another in another runtime.

import {
    textOf,
    trimmedEnd,
    trimmedWhiteEnd,
    trimmedWhiteStart,
} from '@nightworksio/lunarlight-shared';
import { clusters, columns } from '@nightworksio/lunarlight-unicode';

import { escaped, shown } from './shown.ts';

/** What {@link shownWithin} writes where it cuts a text short: `…`, one column wide. */
export const ELLIPSIS = '\u2026';

/** The fewest columns {@link wrapped} wraps to, those of the widest character. */
export const LEAST_COLUMNS = 2;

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

/** How a value too wide for its columns is cut by {@link shownWithin}. */
export interface Cut {
    /**
     * Whether it is cut in the middle, off by default: its start and its end are kept, half of the
     * columns each and the odd one the start's, as a path or an address is told by both.
     */
    readonly middle?: boolean;
    /**
     * What stands in the place of what is left out, {@link ELLIPSIS} by default, such as `...` for a
     * terminal that has none. It is written as the value is, and counted in the columns; where they
     * are fewer than its own, as much of it is written as they hold.
     */
    readonly mark?: string;
}

/**
 * One value, such as a name or a path, text or the bytes of one, written as {@link shown} and
 * {@link shownBytes} write it and held to `most` columns of a terminal: as it is where it fits, and
 * otherwise cut as `cut` says, at its end with {@link ELLIPSIS} after what is kept by default, counted
 * in `most`.
 *
 * The cut is never within a grapheme cluster or an escape, and white space beside it is left out.
 * Where nothing fits beside the ellipsis it stands alone, and in no columns at all nothing is
 * written. The bound is on columns: marks piled on one character take none, and are all kept.
 * A `most` that is no whole number from 0 throws a `RangeError`.
 *
 * ```ts
 * shownWithin('feature/login', 9); // 'feature/…'
 * shownWithin('/srv/media/film.mkv', 12, { middle: true }); // '/srv/m…m.mkv'
 * ```
 */
export function shownWithin(value: string | Uint8Array, most: number, cut: Cut = {}): string {
    counted(most);
    const whole = held(value, most);
    if (whole.all) {
        return whole.written;
    }
    const mark = held(cut.mark ?? ELLIPSIS, most);
    const left = most - mark.taken;
    const back = cut.middle === true ? Math.floor(left / 2) : 0;
    const start = trimmedWhiteEnd(held(value, left - back).written);
    return start + mark.written + (cut.middle === true ? ending([...pieces(value)], back) : '');
}

/** What {@link held} keeps of a text. */
interface Kept {
    /** It, as it is shown. */
    readonly written: string;
    /** How many columns it takes. */
    readonly taken: number;
    /** Whether it is all of the text. */
    readonly all: boolean;
}

/**
 * As much of the start of `text` as `most` columns hold. It is read no further than the first piece
 * that does not fit, so a cut of a long text costs what is kept of it.
 */
function held(text: string | Uint8Array, most: number): Kept {
    let written = '';
    let taken = 0;
    for (const piece of pieces(text)) {
        const wide = taken + columns(piece);
        if (wide > most) {
            return { written, taken, all: false };
        }
        written += piece;
        taken = wide;
    }
    return { written, taken, all: true };
}

/** The last of `pieces` that fit `most` columns, without the white space they start with. */
function ending(pieces: readonly string[], most: number): string {
    let from = pieces.length;
    let taken = 0;
    for (const piece of pieces.toReversed()) {
        taken += columns(piece);
        if (taken > most) {
            break;
        }
        from--;
    }
    return trimmedWhiteStart(pieces.slice(from).join(''));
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
 *
 * Where `whole` is true, a word wider than a line is left whole on a line of its own, the only kind
 * of line that is wider than asked: an address or a path broken in two is no longer one that can be
 * opened or copied.
 */
export function wrapped(
    text: string | Uint8Array,
    width: number,
    { whole = false }: { readonly whole?: boolean } = {},
): string[] {
    counted(width);
    const most = Math.max(width, LEAST_COLUMNS);
    return linesOf(text).flatMap((line) => {
        const wrap = new Wrap(most, whole);
        for (const piece of pieces(line)) {
            for (const part of !whole && columns(piece) > most ? piece : [piece]) {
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
    /** Whether a word wider than a line is left whole. */
    readonly #whole: boolean;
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

    constructor(width: number, whole: boolean) {
        this.#width = width;
        this.#whole = whole;
    }

    /** Writes `piece`, no wider than a line but where a word is left whole, on this line or the next. */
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
            // piece, which then goes alone. A word left whole goes there all the same, and stays
            // where it starts the line.
            const [at, before] = this.#word ?? [this.#line.length, this.#taken];
            const carried = this.#taken - before;
            if (this.#whole ? this.#word !== undefined : carried + wide <= this.#width) {
                this.#next(this.#line.slice(0, at), this.#line.slice(at), carried);
            } else if (!this.#whole) {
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
