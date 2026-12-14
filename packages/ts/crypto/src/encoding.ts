// Standard base64 and hexadecimal beside base64url, as the Rust crate's `encode_base64`,
// `decode_base64`, `encode_hex` and `decode_hex` write and read them: each written in one spelling,
// and read back as strictly as it is written, hexadecimal in either case.

import {
    type Bytes,
    base64 as padded,
    fromBase64 as strict,
    fromHex as digits,
    hex as lower,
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
