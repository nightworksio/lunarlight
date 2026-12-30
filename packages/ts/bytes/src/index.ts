/**
 * The bytes of a binary structure read from the front, big-endian, each read taking what it names
 * or nothing, whether a text is hexadecimal in lower case alone, and decimal digits read within a
 * bound: the twin of the Rust crate `lunarlight-bytes`, which answers the vectors of
 * `vectors/bytes/`.
 *
 * Internal to the Lunarlight packages. What else the packages share, text as bytes and bytes as
 * text among it, is `@nightworksio/lunarlight-shared`'s.
 */

export { decimal, digits, leadingDigits } from './digits.ts';
export { isLowerHex } from './hex.ts';
export { ByteReader } from './reader.ts';
