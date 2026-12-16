// Standard base64 and hexadecimal beside base64url, as the Rust crate's `encode_base64`,
// `decode_base64`, `decode_base64_into`, `encode_hex`, `decode_hex` and `is_lower_hex` write, read
// and tell them: each
// written in one spelling, and read back as strictly as it is written, hexadecimal in either case.

import {
    type Bytes,
    base64 as padded,
    fromBase64 as strict,
    fromHex as digits,
    hex as lower,
    isLowerHex as lowerOnly,
} from '@nightworksio/lunarlight-bytes';

/** `bytes` in standard base64 (RFC 4648, section 4) with its padding. */
export function base64(bytes: Uint8Array): string {
    return padded(bytes);
}

/**
 * The bytes `text` writes in standard base64, or nothing where it is not written as an encoder
 * writes it: padded, with no other character, no space or line end, and no bit set past the last
 * byte. A value with two spellings is two to whatever remembers the ones it has seen.
 */
export function fromBase64(text: string): Bytes | undefined {
    return strict(text);
}

/**
 * The bytes `text` writes in standard base64, written at the start of `into`, and how many there
 * are, as the Rust crate's `decode_base64_into` reads them into a caller's buffer: `undefined`
 * where {@link fromBase64} reads nothing, or where the bytes do not fit. A buffer of exactly their
 * length is enough. Where the answer is `undefined`, `into` may hold part of the bytes, so nothing
 * is read from it then.
 */
export function fromBase64Into(text: string, into: Uint8Array): number | undefined {
    return written(fromBase64(text), into);
}

/**
 * `read`, the bytes a decoder read, written at the start of `into`, and how many: each decoder that
 * writes into a buffer reads through the one that allocates, so the two never read a text two ways.
 */
export function written(read: Bytes | undefined, into: Uint8Array): number | undefined {
    if (read === undefined || read.length > into.length) {
        return undefined;
    }
    into.set(read);
    return read.length;
}

/** `bytes` as hexadecimal digits in lower case, two to a byte, as a digest is written. */
export function hex(bytes: Uint8Array): string {
    return lower(bytes);
}

/**
 * The bytes `text` writes as hexadecimal digits, two to a byte, in either case, or nothing where it
 * holds anything else: an odd digit, `0x`, a space or a separator.
 */
export function fromHex(text: string): Bytes | undefined {
    return digits(text);
}

/**
 * Whether every character of `text` is a hexadecimal digit in lower case, as {@link hex} writes
 * them, a digest's and a commit's names are written and W3C Trace Context writes a `traceparent`'s
 * fields: where a value has one spelling, a digit in upper case is another value's, or none. An
 * empty text is, as it holds no other; a caller that wants a length asks for it beside.
 */
export function isLowerHex(text: string): boolean {
    return lowerOnly(text);
}
