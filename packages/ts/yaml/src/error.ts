// Why a text is not read, where, and on which line.

import { RefusedOnLine, numbered } from '@nightworksio/lunarlight-bytes';

/**
 * Why a text is not read, by the name it has in every language: `syntax`, `empty`, `documents`,
 * `tag`, `merge_key`, `key`, `duplicate_key`, `alias`, `overflow`, and `too_large`, `too_deep`,
 * `too_many` and `too_long` for a text that passes a bound; and `no_path`, `mismatch`,
 * `not_scalar`, `shared` and `flow` for an edit whose path cannot be followed, and `layout` for an
 * item that cannot be added or taken out with every other value as it is.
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
    | 'flow'
    | 'layout';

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
    too_large: (limit) => `the text is longer than ${numbered(Number(limit), 'byte', 'bytes')}`,
    too_deep: (limit) => `the text nests deeper than ${limit} once its aliases are expanded`,
    too_many: (limit) =>
        `the text holds more than ${numbered(Number(limit), 'value', 'values')} once its aliases are expanded`,
    too_long: (limit) =>
        `the values say more than ${numbered(Number(limit), 'byte', 'bytes')} once the aliases are expanded`,
    no_path: () => 'the path names no value',
    mismatch: () => 'the path steps into a value of another kind',
    not_scalar: () => 'the path names a sequence or a mapping',
    shared: () => 'the path reaches its value through an alias or an anchor',
    flow: () => 'a key would be added to a flow mapping',
    layout: () => 'the item cannot be added or taken out with the rest as it is',
};

/**
 * Why a text is not read, at which byte of its UTF-8 and on which line, which counts `\n`, `\r\n`
 * and `\r` as a line's end: its `kind` is its reason's name, the word a vector expects, the same in
 * every language. It never quotes the text: a document may hold anything its author wrote, a
 * credential included, and an error is the thing most often printed. {@link YamlError.at} says
 * where to look instead: the start of the value, the key, the alias or the document that is
 * refused, the end of a text that holds no document, or where the text passes its size; for a text
 * that is not YAML, where the parser stopped.
 */
export class YamlError extends RefusedOnLine<Reason> {
    override readonly name = 'YamlError';
    /** The bound the text passed, for `too_large`, `too_deep`, `too_many` and `too_long`. */
    readonly limit: number | undefined;

    /** @internal */
    constructor(kind: Reason, bytes: Uint8Array, at: number, limit?: number) {
        super(kind, SAYS[kind](limit), bytes, at, 'all');
        this.limit = limit;
    }
}
