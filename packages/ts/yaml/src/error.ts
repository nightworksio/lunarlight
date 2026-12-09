// Why a text is not read, where, and on which line.

/**
 * Why a text is not read, by the name it has in every language: `syntax`, `empty`, `documents`,
 * `tag`, `merge_key`, `key`, `duplicate_key`, `alias`, `overflow`, and `too_large`, `too_deep`,
 * `too_many` and `too_long` for a text that passes a bound; and `no_path`, `mismatch`,
 * `not_scalar`, `shared` and `flow` for an edit whose path cannot be followed.
 */
export type Reason =
    | 'syntax'
    | 'empty'
    | 'documents'
    | 'tag'
    | 'merge_key'
    | 'key'
    | 'duplicate_key'
    | 'alias'
    | 'overflow'
    | 'too_large'
    | 'too_deep'
    | 'too_many'
    | 'too_long'
    | 'no_path'
    | 'mismatch'
    | 'not_scalar'
    | 'shared'
    | 'flow';

/** What each reason means, with the limit it went past where it has one. */
const SAYS: Readonly<Record<Reason, (limit: number | undefined) => string>> = {
    syntax: () => 'the text is not YAML',
    empty: () => 'the text holds no document',
    documents: () => 'the text holds more than one document',
    tag: () => 'a value is written with a tag',
    merge_key: () => 'a mapping has a merge key',
    key: () => 'a key is not a scalar',
    duplicate_key: () => 'a mapping has a key twice',
    alias: () => 'an alias names the value it is inside',
    overflow: () => 'an integer is larger than 64 bits hold',
    too_large: (limit) => `the text is longer than ${limit} bytes`,
    too_deep: (limit) => `the text nests deeper than ${limit} once its aliases are expanded`,
    too_many: (limit) => `the text holds more than ${limit} values once its aliases are expanded`,
    too_long: (limit) => `the values say more than ${limit} bytes once the aliases are expanded`,
    no_path: () => 'the path names no value',
    mismatch: () => 'the path steps into a value of another kind',
    not_scalar: () => 'the path names a sequence or a mapping',
    shared: () => 'the path reaches its value through an alias or an anchor',
    flow: () => 'a key would be added to a flow mapping',
};

/**
 * Why a text is not read, at which byte of its UTF-8 and on which line. It never quotes the text:
 * a document may hold anything its author wrote, a credential included, and an error is the thing
 * most often printed. {@link YamlError.at} says where to look instead.
 */
export class YamlError extends Error {
    override readonly name = 'YamlError';
    /** Its reason's name, the word a vector expects, the same in every language. */
    readonly kind: Reason;
    /**
     * The byte it is at, from the start of the text: the start of the value, the key, the alias or
     * the document that is refused, the end of a text that holds no document, or where the text
     * passes its size. For a text that is not YAML, where the parser stopped.
     */
    readonly at: number;
    /** The line the byte is on, from 1. A line ends at `\n`, `\r\n` or `\r`. */
    readonly line: number;
    /** The bound the text passed, for `too_large`, `too_deep`, `too_many` and `too_long`. */
    readonly limit: number | undefined;

    /** @internal */
    constructor(kind: Reason, bytes: Uint8Array, at: number, limit?: number) {
        const line = lineOf(bytes, at);
        super(`line ${line}: ${SAYS[kind](limit)}`);
        this.kind = kind;
        this.at = at;
        this.line = line;
        this.limit = limit;
    }
}

/**
 * The line of `bytes` the byte `at` is on: one more than the line ends wholly before it. A `\r\n`
 * is one end, which a byte between its two halves is not past.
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
