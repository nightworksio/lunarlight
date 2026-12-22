import { type Bytes } from '../../bytes/src/index.ts';
/** `bytes` in standard base64 (RFC 4648, section 4) with its padding. */
export declare function base64(bytes: Uint8Array): string;
/**
 * The bytes `text` writes in standard base64, or nothing where it is not written as an encoder
 * writes it: padded, with no other character, no space or line end, and no bit set past the last
 * byte. A value with two spellings is two to whatever remembers the ones it has seen.
 */
export declare function fromBase64(text: string): Bytes | undefined;
/**
 * The bytes `text` writes in standard base64, written at the start of `into`, and how many there
 * are, as the Rust crate's `decode_base64_into` reads them into a caller's buffer: `undefined`
 * where {@link fromBase64} reads nothing, or where the bytes do not fit. A buffer of exactly their
 * length is enough. Where the answer is `undefined`, `into` may hold part of the bytes, so nothing
 * is read from it then.
 */
export declare function fromBase64Into(text: string, into: Uint8Array): number | undefined;
/**
 * `read`, the bytes a decoder read, written at the start of `into`, and how many: each decoder that
 * writes into a buffer reads through the one that allocates, so the two never read a text two ways.
 */
export declare function written(read: Bytes | undefined, into: Uint8Array): number | undefined;
/** `bytes` as hexadecimal digits in lower case, two to a byte, as a digest is written. */
export declare function hex(bytes: Uint8Array): string;
/**
 * The bytes `text` writes as hexadecimal digits, two to a byte, in either case, or nothing where it
 * holds anything else: an odd digit, `0x`, a space or a separator.
 */
export declare function fromHex(text: string): Bytes | undefined;
/**
 * Whether every character of `text` is a hexadecimal digit in lower case, as {@link hex} writes
 * them, a digest's and a commit's names are written and W3C Trace Context writes a `traceparent`'s
 * fields: where a value has one spelling, a digit in upper case is another value's, or none. An
 * empty text is, as it holds no other; a caller that wants a length asks for it beside.
 */
export declare function isLowerHex(text: string): boolean;
