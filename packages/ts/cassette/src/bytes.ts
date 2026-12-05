// Bytes, and the ways a cassette writes them: UTF-8, Base64, and the encoding of a form.

const ENCODER = new TextEncoder();
const STRICT = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
const LOSSY = new TextDecoder('utf-8', { ignoreBOM: true });

/** `text` as UTF-8. */
export function utf8(text: string): Uint8Array {
    return ENCODER.encode(text);
}

/** The text `bytes` are, or nothing where they are no UTF-8. */
export function textOf(bytes: Uint8Array): string | undefined {
    try {
        return STRICT.decode(bytes);
    } catch {
        return undefined;
    }
}

/** The text `bytes` are, with each byte that is no UTF-8 as U+FFFD. */
export function lossy(bytes: Uint8Array): string {
    return LOSSY.decode(bytes);
}

/** Whether `one` and `other` hold the same bytes. */
export function same(one: Uint8Array, other: Uint8Array): boolean {
    return one.length === other.length && one.every((byte, at) => byte === other[at]);
}

const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

/** The value of each character of {@link ALPHABET}, by its code. */
const VALUES = new Map(Array.from(ALPHABET, (character, value) => [character, value]));

/** `bytes` in standard Base64, padded. */
export function base64(bytes: Uint8Array, padded = true): string {
    let written = '';
    for (let at = 0; at < bytes.length; at += 3) {
        const [a = 0, b = 0, c = 0] = bytes.subarray(at, at + 3);
        const group = (a << 16) | (b << 8) | c;
        const characters = Math.min(bytes.length - at, 3) + 1;
        for (let index = 0; index < 4; index += 1) {
            written += index < characters ? ALPHABET.charAt((group >> (18 - 6 * index)) & 63) : '=';
        }
    }
    return padded ? written : written.replace(/=+$/u, '');
}

/**
 * The bytes the standard Base64 `text` holds, or nothing where it is not written exactly as an
 * encoder writes it: padded, without a space, and with no bit left over that is set.
 */
export function fromBase64(text: string): Uint8Array | undefined {
    if (text.length % 4 !== 0) {
        return undefined;
    }
    const decoded = decode(text.replace(/={1,2}$/u, ''));
    return base64(decoded) === text ? decoded : undefined;
}

/**
 * The bytes the Base64 `text` holds, read as leniently as a secret may be hidden in it: padded or
 * not, with bits left over, and without a last character that is not enough for a byte.
 */
export function fromLenientBase64(text: string): Uint8Array {
    const unpadded = text.replace(/={1,2}$/u, '');
    return decode(unpadded.length % 4 === 1 ? unpadded.slice(0, -1) : unpadded);
}

/** The bytes `text` holds, passing over each character that is no Base64. */
function decode(text: string): Uint8Array {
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

/** Whether `byte` is written as itself in a form. */
function plain(byte: number): boolean {
    return (
        (byte >= 0x30 && byte <= 0x39) ||
        (byte >= 0x41 && byte <= 0x5a) ||
        (byte >= 0x61 && byte <= 0x7a) ||
        byte === 0x2a ||
        byte === 0x2d ||
        byte === 0x2e ||
        byte === 0x5f
    );
}

/** `text` as a form writes a value: a space as `+`, and every other byte that is no letter as `%2F`. */
export function formEncoded(text: string): string {
    let written = '';
    for (const byte of utf8(text)) {
        written +=
            byte === 0x20
                ? '+'
                : plain(byte)
                  ? String.fromCharCode(byte)
                  : `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
    }
    return written;
}

/** The pairs of the query or the form `text`, decoded, with what is no UTF-8 as U+FFFD. */
export function formPairs(text: string): [string, string][] {
    return text
        .split('&')
        .filter((pair) => pair !== '')
        .map((pair) => {
            const at = pair.indexOf('=');
            const [name, value] = at < 0 ? [pair, ''] : [pair.slice(0, at), pair.slice(at + 1)];
            return [formDecoded(name), formDecoded(value)];
        });
}

/** `text` with `+` as a space and each `%2F` as its byte. */
function formDecoded(text: string): string {
    const out: number[] = [];
    for (const [token] of text.replaceAll('+', ' ').matchAll(/%[0-9A-Fa-f]{2}|[^%]+|%/gu)) {
        if (token.length === 3 && token.startsWith('%')) {
            out.push(Number.parseInt(token.slice(1), 16));
        } else {
            append(out, utf8(token));
        }
    }
    return lossy(Uint8Array.from(out));
}

/**
 * `out` with `bytes` after what it holds. One at a time, since spreading a run as long as a body
 * into one call takes more arguments than a call can.
 */
export function append(out: number[], bytes: Uint8Array): void {
    for (const byte of bytes) {
        out.push(byte);
    }
}

/** The value of the hexadecimal digit `byte`, or nothing where it is none. */
export function hexValue(byte: number): number | undefined {
    const value = Number.parseInt(String.fromCharCode(byte), 16);
    return Number.isNaN(value) ? undefined : value;
}
