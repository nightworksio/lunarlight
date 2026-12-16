// Percent-encoding, as RFC 3986 writes it (section 2.1), as the Rust crate's `percent` module
// writes and reads it: one encoder and two decoders, so that every part of a URL is written and read
// alike, and a form's value written as a form writes it. Neither decoder reads `+` as a space: that
// is a form's rule, not a URL's.

import {
    type Bytes,
    lossy,
    RefusedAt,
    upperHex,
    utf8,
    validUpTo,
} from '@nightworksio/lunarlight-bytes';

/** The unreserved characters (RFC 3986, section 2.3), which mean the same escaped or not. */
export const UNRESERVED = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~';

/**
 * What a form keeps, as the WHATWG URL standard writes `application/x-www-form-urlencoded`: letters,
 * digits and `*-._`, and not `~`. A form writes a space as `+`, which is the caller's to do: the
 * encoder escapes it.
 */
export const FORM_KEPT = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789*-._';

/** What makes a text unreadable to {@link percentDecodeText}, by its name in every language. */
export type PercentKind = 'escape' | 'text';

const SAYS: Readonly<Record<PercentKind, string>> = {
    escape: 'a `%` is not followed by two hexadecimal digits',
    text: 'what the text decodes to is not UTF-8',
};

/**
 * Why a text could not be decoded, and the byte it is at: never the text, as a value in a URL may
 * be a credential.
 */
export class PercentError extends RefusedAt<PercentKind> {
    override readonly name = 'PercentError';

    /** @internal */
    constructor(kind: PercentKind, at: number) {
        super(kind, SAYS[kind], at);
    }
}

/**
 * `bytes`, or a text's UTF-8, with every byte but the characters of `base`, the unreserved ones or a
 * form's, and the ASCII characters of `kept` written as `%` and two upper-case hexadecimal digits.
 * A character past ASCII is not kept.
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
    const written = typeof bytes === 'string' ? utf8(bytes) : bytes;
    let encoded = '';
    // The loop ends at the first index the bytes do not reach.
    for (let at = 0, byte = written[at]; byte !== undefined; at += 1, byte = written[at]) {
        const character = String.fromCodePoint(byte);
        if (character === '%') {
            if (
                escapes &&
                digit(written[at + 1]) !== undefined &&
                digit(written[at + 2]) !== undefined
            ) {
                encoded += String.fromCodePoint(...written.subarray(at, at + 3));
                at += 2;
                continue;
            }
        } else if (held.has(character)) {
            encoded += character;
            continue;
        }
        encoded += `%${upperHex(byte, 2)}`;
    }
    return encoded;
}

/**
 * Whether `value` can be a whole segment of a path, written by {@link percentEncode}: it is not
 * empty, `.` or `..`, which a URL reads as no segment or as climbing out of one, however it is
 * encoded.
 */
export function isSegmentValue(value: string): boolean {
    return value !== '' && value !== '.' && value !== '..';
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
 * The name and the value of each field of `written`, a form, a query or the body a form was sent in,
 * in the order they are written and decoded as the URL Standard decodes them: `+` is a space, `%2F`
 * its byte, and what is then no UTF-8 is U+FFFD. A field without `=` has an empty value, and
 * nothing between two `&` is no field.
 */
export function formFields(written: string | Uint8Array): [string, string][] {
    // The form is cut where it is written and each part decoded as its bytes: a decoder of text
    // would replace half a character that the other half follows encoded. Each part is a view of
    // the bytes, so nothing is copied before it is decoded.
    const bytes = typeof written === 'string' ? utf8(written) : written;
    const fields: [string, string][] = [];
    for (let at = 0; ;) {
        const ampersand = bytes.indexOf(0x26, at);
        const end = ampersand === -1 ? bytes.length : ampersand;
        const field = bytes.subarray(at, end);
        if (field.length > 0) {
            const equals = field.indexOf(0x3d);
            fields.push(
                equals < 0
                    ? [formDecoded(field), '']
                    : [
                          formDecoded(field.subarray(0, equals)),
                          formDecoded(field.subarray(equals + 1)),
                      ],
            );
        }
        if (end === bytes.length) {
            return fields;
        }
        at = end + 1;
    }
}

/** `part` with `+` as a space and each `%2F` as its byte, as UTF-8. */
function formDecoded(part: Uint8Array): string {
    return lossy(decoded(part, true).bytes);
}

/**
 * The bytes `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte
 * they name and anything else as itself: a `%` without two hexadecimal digits after it is a `%`.
 * `text` may be bytes, which need be no UTF-8, as a body a form was sent in.
 */
export function percentDecode(text: string | Uint8Array): Bytes {
    return decoded(typeof text === 'string' ? utf8(text) : text, false).bytes;
}

/**
 * The text `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte they
 * name: a {@link PercentError} at a `%` without two hexadecimal digits after it, or at the first byte
 * of the text whose decoding is no UTF-8.
 */
export function percentDecodeText(text: string): string {
    const written = utf8(text);
    const { bytes, broken } = decoded(written, false);
    if (broken !== undefined) {
        throw new PercentError('escape', broken);
    }
    const valid = validUpTo(bytes);
    if (valid < bytes.length) {
        throw new PercentError('text', writtenAt(written, valid));
    }
    // Every byte is part of a whole character, so nothing is replaced.
    return lossy(bytes);
}

/**
 * Where in `written`, whose every `%` starts an escape, the decoded byte at `index` is written: each
 * byte decoded before it is one byte of `written`, or the three of the escape that names it.
 */
function writtenAt(written: Uint8Array, index: number): number {
    let at = 0;
    for (let left = index; left > 0; left -= 1) {
        at += written[at] === 0x25 ? 3 : 1;
    }
    return at;
}

/**
 * The bytes `written` names, `+` among them as a space where `plus` says so, and the first `%` that
 * starts no escape. They are written into one buffer as long as `written`, which no decoding
 * outgrows, and a view of what was written is answered.
 */
function decoded(written: Uint8Array, plus: boolean): { bytes: Bytes; broken: number | undefined } {
    const bytes = new Uint8Array(written.length);
    let length = 0;
    let broken: number | undefined;
    for (let at = 0; at < written.length; at += 1) {
        const byte = Number(written[at]);
        const high = digit(written[at + 1]);
        const low = digit(written[at + 2]);
        if (byte === 0x25 && high !== undefined && low !== undefined) {
            bytes[length] = high * 16 + low;
            // The two digits are read with it.
            at += 2;
        } else {
            if (byte === 0x25) {
                broken ??= at;
            }
            bytes[length] = plus && byte === 0x2b ? 0x20 : byte;
        }
        length += 1;
    }
    return { bytes: bytes.subarray(0, length), broken };
}

/** The value of the hexadecimal digit `byte`, in either case, where it is one. */
function digit(byte: number | undefined): number | undefined {
    if (byte === undefined) {
        return undefined;
    }
    if (byte >= 0x30 && byte <= 0x39) {
        return byte - 0x30;
    }
    // Only `A` to `F` and `a` to `f` fold to `a` to `f`.
    const lower = byte | 0x20;
    return lower >= 0x61 && lower <= 0x66 ? lower - 0x57 : undefined;
}
