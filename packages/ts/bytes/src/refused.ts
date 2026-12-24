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
 * UTF-8, and its line, counted from 1 by the line ends of the reader's format, as `lines`' `Ends`
 * names them: `all`, `\n`, `\r\n` and a lone `\r`, or `newline`, `\n` and `\r\n` alone. Its
 * message is `line 3: ` and the sentence that says why, and never quotes the text, which may hold
 * anything its author wrote, a credential included. Each reader's error extends it, with the name
 * of its own class, the kinds it names and the line ends of its format.
 */
export class RefusedOnLine<K extends string> extends Error {
    /** The kind's name, the same in every language. */
    readonly kind: K;
    /** The byte of the text the fault is at, counted from 0 in its UTF-8. */
    readonly at: number;
    /** The line the byte is on, from 1. */
    readonly line: number;

    /**
     * The refusal of the kind `kind`, said by `says`, at the byte `at` of `text`, on the line
     * `ends` counts it on, or, where a reader knows that line already, on the line `text`.
     */
    constructor(
        kind: K,
        says: string,
        text: Uint8Array | number,
        at: number,
        ends: 'all' | 'newline',
    ) {
        const line = typeof text === 'number' ? text : lineAt(text, at, ends === 'all');
        super(`line ${line}: ${says}`);
        this.kind = kind;
        this.at = at;
        this.line = line;
    }
}

/**
 * The line of `bytes`, which need not all be UTF-8, that the byte `at` is on, from 1: one more than
 * the line ends wholly before it. `\n` and `\r\n` end a line, and so does a lone `\r` unless `lone`
 * is false. A `\r\n` is one end, which a byte between its two halves is not past, and a byte past
 * the end is on the last line. A line end is a byte of ASCII, which UTF-8 never puts inside a
 * character, so a line ends where it does whatever the bytes around it are. This is the one count
 * of a line from bytes: a refusal's, and the one `lines` answers.
 */
export function lineAt(bytes: Uint8Array, at: number, lone = true): number {
    let line = 1;
    const end = Math.min(at, bytes.length);
    for (let index = 0; index < end; index++) {
        const byte = bytes[index];
        if (byte === 0x0a || (lone && byte === 0x0d && bytes[index + 1] !== 0x0a)) {
            line++;
        }
    }
    return line;
}

/**
 * The line end the first line of `text` ends in, `\n`, `\r\n` or `\r`, or nothing for a text of
 * one line. A lone `\r` ends a line unless `lone` is false, where it is a character of its line and
 * a `\r` just before the first `\n` is that line end's own. `text` is a string or its characters,
 * one to an element.
 *
 * This is the one answer to which line end a text is written with, as the Rust crate
 * `lunarlight-lines`' `first_end` gives it: a text whose lines end in more than one way is added to
 * with its first, by every editor alike.
 */
export function firstLineEnd(
    text: Iterable<string>,
    lone = true,
): '\n' | '\r\n' | '\r' | undefined {
    // Whether the character before is a `\r`: what follows says whether it ends a line alone.
    let returned = false;
    for (const character of text) {
        if (character === '\n') {
            return returned ? '\r\n' : '\n';
        }
        if (returned && lone) {
            return '\r';
        }
        returned = character === '\r';
    }
    return returned && lone ? '\r' : undefined;
}
