// The lines of a text, indexed once and asked many times.

import { type Bytes, counted as whole, utf8 } from '@nightworksio/lunarlight-shared';

import { LinesError } from './error.ts';
import { Position, type Unit, continues, counted, weight } from './position.ts';
import { type Ends, type Line, contentEnd, linesIn } from './split.ts';

/** How many bytes one step of the counts covers. */
const STEP = 64;

/** How many bytes, characters and UTF-16 code units start before a step. */
type Counts = Readonly<Record<Unit, number>>;

/**
 * The lines of a text, which turn a byte offset into its UTF-8 into a line and a column, and a line
 * and a column back into the offset.
 *
 * Built once, in one pass over the text. A line is found by a binary search, and a column by
 * counting at most a step of bytes, so a text that is one long line answers as fast as one of many
 * short ones. It shows how many lines and bytes there are and never what the text says: a text may
 * hold anything its author wrote, a credential included.
 */
export class Lines {
    readonly #text: string;
    readonly #bytes: Bytes;
    readonly #ends: Ends;
    /** The first byte of each line. */
    readonly #starts: number[];
    /**
     * What starts before each step of bytes. Without it a column is counted from the start of its
     * line, and a text that is one long line takes the square of its length.
     */
    readonly #steps: Counts[];

    /** The lines of `text`, ended as `ends` says, by every line end where left out. */
    constructor(text: string, ends: Ends = 'all') {
        this.#text = text;
        this.#bytes = utf8(text);
        this.#ends = ends;
        this.#starts = Array.from(linesIn(this.#bytes, ends), (line) => line.whole[0]);
        let before: Counts = { byte: 0, char: 0, utf16: 0 };
        this.#steps = [before];
        // The counts before each whole step: no offset is past the end of the text, so the step an
        // offset falls in starts after whole steps alone.
        for (let at = STEP; at <= this.#bytes.length; at += STEP) {
            const chunk = this.#bytes.subarray(at - STEP, at);
            before = {
                byte: before.byte + chunk.length,
                char: before.char + counted('char', chunk),
                utf16: before.utf16 + counted('utf16', chunk),
            };
            this.#steps.push(before);
        }
    }

    /** The text. */
    text(): string {
        return this.#text;
    }

    /** The line ends that end its lines. */
    ends(): Ends {
        return this.#ends;
    }

    /** How many lines the text has: one more than its line ends, so never none. */
    count(): number {
        return this.#starts.length;
    }

    /** `Lines` and its counts, never the text. */
    toString(): string {
        return `Lines { lines: ${this.count()}, bytes: ${this.#bytes.length}, ends: ${this.#ends} }`;
    }

    /** The line numbered `number`, from 1, or nothing where the text has no such line. */
    line(number: number): Line | undefined {
        const start = this.#starts[number - 1];
        if (start === undefined) {
            return undefined;
        }
        const end = this.#starts[number] ?? this.#bytes.length;
        const content = contentEnd(this.#ends, this.#bytes, start, end);
        return { number, content: [start, content], whole: [start, end] };
    }

    /**
     * The line `offset` is on, counted from 1.
     *
     * A line end is on the line it ends. A byte inside a character is on the character's line. An
     * offset past the end of the text is on the last line, where the text ends, so every offset has
     * a line; ask {@link Lines.position} for an answer that refuses it.
     *
     * @throws {RangeError} where `offset` is no offset: not a whole number, or below 0
     */
    lineOf(offset: number): number {
        whole(offset, 'an offset');
        let [low, high] = [0, this.#starts.length];
        while (low < high) {
            const middle = Math.floor((low + high) / 2);
            if (Number(this.#starts[middle]) <= offset) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        return low;
    }

    /**
     * Where `offset` is: its line, and its column counted in `unit`.
     *
     * @throws {LinesError} `past_end` where `offset` is past the end of the text, whose end itself
     *     has a position, after the last character; and with a column in characters or UTF-16,
     *     `inside_character` where `offset` is a byte that continues a character.
     */
    position(offset: number, unit: Unit): Position {
        const length = this.#bytes.length;
        if (offset > length) {
            throw LinesError.pastEnd(offset, length);
        }
        if (!this.#names(unit, offset)) {
            let start = offset;
            while (continues(this.#bytes[start])) {
                start--;
            }
            throw LinesError.insideCharacter(start);
        }
        const line = this.lineOf(offset);
        const start = Number(this.#starts[line - 1]);
        return new Position(line, this.#countTo(unit, offset) - this.#countTo(unit, start) + 1);
    }

    /**
     * The offset of `position`, its column counted in `unit`.
     *
     * The columns of a line run from its first byte to the last byte of its line end, or to the end
     * of the text on the last line, so {@link Lines.position} and this undo each other.
     *
     * @throws {LinesError} `no_line` where the text has no such line, and `no_column` where the line
     *     has no such column, column 0 included; with a column in UTF-16, `inside_character` where
     *     the column is the second half of a surrogate pair
     */
    offset(position: Position, unit: Unit): number {
        const { line, column } = position;
        const start = this.#starts[line - 1];
        if (start === undefined) {
            throw LinesError.noLine(line, this.count());
        }
        const noColumn = LinesError.noColumn(line, column);
        if (column < 1) {
            throw noColumn;
        }
        // The last offset of the line: the last byte of its line end, or the end of the text.
        const next = this.#starts[line];
        const last = next === undefined ? this.#bytes.length : next - 1;
        const found = this.#find(unit, start, last, column - 1);
        if (found === undefined) {
            throw noColumn;
        }
        return found;
    }

    /**
     * The offset from `start` to `last` before which `before` of `unit` have started since `start`,
     * or nothing where the line ends first, or the count is below none.
     *
     * It counts from the start of the line, where the Rust crate starts at the last step of its
     * counts before the column. A string of JavaScript is at most half a billion code units, so a
     * line is counted in what one pass over it costs.
     *
     * @throws {LinesError} `inside_character` for a count that ends inside a character
     */
    #find(unit: Unit, start: number, last: number, before: number): number | undefined {
        let count = 0;
        let character = start;
        for (let at = start; at <= last && count <= before; at++) {
            if (this.#names(unit, at)) {
                if (count === before) {
                    return at;
                }
                character = at;
            }
            count += weight(unit, Number(this.#bytes[at]));
        }
        return count > before ? throwInside(character) : undefined;
    }

    /**
     * Whether a column in `unit` names the byte `at`: every byte in bytes, and only the start of a
     * character, or the end of the text, in the others.
     */
    #names(unit: Unit, at: number): boolean {
        return unit === 'byte' || !continues(this.#bytes[at]);
    }

    /** How many of `unit` start before the byte at `offset`, which is not past the end. */
    #countTo(unit: Unit, offset: number): number {
        const step = Math.floor(offset / STEP);
        const before = Number(this.#steps[step]?.[unit]);
        return before + counted(unit, this.#bytes.subarray(step * STEP, offset));
    }
}

/** Throws that the place is inside the character that starts at the byte `start`. */
function throwInside(start: number): never {
    throw LinesError.insideCharacter(start);
}
