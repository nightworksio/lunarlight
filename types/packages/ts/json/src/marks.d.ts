/**
 * `byte` where it is ASCII punctuation a string may hold as it is, and nothing otherwise: `"` and
 * `\` are left out, as they are always escaped.
 */
export declare function punctuation(byte: number): number | undefined;
/** How a document writes its strings, as the Rust crate's reader gathers it. */
export declare class Marks {
    /** A character beyond ASCII written as itself. */
    wideRaw: boolean;
    /** A character beyond ASCII written as an escape. */
    wideEscaped: boolean;
    /**
     * The ASCII punctuation written as itself, a flag for each byte: the reader marks every byte of
     * every string, so a mark is one store.
     */
    readonly written: Uint8Array;
    /** The ASCII punctuation written as an escape, a flag for each byte. */
    readonly escapes: Uint8Array;
    /** `/` written `\/`. */
    shortSlash: boolean;
    /** A hexadecimal digit of a `\u` escape that is a letter, in either case. */
    letter: boolean;
    /** One that is a letter in lower case. */
    lower: boolean;
    /** A byte of a string written as it is: one past ASCII's last, `0x7f`, is of a wide character. */
    raw(byte: number): void;
    /** A character of a string, by its code, written as an escape: `\/` when `short`. */
    escaped(code: number, short: boolean): void;
    /**
     * A hexadecimal digit of a `\u` escape, as its byte: `0` to `9`, `A` to `F` or `a` to `f`, so
     * one from `A` on is a letter, and one from `a` on a letter in lower case.
     */
    hex(digit: number): void;
}
/** The punctuation `escapes` holds and `written` does not: what a document escapes and never writes as it is. */
export declare function escapedOnly(marks: Marks): Set<number>;
