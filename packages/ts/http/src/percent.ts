// Percent-encoding, as RFC 3986 writes it (section 2.1), as the Rust crate's `percent` module
// writes and reads it: one encoder and two decoders, so that every part of a URL is written and read
// alike, and a form's value written as a form writes it. Neither decoder reads `+` as a space: that
// is a form's rule, not a URL's.

import { type Bytes, lossy, RefusedAt, utf8, validUpTo } from '@nightworksio/lunarlight-bytes';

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
 * A `%` in `kept` is not kept, as it would read as the start of an escape, and nor is a character
 * past ASCII.
 */
export function percentEncode(
    bytes: Uint8Array | string,
    kept = '',
    base: string = UNRESERVED,
): string {
    const held = new Set(`${base}${kept}`.replace(/[^\0-$&-\x7f]/gu, ''));
    let encoded = '';
    for (const byte of typeof bytes === 'string' ? utf8(bytes) : bytes) {
        const character = String.fromCharCode(byte);
        encoded += held.has(character) ? character : `%${hex(byte)}`;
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
 * The name and the value of each field of `written`, a form, a query or the body a form was sent in,
 * in the order they are written and decoded as the URL Standard decodes them: `+` is a space, `%2F`
 * its byte, and what is then no UTF-8 is U+FFFD. A field without `=` has an empty value, and
 * nothing between two `&` is no field.
 */
export function formFields(written: string | Uint8Array): [string, string][] {
    // Each byte as the character of its value, so that the form is cut where it is written and each
    // part decoded as its bytes: a decoder of text would replace half a character that the other
    // half follows encoded.
    const bytes = typeof written === 'string' ? utf8(written) : written;
    return Array.from(bytes, (byte) => String.fromCharCode(byte))
        .join('')
        .split('&')
        .filter((field) => field !== '')
        .map((field) => {
            const at = field.indexOf('=');
            return at < 0
                ? [formDecoded(field), '']
                : [formDecoded(field.slice(0, at)), formDecoded(field.slice(at + 1))];
        });
}

/** `part`, one byte a character, with `+` as a space and each `%2F` as its byte, as UTF-8. */
function formDecoded(part: string): string {
    const bytes = Uint8Array.from(part.replaceAll('+', ' '), (one) => one.charCodeAt(0));
    return lossy(percentDecode(bytes));
}

/**
 * The bytes `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte
 * they name and anything else as itself: a `%` without two hexadecimal digits after it is a `%`.
 * `text` may be bytes, which need be no UTF-8, as a body a form was sent in.
 */
export function percentDecode(text: string | Uint8Array): Bytes {
    return Uint8Array.from(
        decoded(typeof text === 'string' ? utf8(text) : text).named,
        ([byte]) => byte,
    );
}

/**
 * The text `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte they
 * name: a {@link PercentError} at a `%` without two hexadecimal digits after it, or at the first byte
 * of the text whose decoding is no UTF-8.
 */
export function percentDecodeText(text: string): string {
    const { named, broken } = decoded(utf8(text));
    if (broken !== undefined) {
        throw new PercentError('escape', broken);
    }
    const bytes = Uint8Array.from(named, ([byte]) => byte);
    const valid = validUpTo(bytes);
    const invalid = named[valid];
    if (invalid !== undefined) {
        throw new PercentError('text', invalid[1]);
    }
    // Every byte is part of a whole character, so nothing is replaced.
    return lossy(bytes);
}

/**
 * Each byte `bytes` names, beside the byte it is written at, and the first `%` that starts no
 * escape.
 */
function decoded(bytes: Uint8Array): {
    named: (readonly [number, number])[];
    broken: number | undefined;
} {
    const named: (readonly [number, number])[] = [];
    let broken: number | undefined;
    // The byte after an escape's two digits, which are read with it.
    let next = 0;
    for (const [at, byte] of bytes.entries()) {
        if (at < next) {
            continue;
        }
        const high = digit(bytes[at + 1]);
        const low = digit(bytes[at + 2]);
        if (byte === 0x25 && high !== undefined && low !== undefined) {
            named.push([high * 16 + low, at]);
            next = at + 3;
        } else {
            if (byte === 0x25) {
                broken ??= at;
            }
            named.push([byte, at]);
        }
    }
    return { named, broken };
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

/** `byte` as two upper-case hexadecimal digits. */
function hex(byte: number): string {
    return byte.toString(16).toUpperCase().padStart(2, '0');
}
