// Why a text is not read, where, and on which line.

import { Refusal, onLine } from '@nightworksio/lunarlight-lines';
import { type Message, refused, type Said, type Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Why a text is not read, or an edit not made, by the name it has in every language: `end`,
 * `unexpected`, `number`, `escape`, `surrogate`, `control`, `trailing`, `too_large`, `too_deep`,
 * `repeated` where the value or the canonical form of a text with a key written twice is asked for,
 * `overflow` and `inexact` for a number that has no canonical form, `not_an_object` for bytes read
 * as one object whose value is none, and for an edit `no_path`, `mismatch`,
 * `key_exists`, `duplicate_key`, `spelling` and `range`, and `too_wide` for an indent of more
 * spaces than `MOST_INDENT`.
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
    | 'repeated'
    | 'overflow'
    | 'inexact'
    | 'not_an_object'
    | 'no_path'
    | 'mismatch'
    | 'key_exists'
    | 'duplicate_key'
    | 'spelling'
    | 'range'
    | 'too_wide';

/** What each reason means, by the name it has in every language. */
const SAID: Readonly<Record<Reason, (limit: number) => Message>> = {
    end: messages.kindEnd,
    unexpected: messages.kindUnexpected,
    number: messages.kindNumber,
    escape: messages.kindEscape,
    surrogate: messages.kindSurrogate,
    control: messages.kindControl,
    trailing: messages.kindTrailing,
    too_large: refused.textTooLong,
    too_deep: refused.tooDeep,
    repeated: messages.kindRepeated,
    overflow: messages.kindOverflow,
    inexact: messages.kindInexact,
    not_an_object: messages.kindNotAnObject,
    no_path: messages.kindNoPath,
    mismatch: messages.kindMismatch,
    key_exists: messages.kindKeyExists,
    duplicate_key: messages.kindDuplicateKey,
    spelling: messages.kindSpelling,
    range: messages.kindRange,
    too_wide: messages.kindTooWide,
};

/**
 * Why a text is not read, or an edit not made, at which byte of its UTF-8 and on which line, which counts `\n`, `\r\n`
 * and `\r` as a line's end: its `kind` is its reason's name, the word a vector expects, the same in
 * every language. It never quotes the text: a document may hold a credential.
 */
export class JsonError extends Refusal<Reason> implements Says {
    override readonly name = 'JsonError';
    /** What it says, in no language. */
    readonly said: Said;

    /**
     * @internal at the byte `at` of `text`, or on the line `text` where that is known.
     */
    constructor(kind: Reason, text: Uint8Array | number, at: number, limit = 0) {
        const fault = SAID[kind](limit);
        super(kind, fault.english, text, at, 'all');
        this.said = onLine(this.line, fault).said;
    }
}
