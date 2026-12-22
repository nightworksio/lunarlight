import { RefusedOnLine } from '../../bytes/src/index.ts';
/**
 * Why a text is not read, or an edit not made, by the name it has in every language: `end`,
 * `unexpected`, `number`, `escape`, `surrogate`, `control`, `trailing`, `too_large`, `too_deep`,
 * `repeated` where the value or the canonical form of a text with a key written twice is asked for,
 * `overflow` and `inexact` for a number that has no canonical form, `not_an_object` for bytes read
 * as one object whose value is none, and for an edit `no_path`, `mismatch`,
 * `key_exists`, `duplicate_key`, `spelling` and `range`.
 */
export type Reason = 'end' | 'unexpected' | 'number' | 'escape' | 'surrogate' | 'control' | 'trailing' | 'too_large' | 'too_deep' | 'repeated' | 'overflow' | 'inexact' | 'not_an_object' | 'no_path' | 'mismatch' | 'key_exists' | 'duplicate_key' | 'spelling' | 'range';
/**
 * Why a text is not read, or an edit not made, at which byte of its UTF-8 and on which line, which counts `\n`, `\r\n`
 * and `\r` as a line's end: its `kind` is its reason's name, the word a vector expects, the same in
 * every language. It never quotes the text: a document may hold a credential.
 */
export declare class JsonError extends RefusedOnLine<Reason> {
    readonly name = "JsonError";
    /**
     * @internal at the byte `at` of `text`, or on the line `text` where that is known.
     */
    constructor(kind: Reason, text: Uint8Array | number, at: number, limit?: number);
}
