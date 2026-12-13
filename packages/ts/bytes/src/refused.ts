/**
 * A reader's refusal of a text at a byte of it: the kind, by the name it has in every language, the
 * sentence that says why with the byte after it, and the byte, counted from 0 in the text's UTF-8,
 * and never the text, which may hold a credential. Each package's error extends it, with the name
 * of its own class and the kinds it names.
 */
export class RefusedAt<K extends string> extends Error {
    /** The kind's name, the same in every language. */
    readonly kind: K;
    /** The byte of the text the fault is at, counted from 0 in its UTF-8. */
    readonly at: number;

    /** The refusal of the kind `kind`, said by `says`, at the byte `at`. */
    constructor(kind: K, says: string, at: number) {
        super(`${says}, at byte ${at}`);
        this.kind = kind;
        this.at = at;
    }
}

/**
 * A reader's refusal of a text at a byte of it and on the line that byte is on, the shape of the
 * Rust crate `lunarlight-lines`' `Refusal`, which each reader of a format with lines names its
 * error: the kind, by the name it has in every language, the byte, counted from 0 in the text's
 * UTF-8, and its line, counted from 1, a line ending at `\n`, `\r\n` or `\r`. Its message is
 * `line 3: ` and the sentence that says why, and never quotes the text, which may hold anything its
 * author wrote, a credential included. Each reader's error extends it, with the name of its own
 * class and the kinds it names.
 */
export class RefusedOnLine<K extends string> extends Error {
    /** The kind's name, the same in every language. */
    readonly kind: K;
    /** The byte of the text the fault is at, counted from 0 in its UTF-8. */
    readonly at: number;
    /** The line the byte is on, from 1. */
    readonly line: number;

    /** The refusal of the kind `kind`, said by `says`, at the byte `at` of `bytes`. */
    constructor(kind: K, says: string, bytes: Uint8Array, at: number) {
        const line = lineOf(bytes, at);
        super(`line ${line}: ${says}`);
        this.kind = kind;
        this.at = at;
        this.line = line;
    }
}

/**
 * The line of `bytes` the byte `at` is on: one more than the line ends wholly before it. A `\r\n`
 * is one end, which a byte between its two halves is not past, and a byte past the end is on the
 * last line.
 */
function lineOf(bytes: Uint8Array, at: number): number {
    let line = 1;
    const end = Math.min(at, bytes.length);
    for (let index = 0; index < end; index++) {
        const byte = bytes[index];
        if (byte === 0x0a || (byte === 0x0d && bytes[index + 1] !== 0x0a)) {
            line++;
        }
    }
    return line;
}
