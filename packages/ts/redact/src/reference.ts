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

import { members } from './bytes.ts';

/**
 * The longest name a reference is, in bytes: as long as the longest name a marker shows, so that
 * every reference can be written as `[REDACTED:NAME]`.
 */
export const MOST_BYTES = 64;

/**
 * The longest word of a reference's name, in bytes. A value written in capitals alone is a Base32
 * secret, and the shortest that is kept for one, 80 bits, is 16 of them, so no such value is one
 * word of a name.
 */
export const MOST_WORD_BYTES = 15;

const UNDERSCORE = 0x5f;

const isCapital = members((byte) => byte >= 0x41 && byte <= 0x5a);
const isDigit = members((byte) => byte >= 0x30 && byte <= 0x39);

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
    if (bytes.length > MOST_BYTES || !isCapital(bytes[0])) {
        return false;
    }
    let start = 0;
    for (let at = 0; at <= bytes.length; at++) {
        if (at === bytes.length || bytes[at] === UNDERSCORE) {
            if (!isWord(bytes.subarray(start, at))) {
                return false;
            }
            start = at + 1;
        }
    }
    return true;
}

/** Whether `word` is one word of a reference's name. */
function isWord(word: Uint8Array): boolean {
    // Where the capitals end, which is nowhere where the word is all capitals.
    const letters = word.findIndex((byte) => !isCapital(byte));
    return (
        word.length >= 1 &&
        word.length <= MOST_WORD_BYTES &&
        (letters < 0 || word.subarray(letters).every((byte) => isDigit(byte)))
    );
}
