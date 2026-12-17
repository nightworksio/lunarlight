// Whether a text is the name of a secret, and plainly no secret itself.
//
// A configuration says where a secret lives by its name: `SERVER_TOKEN`, `S3_KEY`. A redactor leaves
// such a name under a key the caller declares as a reference, and in a marker that names a secret,
// `[REDACTED:SERVER_TOKEN]`. A program that keeps secrets by name holds its own names to the same
// form, so that each one it writes is one a redactor leaves, and none is a value that a redactor
// would have to take.
//
// The form is one no random value takes: words of capitals, each with digits after it or none, or of
// digits alone, joined by `_` and beginning with a capital. A value of small letters, of capitals and
// small letters, of a digit before a capital, or of a word longer than `MOST_WORD_BYTES`, reads as a
// random one, and is none.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { MOST_BYTES, MOST_WORD_BYTES, isReferenceName } from './referenced.ts';
import { isReferenceBy } from './wasm.ts';

export { MOST_BYTES, MOST_WORD_BYTES };

/**
 * Whether `name` is plainly the name of a secret and no secret: words of capitals, each with digits
 * after it or none, or of digits alone, joined by `_`, beginning with a capital: `SERVER_TOKEN`,
 * `S3_KEY`, `DISCORD_2_WEBHOOK`. Each word is at most {@link MOST_WORD_BYTES} bytes long and the name
 * at most {@link MOST_BYTES}. A text is read as its UTF-8.
 *
 * ```ts
 * reference.isReference('SERVER_TOKEN'); // true
 * reference.isReference('2FA_KEY'); // false: a digit before a capital
 * reference.isReference('JBSWY3DPEHPK3PXP'); // false: a Base32 seed
 * ```
 */
export function isReference(name: string | Uint8Array): boolean {
    const bytes = typeof name === 'string' ? utf8(name) : name;
    return isReferenceBy(bytes) ?? isReferenceName(bytes);
}
