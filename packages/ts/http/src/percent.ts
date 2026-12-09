// Percent-encoding, as RFC 3986 writes it (section 2.1), as the Rust crate's `percent` module
// writes and reads it: one encoder and two decoders, so that every part of a URL is written and read
// alike, and a form's value written as a form writes it. Neither decoder reads `+` as a space: that
// is a form's rule, not a URL's.

import { type Bytes, lossy, RefusedAt, utf8 } from '@nightworksio/lunarlight-bytes';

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
    const invalid = firstInvalid(named);
    if (invalid !== undefined) {
        throw new PercentError('text', invalid);
    }
    // Every byte is part of a whole character, so nothing is replaced.
    return lossy(Uint8Array.from(named, ([byte]) => byte));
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
    let at = 0;
    while (at < bytes.length) {
        const byte = bytes[at] ?? 0;
        const high = digit(bytes[at + 1]);
        const low = digit(bytes[at + 2]);
        if (byte === 0x25 && high !== undefined && low !== undefined) {
            named.push([high * 16 + low, at]);
            at += 3;
        } else {
            if (byte === 0x25) {
                broken ??= at;
            }
            named.push([byte, at]);
            at += 1;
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

/**
 * Where the first byte of `named` that starts no whole character of UTF-8 is written, as Rust finds
 * it, or nothing where each is part of one.
 */
function firstInvalid(named: readonly (readonly [number, number])[]): number | undefined {
    let start = 0;
    let left = 0;
    let [low, high] = [0x80, 0xbf];
    for (const [byte, at] of named) {
        if (left === 0) {
            const [length, first, last] = shape(byte);
            if (length === 0) {
                return at;
            }
            [start, left, low, high] = [at, length - 1, first, last];
        } else if (byte < low || byte > high) {
            return start;
        } else {
            [left, low, high] = [left - 1, 0x80, 0xbf];
        }
    }
    return left === 0 ? undefined : start;
}

/** How long a character that starts with `lead` is, and the range its second byte is in. */
function shape(lead: number): readonly [number, number, number] {
    if (lead < 0x80) {
        return [1, 0x80, 0xbf];
    }
    if (lead >= 0xc2 && lead <= 0xdf) {
        return [2, 0x80, 0xbf];
    }
    if (lead === 0xe0) {
        return [3, 0xa0, 0xbf];
    }
    if (lead === 0xed) {
        return [3, 0x80, 0x9f];
    }
    if (lead >= 0xe1 && lead <= 0xef) {
        return [3, 0x80, 0xbf];
    }
    if (lead === 0xf0) {
        return [4, 0x90, 0xbf];
    }
    if (lead === 0xf4) {
        return [4, 0x80, 0x8f];
    }
    return lead >= 0xf1 && lead <= 0xf3 ? [4, 0x80, 0xbf] : [0, 0, 0];
}

/** `byte` as two upper-case hexadecimal digits. */
function hex(byte: number): string {
    return byte.toString(16).toUpperCase().padStart(2, '0');
}
