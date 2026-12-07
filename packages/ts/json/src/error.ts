// Why a text is not read, where, and on which line.

/**
 * Why a text is not read, by the name it has in every language: `end`, `unexpected`, `number`,
 * `escape`, `surrogate`, `control`, `trailing`, `too_large`, `too_deep`, and `repeated` where
 * the value of a text with a key written twice is asked for.
 */
export type Reason =
    | 'end'
    | 'unexpected'
    | 'number'
    | 'escape'
    | 'surrogate'
    | 'control'
    | 'trailing'
    | 'too_large'
    | 'too_deep'
    | 'repeated';

/** What each reason means, by the name it has in every language. */
const SAYS: Readonly<Record<Reason, (limit: number) => string>> = {
    end: () => 'the text ends before the value does',
    unexpected: () => 'a character stands where JSON allows none',
    number: () => 'a number is not written as JSON writes one',
    escape: () => 'a string holds a backslash that starts no escape',
    surrogate: () => 'an escape names half of a character',
    control: () => 'a string holds a control character unescaped',
    trailing: () => 'something follows the value',
    too_large: (limit) => `the text is longer than ${limit} bytes`,
    too_deep: (limit) => `the text nests deeper than ${limit}`,
    repeated: () => 'an object has a key more than once',
};

/**
 * Why a text is not read, at which byte of its UTF-8 and on which line. It never quotes the text:
 * a document may hold a credential.
 */
export class JsonError extends Error {
    override readonly name = 'JsonError';
    /** Its reason's name, the word a vector expects, the same in every language. */
    readonly kind: Reason;
    /** The byte it is at, from the start of the text. */
    readonly at: number;
    /** The line the byte is on, from 1. A line ends at `\n`, `\r\n` or `\r`. */
    readonly line: number;

    /** @internal */
    constructor(kind: Reason, bytes: Uint8Array, at: number, limit = 0) {
        const line = lineOf(bytes, at);
        super(`line ${line}: ${SAYS[kind](limit)}`);
        this.kind = kind;
        this.at = at;
        this.line = line;
    }
}

/** The line of `bytes` the byte `at` is on. */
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
