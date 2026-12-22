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
    /** Whether a line in it ends with `\r\n`. */
    readonly crlf: boolean;
    /** Whether it starts with `\n`. */
    readonly starts: boolean;
    /** Whether it ends in `\r`. */
    readonly returns: boolean;
}
/** The extent of `one` and `next` after it. */
export declare function after(one: Extent, next: Extent): Extent;
/** The bytes `start` up to `end` of `source`: of the text as it was given, or of one an edit added. */
export declare class Span implements Extent {
    #private;
    readonly source: Uint8Array;
    readonly start: number;
    readonly end: number;
    readonly lines: number;
    readonly newline: boolean;
    readonly crlf: boolean;
    constructor(source: Uint8Array, start?: number, end?: number);
    get bytes(): number;
    get starts(): boolean;
    get returns(): boolean;
    /** Its bytes, which are not copied. */
    slice(): Uint8Array;
    text(): string;
}
/** No bytes. */
export declare const NONE: Span;
/**
 * Three texts one after another: a string an edit wrote in is its two quotes, which stay as they
 * are, and what is between them.
 */
export declare class Three implements Extent {
    readonly parts: readonly [Text, Text, Text];
    readonly bytes: number;
    readonly lines: number;
    readonly newline: boolean;
    readonly crlf: boolean;
    readonly starts: boolean;
    readonly returns: boolean;
    constructor(...parts: readonly [Text, Text, Text]);
}
/** A text in as many parts as the edits left it. */
export type Text = Span | Three;
/** The string `text`, with `inside` between its quotes. */
export declare function requoted(text: Text, inside: Span): Three;
