/**
 * Text as bytes, bytes as text, Base64, SHA-256, the bounds a reader's limits hold, a date as days
 * from 1970, the moments a timestamp holds, and a source of random bytes.
 *
 * Internal to the Lunarlight packages. Every implementation reads a text as its bytes of UTF-8,
 * so a length, half a character and a byte order mark mean the same in each of them: this is the
 * one copy of the helpers that say so, so that no two packages can come to read bytes differently.
 */

export { base64, fromBase64, fromLenientBase64 } from './base64.ts';
export { counts } from './bounds.ts';
export { civil, days } from './calendar.ts';
export { JSON_DEPTH, jsonObject, jsonTree } from './json.ts';
export { Limits } from './limits.ts';
export { HOST_RANDOM, type Random } from './random.ts';
export { RefusedAt } from './refused.ts';
export { hex, Sha256, sha256 } from './sha256.ts';
export {
    EARLIEST_TIMESTAMP,
    EARLIEST_TIMESTAMP_MILLIS,
    LATEST_TIMESTAMP,
    LATEST_TIMESTAMP_MILLIS,
} from './timestamp.ts';
export {
    type Bytes,
    bytewise,
    debugQuoted,
    decoderOf,
    first,
    joined,
    longerThan,
    lossy,
    lower,
    same,
    textOf,
    trimmedAscii,
    trimmedEnd,
    upper,
    utf8,
    validUpTo,
    wellFormed,
    widthOf,
} from './text.ts';
