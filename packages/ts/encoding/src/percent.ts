// Percent-encoding, as RFC 3986 writes it (section 2.1), as the Rust crate
// `lunarlight-encoding` writes and reads it in its `percent` module: one encoder and one decoder
// over bytes, so that every part of a URL is written and read alike, and a form's value written as
// a form writes it. The decoder does not read `+` as a space: that is a form's rule, not a URL's.

import { hexDigit } from './hex.ts';

/** The unreserved characters (RFC 3986, section 2.3), which mean the same escaped or not. */
export const UNRESERVED = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~';

/**
 * What a form keeps, as the WHATWG URL standard writes `application/x-www-form-urlencoded`:
 * letters, digits and `*-._`, and not `~`. A form writes a space as `+`, which is the caller's to
 * do: the encoder escapes it.
 */
export const FORM_KEPT = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789*-._';

/** The digits an escape is written in: upper case, as RFC 3986 asks of a producer. */
const DIGITS = '0123456789ABCDEF';

/** What starts an escape. */
const PERCENT = 0x25;

const ENCODER = new TextEncoder();

/** `text` as its bytes: a text's UTF-8, half a character written as U+FFFD, or the bytes it is. */
function bytesOf(text: Uint8Array | string): Uint8Array {
    return typeof text === 'string' ? ENCODER.encode(text) : text;
}

/**
 * `byte` as `%` and two upper-case hexadecimal digits: the one escape {@link percentEncode}
 * writes, for an encoder that chooses what to escape by a rule of its own.
 */
export function percentEscape(byte: number): string {
    return `%${DIGITS.charAt(byte >> 4)}${DIGITS.charAt(byte & 15)}`;
}

/**
 * The byte the escape at `at` of `bytes` names: nothing where `bytes` does not hold a `%` and two
 * hexadecimal digits there, in either case. The one escape {@link percentDecode} reads, for a
 * decoder that says for itself what a `%` that starts none is.
 */
export function unescaped(bytes: Uint8Array, at: number): number | undefined {
    const high = hexDigit(bytes[at + 1]);
    const low = hexDigit(bytes[at + 2]);
    return bytes[at] === PERCENT && high !== undefined && low !== undefined
        ? high * 16 + low
        : undefined;
}

/**
 * `bytes`, or a text's UTF-8, with every byte but the characters of `base`, the unreserved ones or
 * a form's, and the ASCII characters of `kept` written as `%` and two upper-case hexadecimal
 * digits. A character past ASCII is not kept.
 *
 * A `%` in `kept` is for a text that is escaped already, such as a link a service wrote: a `%`
 * that starts an escape, two hexadecimal digits after it, is kept with them, its digits in the case
 * they are in, so the escape is not escaped again, and a `%` that starts none is written `%25`.
 */
export function percentEncode(
    bytes: Uint8Array | string,
    kept = '',
    base: string = UNRESERVED,
): string {
    const held = new Set(`${base}${kept}`.replace(/[^\0-\x7f]/gu, ''));
    const escapes = held.has('%');
    const written = bytesOf(bytes);
    let encoded = '';
    // The loop ends at the first index the bytes do not reach.
    for (let at = 0, byte = written[at]; byte !== undefined; at += 1, byte = written[at]) {
        const character = String.fromCodePoint(byte);
        if (byte === PERCENT) {
            if (escapes && unescaped(written, at) !== undefined) {
                for (const escaped of written.subarray(at, at + 3)) {
                    encoded += String.fromCodePoint(escaped);
                }
                at += 2;
                continue;
            }
        } else if (held.has(character)) {
            encoded += character;
            continue;
        }
        encoded += percentEscape(byte);
    }
    return encoded;
}

/**
 * `bytes`, or a text's UTF-8, as a form writes a value, as the WHATWG URL standard writes
 * `application/x-www-form-urlencoded`: what {@link FORM_KEPT} keeps as it is, a space as `+`, and
 * every other byte escaped, a `+` among them.
 */
export function percentForm(bytes: Uint8Array | string): string {
    // Each `%` written starts an escape, a `%` of the text among them, so a `%20` is a space.
    return percentEncode(bytes, '', FORM_KEPT).replaceAll('%20', '+');
}

/**
 * The bytes `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte
 * they name and anything else as itself: a `%` without two hexadecimal digits after it is a `%`.
 * `text` may be bytes, which need be no UTF-8, as a body a form was sent in. They are written into
 * one buffer as long as `text`, which no decoding outgrows, and a view of what was written is
 * answered.
 */
export function percentDecode(text: Uint8Array | string): Uint8Array<ArrayBuffer> {
    const written = bytesOf(text);
    const bytes = new Uint8Array(written.length);
    let length = 0;
    for (let at = 0; at < written.length; at += 1) {
        const named = unescaped(written, at);
        bytes[length] = named ?? Number(written[at]);
        // The two digits of an escape are read with it.
        at += named === undefined ? 0 : 2;
        length += 1;
    }
    return bytes.subarray(0, length);
}
