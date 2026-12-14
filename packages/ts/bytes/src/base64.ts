import type { Bytes } from './text.ts';

/** Standard Base64's 64 characters, each at the place of its value (RFC 4648, section 4). */
export const BASE64_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

/** Base64url's 64 characters, each at the place of its value (RFC 4648, section 5). */
export const BASE64URL_ALPHABET =
    'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';

/** The value of each character of {@link BASE64_ALPHABET}. */
const VALUES = new Map(Array.from(BASE64_ALPHABET, (character, value) => [character, value]));

/** `bytes` in standard Base64, padded unless told otherwise. */
export function base64(bytes: Uint8Array, padded = true): string {
    let written = '';
    for (let at = 0; at < bytes.length; at += 3) {
        const [a = 0, b = 0, c = 0] = bytes.subarray(at, at + 3);
        const group = (a << 16) | (b << 8) | c;
        const characters = Math.min(bytes.length - at, 3) + 1;
        for (let index = 0; index < 4; index += 1) {
            written +=
                index < characters ? BASE64_ALPHABET.charAt((group >> (18 - 6 * index)) & 63) : '=';
        }
    }
    return padded ? written : written.replaceAll('=', '');
}

/**
 * The bytes the standard Base64 `text` holds, or nothing where it is not written exactly as an
 * encoder writes it: padded, without a space, and with no bit left over that is set. Read any
 * looser, one signature or one body has many spellings.
 */
export function fromBase64(text: string): Bytes | undefined {
    // The padding is passed over as no Base64, and what is not written as it is written again is
    // refused, a length that is no multiple of four among it.
    const decoded = decode(text);
    return base64(decoded) === text ? decoded : undefined;
}

/**
 * The bytes the Base64 `text` holds, read as leniently as a secret may be hidden in it: padded or
 * not, with bits left over, and without a last character that is not enough for a byte. A
 * character that is no Base64, the padding among them, is passed over, and counts for nothing.
 */
export function fromLenientBase64(text: string): Bytes {
    return decode(text);
}

/**
 * The bytes `text` holds, passing over each character that is no Base64. Bits that are not enough
 * for a byte, as a last character alone is not, are left over.
 */
function decode(text: string): Bytes {
    const out: number[] = [];
    let bits = 0;
    let held = 0;
    for (const character of text) {
        const value = VALUES.get(character);
        if (value !== undefined) {
            bits = (bits << 6) | value;
            held += 6;
            if (held >= 8) {
                held -= 8;
                out.push((bits >> held) & 0xff);
            }
            bits &= (1 << held) - 1;
        }
    }
    return Uint8Array.from(out);
}
