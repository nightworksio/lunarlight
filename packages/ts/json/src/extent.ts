// How long a piece of an edited text is and what its line ends are, and the pieces themselves.

import { lossy } from '@nightworksio/lunarlight-shared';

/**
 * How long a piece of text is, how many lines end in it, and with what.
 *
 * Two pieces side by side are {@link after} one another, and what that answers is what the text of
 * both would, a `\r\n` split between them included. So the place of a value is known from the
 * pieces before it, and no text is read for it twice.
 */
export interface Extent {
    readonly bytes: number;
    /** How many lines end in it. */
    readonly lines: number;
    /** Whether a line in it ends with `\n`, `\r\n` among them. */
    readonly newline: boolean;
    /**
     * Whether the first of its lines that end with `\n` ends with `\r\n`: a text is written with
     * the line end of its first line, as `firstLineEnd` of `bytes` reads it where a lone `\r`
     * ends none.
     */
    readonly crlf: boolean;
    /** Whether it starts with `\n`. */
    readonly starts: boolean;
    /** Whether it ends in `\r`. */
    readonly returns: boolean;
}

/** The extent of `one` and `next` after it. */
export function after(one: Extent, next: Extent): Extent {
    // Nothing starts and ends as what it is beside does.
    if (one.bytes === 0) {
        return next;
    }
    if (next.bytes === 0) {
        return one;
    }
    const split = one.returns && next.starts;
    return {
        bytes: one.bytes + next.bytes,
        // The two halves of a `\r\n` are counted as a line's end each.
        lines: one.lines + next.lines - Number(split),
        newline: one.newline || next.newline,
        // The first line end of both is that of `one`, or else the `\r\n` split between them, or
        // else that of `next`.
        crlf: one.newline ? one.crlf : split || next.crlf,
        starts: one.starts,
        returns: next.returns,
    };
}

/** The bytes `start` up to `end` of `source`: of the text as it was given, or of one an edit added. */
export class Span implements Extent {
    readonly source: Uint8Array;
    readonly start: number;
    readonly end: number;
    readonly lines: number;
    readonly newline: boolean;
    readonly crlf: boolean;
    /** What it says, once it is asked for: space may be long, and many an edit may ask. */
    #text: string | undefined;

    constructor(source: Uint8Array, start = 0, end: number = source.length) {
        let [lines, newline, crlf] = [0, false, false];
        let returned = false;
        for (let at = start; at < end; at += 1) {
            const byte = source[at];
            if (byte === 0x0a) {
                // Only the first `\n` says how the piece's lines end.
                crlf = newline ? crlf : returned;
                newline = true;
                lines += Number(!returned);
            }
            returned = byte === 0x0d;
            lines += Number(returned);
        }
        this.source = source;
        this.start = start;
        this.end = end;
        this.lines = lines;
        this.newline = newline;
        this.crlf = crlf;
    }

    get bytes(): number {
        return this.end - this.start;
    }

    get starts(): boolean {
        return this.source[this.start] === 0x0a;
    }

    get returns(): boolean {
        return this.source[this.end - 1] === 0x0d;
    }

    /** Its bytes, which are not copied. */
    slice(): Uint8Array {
        return this.source.subarray(this.start, this.end);
    }

    text(): string {
        this.#text ??= lossy(this.slice());
        return this.#text;
    }
}

/** No bytes. */
export const NONE: Span = new Span(new Uint8Array());

/**
 * Three texts one after another: a string an edit wrote in is its two quotes, which stay as they
 * are, and what is between them.
 */
export class Three implements Extent {
    readonly parts: readonly [Text, Text, Text];
    readonly bytes: number;
    readonly lines: number;
    readonly newline: boolean;
    readonly crlf: boolean;
    readonly starts: boolean;
    readonly returns: boolean;

    constructor(...parts: readonly [Text, Text, Text]) {
        const all = parts.reduce<Extent>(after, NONE);
        this.parts = parts;
        this.bytes = all.bytes;
        this.lines = all.lines;
        this.newline = all.newline;
        this.crlf = all.crlf;
        this.starts = all.starts;
        this.returns = all.returns;
    }
}

/** A text in as many parts as the edits left it. */
export type Text = Span | Three;

/** The string `text`, with `inside` between its quotes. */
export function requoted(text: Text, inside: Span): Three {
    if (text instanceof Three) {
        const [open, , close] = text.parts;
        return new Three(open, inside, close);
    }
    const { source, start, end } = text;
    return new Three(new Span(source, start, start + 1), inside, new Span(source, end - 1, end));
}
