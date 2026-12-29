// Why a text is not read, where, and on which line.

import { Refusal, onLine } from '@nightworksio/lunarlight-lines';
import { type Message, refused, type Said, type Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Why a text is not read, by the name it has in every language: `syntax`, `empty`, `documents`,
 * `tag`, `merge_key`, `key`, `duplicate_key`, `alias`, `overflow`, and `too_large`, `too_deep`,
 * `too_many` and `too_long` for a text that passes a bound; and `no_path`, `mismatch`,
 * `not_scalar`, `shared` and `flow` for an edit whose path cannot be followed, `layout` for an
 * item that cannot be added or taken out with every other value as it is, and `long_key` for a key
 * added that would be written in more than 1024 characters, which a reader takes for no key on its
 * line.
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
    | 'layout'
    | 'long_key';

/** What each reason says, with the limit it went past where it has one. */
const SAID: Readonly<Record<Reason, (limit: number) => Message>> = {
    syntax: () => messages.kindSyntax(),
    empty: () => messages.kindEmpty(),
    documents: () => messages.kindDocuments(),
    tag: () => messages.kindTag(),
    merge_key: () => messages.kindMergeKey(),
    key: () => messages.kindKey(),
    duplicate_key: () => messages.kindDuplicateKey(),
    alias: () => messages.kindAlias(),
    overflow: () => messages.kindOverflow(),
    too_large: refused.textTooLong,
    too_deep: messages.kindTooDeep,
    too_many: messages.kindTooMany,
    too_long: messages.kindTooLong,
    no_path: () => messages.kindNoPath(),
    mismatch: () => messages.kindMismatch(),
    not_scalar: () => messages.kindNotScalar(),
    shared: () => messages.kindShared(),
    flow: () => messages.kindFlow(),
    layout: () => messages.kindLayout(),
    long_key: () => messages.kindLongKey(),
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
export class YamlError extends Refusal<Reason> implements Says {
    override readonly name = 'YamlError';
    /** The bound the text passed, for `too_large`, `too_deep`, `too_many` and `too_long`. */
    readonly limit: number | undefined;
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: Reason, bytes: Uint8Array, at: number, limit?: number) {
        const fault = SAID[kind](limit ?? 0);
        super(kind, fault.english, bytes, at, 'all');
        this.limit = limit;
        this.said = onLine(this.line, fault).said;
    }
}
