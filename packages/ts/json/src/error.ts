// Why a text is not read, where, and on which line.

import { RefusedOnLine, numbered } from '@nightworksio/lunarlight-bytes';

/**
 * Why a text is not read, or an edit not made, by the name it has in every language: `end`,
 * `unexpected`, `number`, `escape`, `surrogate`, `control`, `trailing`, `too_large`, `too_deep`,
 * `repeated` where the value or the canonical form of a text with a key written twice is asked for,
 * `overflow` and `inexact` for a number that has no canonical form, `not_an_object` for bytes read
 * as one object whose value is none, and for an edit `no_path`, `mismatch`,
 * `key_exists`, `duplicate_key`, `spelling` and `range`.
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
    | 'range';

/** What each reason means, by the name it has in every language. */
const SAYS: Readonly<Record<Reason, (limit: number) => string>> = {
    end: () => 'the text ends before the value does',
    unexpected: () => 'a character stands where JSON allows none',
    number: () => 'a number is not written as JSON writes one',
    escape: () => 'a string holds a backslash that starts no escape',
    surrogate: () => 'an escape names half of a character',
    control: () => 'a string holds a control character unescaped',
    trailing: () => 'something follows the value',
    too_large: (limit) => `the text is longer than ${numbered(limit, 'byte', 'bytes')}`,
    too_deep: (limit) => `the text nests deeper than ${limit}`,
    repeated: () => 'an object has a key more than once',
    overflow: () => 'a number is past the largest double',
    inexact: () => 'an integer reads as a double written otherwise',
    not_an_object: () => 'the value is no object',
    no_path: () => 'the path names no value',
    mismatch: () => 'the path steps into a value of another kind',
    key_exists: () => 'the object has that key already',
    duplicate_key: () => 'the object has that key more than once',
    spelling: () => 'the new value is not spelled as JSON spells one',
    range: () => 'a replacement does not fit the text',
};

/**
 * Why a text is not read, or an edit not made, at which byte of its UTF-8 and on which line, which counts `\n`, `\r\n`
 * and `\r` as a line's end: its `kind` is its reason's name, the word a vector expects, the same in
 * every language. It never quotes the text: a document may hold a credential.
 */
export class JsonError extends RefusedOnLine<Reason> {
    override readonly name = 'JsonError';

    /**
     * @internal at the byte `at` of `text`, or on the line `text` where that is known.
     */
    constructor(kind: Reason, text: Uint8Array | number, at: number, limit = 0) {
        super(kind, SAYS[kind](limit), text, at, 'all');
    }
}
