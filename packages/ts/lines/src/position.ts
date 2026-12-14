// A line and a column, and what a column counts.

/**
 * What a column counts.
 *
 * - `byte`: bytes of UTF-8, what a parser's offsets count, and the one unit in which every byte has
 *   a column, a byte inside a character included.
 * - `char`: characters, Unicode scalar values, what a person counts, and what a compiler's or a
 *   terminal's `file:line:column` names.
 * - `utf16`: UTF-16 code units, what the Language Server Protocol counts by default, and
 *   JavaScript's strings. A character beyond U+FFFF is two of them, and no column falls between the
 *   two.
 */
export type Unit = 'byte' | 'char' | 'utf16';

/**
 * A place in a text as a person or an editor names it: a line and a column in it, both from 1.
 *
 * What the column counts is the {@link Unit} it was asked in, which a position does not carry: it
 * is the caller's to keep, as it is the editor's to know.
 */
export class Position {
    /** The line, from 1. */
    readonly line: number;
    /** The column, from 1: the first byte, character or code unit of the line is column 1. */
    readonly column: number;

    /** The column `column` of the line `line`, both from 1. */
    constructor(line: number, column: number) {
        this.line = line;
        this.column = column;
    }

    /** `line:column`, as a compiler writes one and an editor opens one. */
    toString(): string {
        return `${this.line}:${this.column}`;
    }
}

/**
 * Whether `byte` continues a character of UTF-8 rather than beginning one: never where there is no
 * byte, past the end of the text.
 */
export function continues(byte: number | undefined): boolean {
    return (Number(byte) & 0xc0) === 0x80;
}

/**
 * How many of `unit` the byte `byte` of UTF-8 begins. Every character is counted at its first byte,
 * so a byte that continues a character begins none, and only a character of four bytes, which
 * begins with `0xF0` or above, is beyond U+FFFF and two code units of UTF-16.
 */
export function weight(unit: Unit, byte: number): number {
    if (unit === 'byte') {
        return 1;
    }
    const begins = continues(byte) ? 0 : 1;
    return unit === 'utf16' && byte >= 0xf0 ? begins + 1 : begins;
}

/** How many of `unit` begin in `bytes`. */
export function counted(unit: Unit, bytes: Uint8Array): number {
    let count = 0;
    for (const byte of bytes) {
        count += weight(unit, byte);
    }
    return count;
}
