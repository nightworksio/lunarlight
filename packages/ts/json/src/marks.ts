// What a text shows of how it writes its strings, gathered as it is read, for what an edit adds to
// it.

/**
 * `byte` where it is ASCII punctuation a string may hold as it is, and nothing otherwise: `"` and
 * `\` are left out, as they are always escaped.
 */
export function punctuation(byte: number): number | undefined {
    const punctuated =
        (byte >= 0x21 && byte <= 0x2f) ||
        (byte >= 0x3a && byte <= 0x40) ||
        (byte >= 0x5b && byte <= 0x60) ||
        (byte >= 0x7b && byte <= 0x7e);
    return punctuated && byte !== 0x22 && byte !== 0x5c ? byte : undefined;
}

/** The place of every character beyond ASCII among the counts of characters. */
const WIDE = 0x80;

/** Where the counts of the characters written as an escape begin, after those written as they are. */
const ESCAPED = WIDE + 1;

/** Where `/` written `\/` is counted, after both. */
const SHORT_SLASH = 2 * ESCAPED;

/** Where a hexadecimal digit of a `\u` escape that is a letter is counted, in either case. */
const LETTER = SHORT_SLASH + 1;

/** Where one that is a letter in lower case is counted. */
const LOWER = LETTER + 1;

/**
 * How a text writes its strings, as the Rust crate gathers it: how often each way is seen, so that
 * what a string shows is taken away with it when an edit takes it out.
 */
export class Marks {
    /** How often each thing is seen, at its place. */
    readonly #counts = new Uint32Array(LOWER + 1);

    /** A byte of a string written as it is: one past ASCII's last, `0x7f`, is of a wide character. */
    raw(byte: number): void {
        this.#add(Math.min(byte, WIDE), 1);
    }

    /** A character of a string, by its code, written as an escape: `\/` when `short`. */
    escaped(code: number, short: boolean): void {
        this.#add(ESCAPED + Math.min(code, WIDE), 1);
        this.#add(SHORT_SLASH, Number(short));
    }

    /**
     * A hexadecimal digit of a `\u` escape, as its byte: `0` to `9`, `A` to `F` or `a` to `f`, so
     * one from `A` on is a letter, and one from `a` on a letter in lower case.
     */
    hex(digit: number): void {
        this.#add(LETTER, Number(digit >= 0x41));
        this.#add(LOWER, Number(digit >= 0x61));
    }

    /** What `other` shows, as many `times` as is said: once where it is put in, and `-1` where it is taken out. */
    count(other: Marks, times: 1 | -1): void {
        other.#counts.forEach((seen, at) => {
            this.#add(at, times * seen);
        });
    }

    /** Whether a character beyond ASCII is written as an escape, and none as it is. */
    wide(): boolean {
        return this.#only(WIDE);
    }

    /** The ASCII punctuation that is written as an escape and never as it is. */
    escapedOnly(): Set<number> {
        const ascii = Array.from({ length: WIDE }, (_, byte) => byte);
        return new Set(ascii.filter((byte) => punctuation(byte) !== undefined && this.#only(byte)));
    }

    /** Whether `/` is written `\/` anywhere. */
    shortSlash(): boolean {
        return this.#seen(SHORT_SLASH);
    }

    /** Whether the digits of `\u` escapes have letters, all in upper case. */
    upper(): boolean {
        return this.#seen(LETTER) && !this.#seen(LOWER);
    }

    #only(character: number): boolean {
        return this.#seen(ESCAPED + character) && !this.#seen(character);
    }

    #seen(at: number): boolean {
        return this.#counts[at] !== 0;
    }

    #add(at: number, times: number): void {
        this.#counts[at] = Number(this.#counts[at]) + times;
    }
}
