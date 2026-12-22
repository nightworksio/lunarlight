/**
 * `byte` where it is ASCII punctuation a string may hold as it is, and nothing otherwise: `"` and
 * `\` are left out, as they are always escaped.
 */
export declare function punctuation(byte: number): number | undefined;
/**
 * How a text writes its strings, as the Rust crate gathers it: how often each way is seen, so that
 * what a string shows is taken away with it when an edit takes it out.
 */
export declare class Marks {
    #private;
    /** A byte of a string written as it is: one past ASCII's last, `0x7f`, is of a wide character. */
    raw(byte: number): void;
    /** A character of a string, by its code, written as an escape: `\/` when `short`. */
    escaped(code: number, short: boolean): void;
    /**
     * A hexadecimal digit of a `\u` escape, as its byte: `0` to `9`, `A` to `F` or `a` to `f`, so
     * one from `A` on is a letter, and one from `a` on a letter in lower case.
     */
    hex(digit: number): void;
    /** What `other` shows, as many `times` as is said: once where it is put in, and `-1` where it is taken out. */
    count(other: Marks, times: 1 | -1): void;
    /** Whether a character beyond ASCII is written as an escape, and none as it is. */
    wide(): boolean;
    /** The ASCII punctuation that is written as an escape and never as it is. */
    escapedOnly(): Set<number>;
    /** Whether `/` is written `\/` anywhere. */
    shortSlash(): boolean;
    /** Whether the digits of `\u` escapes have letters, all in upper case. */
    upper(): boolean;
}
