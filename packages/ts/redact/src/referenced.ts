// Whether bytes are the name of a secret, and plainly no secret itself, by the package's own code,
// which the redactor's own engine asks and `reference` answers with where no module is in use.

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
 * Whether `bytes`, a text's UTF-8, are plainly the name of a secret and no secret: words of capitals,
 * each with digits after it or none, or of digits alone, joined by `_`, beginning with a capital.
 * Each word is at most {@link MOST_WORD_BYTES} bytes long and the name at most {@link MOST_BYTES}.
 */
export function isReferenceName(bytes: Uint8Array): boolean {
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
