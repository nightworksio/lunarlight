// Percent-encoding, as RFC 3986 writes it (section 2.1), as the Rust crate's `percent` module
// writes and reads it: one encoder and two decoders, so that every part of a URL is written and read
// alike. Neither decoder reads `+` as a space: that is a form's rule, not a URL's.

import { type Bytes, textOf, utf8 } from '@nightworksio/lunarlight-bytes';

/** The unreserved characters (RFC 3986, section 2.3), which mean the same escaped or not. */
export const UNRESERVED = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~';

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
export class PercentError extends Error {
    override readonly name = 'PercentError';
    /** The kind's name, the same in every language. */
    readonly kind: PercentKind;
    /** The byte of the text the fault is at, counted from 0 in its UTF-8. */
    readonly at: number;

    /** @internal */
    constructor(kind: PercentKind, at: number) {
        super(`${SAYS[kind]}, at byte ${at}`);
        this.kind = kind;
        this.at = at;
    }
}

/**
 * `bytes`, or a text's UTF-8, with every byte but the unreserved characters and the ASCII characters
 * of `kept` written as `%` and two upper-case hexadecimal digits. A `%` in `kept` is not kept, as it
 * would read as the start of an escape, and nor is a character past ASCII.
 */
export function percentEncode(bytes: Uint8Array | string, kept = ''): string {
    const held = new Set(`${UNRESERVED}${kept}`.replace(/[^\0-$&-\x7f]/gu, ''));
    let encoded = '';
    for (const byte of typeof bytes === 'string' ? utf8(bytes) : bytes) {
        const character = String.fromCharCode(byte);
        encoded += held.has(character) ? character : `%${hex(byte)}`;
    }
    return encoded;
}

/**
 * The bytes `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte
 * they name and anything else as itself: a `%` without two hexadecimal digits after it is a `%`.
 */
export function percentDecode(text: string): Bytes {
    return decoded(utf8(text)).bytes;
}

/**
 * The text `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte they
 * name: a {@link PercentError} at a `%` without two hexadecimal digits after it, or at the first byte
 * of the text whose decoding is no UTF-8.
 */
export function percentDecodeText(text: string): string {
    const written = utf8(text);
    const { bytes, places, broken } = decoded(written);
    if (broken !== undefined) {
        throw new PercentError('escape', broken);
    }
    const valid = validUpTo(bytes);
    if (valid < bytes.length) {
        throw new PercentError('text', places[valid] ?? written.length);
    }
    // Every byte is part of a whole character, so the text is there.
    return textOf(bytes) ?? '';
}

/** The bytes `written` names, where in it each was written, and the first `%` that starts no escape. */
function decoded(written: Uint8Array): {
    bytes: Bytes;
    places: number[];
    broken: number | undefined;
} {
    const bytes: number[] = [];
    const places: number[] = [];
    let broken: number | undefined;
    for (let at = 0; at < written.length;) {
        const byte = written[at] ?? 0;
        places.push(at);
        const high = digit(written[at + 1]);
        const low = digit(written[at + 2]);
        if (byte === 0x25 && high !== undefined && low !== undefined) {
            bytes.push(high * 16 + low);
            at += 3;
        } else {
            if (byte === 0x25) {
                broken ??= at;
            }
            bytes.push(byte);
            at += 1;
        }
    }
    return { bytes: Uint8Array.from(bytes), places, broken };
}

/** The value of the hexadecimal digit `byte`, in either case. */
function digit(byte: number | undefined): number | undefined {
    if (byte === undefined) {
        return undefined;
    }
    const value = Number.parseInt(String.fromCharCode(byte), 16);
    return Number.isNaN(value) ? undefined : value;
}

/** How many bytes from the first of `bytes` are whole characters of UTF-8, as Rust counts them. */
function validUpTo(bytes: Uint8Array): number {
    let at = 0;
    while (at < bytes.length) {
        const lead = bytes[at] ?? 0;
        const [length, low, high] = shape(lead);
        if (length === 0) {
            return at;
        }
        for (let next = 1; next < length; next += 1) {
            const byte = bytes[at + next];
            const [from, to] = next === 1 ? [low, high] : [0x80, 0xbf];
            if (byte === undefined || byte < from || byte > to) {
                return at;
            }
        }
        at += length;
    }
    return at;
}

/** How long a character that starts with `lead` is, and the range its second byte is in. */
function shape(lead: number): [number, number, number] {
    if (lead < 0x80) {
        return [1, 0, 0];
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
