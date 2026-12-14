// What a document shows of how it writes its strings, gathered as it is read, for what an edit
// adds to it.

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

/** How a document writes its strings, as the Rust crate's reader gathers it. */
export class Marks {
    /** A character beyond ASCII written as itself. */
    wideRaw = false;
    /** A character beyond ASCII written as an escape. */
    wideEscaped = false;
    /**
     * The ASCII punctuation written as itself, a flag for each byte: the reader marks every byte of
     * every string, so a mark is one store.
     */
    readonly written: Uint8Array = new Uint8Array(0x80);
    /** The ASCII punctuation written as an escape, a flag for each byte. */
    readonly escapes: Uint8Array = new Uint8Array(0x80);
    /** `/` written `\/`. */
    shortSlash = false;
    /** A hexadecimal digit of a `\u` escape that is a letter, in either case. */
    letter = false;
    /** One that is a letter in lower case. */
    lower = false;

    /** A byte of a string written as it is: one past ASCII's last, `0x7f`, is of a wide character. */
    raw(byte: number): void {
        this.wideRaw ||= byte > 0x7f;
        add(this.written, byte);
    }

    /** A character of a string, by its code, written as an escape: `\/` when `short`. */
    escaped(code: number, short: boolean): void {
        this.wideEscaped ||= code >= 0x80;
        this.shortSlash ||= short;
        add(this.escapes, code);
    }

    /**
     * A hexadecimal digit of a `\u` escape, as its byte: `0` to `9`, `A` to `F` or `a` to `f`, so
     * one from `A` on is a letter, and one from `a` on a letter in lower case.
     */
    hex(digit: number): void {
        this.letter ||= digit >= 0x41;
        this.lower ||= digit >= 0x61;
    }
}

/** `code` into `flags`, where it is punctuation. */
function add(flags: Uint8Array, code: number): void {
    const punctuated = punctuation(code);
    if (punctuated !== undefined) {
        flags[punctuated] = 1;
    }
}

/** The punctuation `escapes` holds and `written` does not: what a document escapes and never writes as it is. */
export function escapedOnly(marks: Marks): Set<number> {
    const only = new Set<number>();
    marks.escapes.forEach((escaped, byte) => {
        if (escaped === 1 && marks.written[byte] === 0) {
            only.add(byte);
        }
    });
    return only;
}
