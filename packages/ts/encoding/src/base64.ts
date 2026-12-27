// Base64 (RFC 4648) in four spellings, each written by one function and read back by its twin
// alone, as the Rust crate `lunarlight-encoding` writes and reads them, and the one reader that
// takes more than an encoder writes. And bcrypt's, in its own alphabet, as strictly.

/** Standard Base64's 64 characters, each at the place of its value (RFC 4648, section 4). */
export const BASE64_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

/** Base64url's 64 characters, each at the place of its value (RFC 4648, section 5). */
export const BASE64URL_ALPHABET =
    'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';

/** The 64 characters of bcrypt's own base64, each at the place of its value. */
export const BCRYPT_ALPHABET = './ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';

/** The value of each character of `alphabet`. */
function valuesOf(alphabet: string): ReadonlyMap<string, number> {
    return new Map(
        Array.from(alphabet, (character, value): [string, number] => [character, value]),
    );
}

const STANDARD = valuesOf(BASE64_ALPHABET);
const URL_SAFE = valuesOf(BASE64URL_ALPHABET);
const BCRYPT = valuesOf(BCRYPT_ALPHABET);

/** Characters of the standard alphabet, then two `=` at most: all the lenient reader takes. */
const LENIENT = /^[A-Za-z0-9+/]*={0,2}$/u;

/**
 * How many `=` the lenient reader takes after a last group of no, one, two or three characters: as
 * many as the group lacks, so none after a whole one, and never any after a single character,
 * which holds no byte and is refused with or without them.
 */
const MOST_PADS = [0, -1, 2, 1];

/** `bytes` in the characters of `alphabet`, a group that is not whole filled with `pad`. */
function written(bytes: Uint8Array, alphabet: string, pad: string): string {
    let text = '';
    for (let at = 0; at < bytes.length; at += 3) {
        const [a = 0, b = 0, c = 0] = bytes.subarray(at, at + 3);
        const group = (a << 16) | (b << 8) | c;
        const characters = Math.min(bytes.length - at, 3) + 1;
        for (let index = 0; index < 4; index += 1) {
            text += index < characters ? alphabet.charAt((group >> (18 - 6 * index)) & 63) : pad;
        }
    }
    return text;
}

/**
 * The bytes the characters of `text` that `values` holds write, passing over every other. Bits
 * that are not enough for a byte, as a last character alone is not, are left over.
 */
function read(text: string, values: ReadonlyMap<string, number>): Uint8Array<ArrayBuffer> {
    const out: number[] = [];
    let bits = 0;
    let held = 0;
    for (const character of text) {
        const value = values.get(character);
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

/**
 * The bytes `text` holds, or nothing where `write` does not write them as `text`: what is not
 * written as an encoder writes it is refused, so a value has one text.
 */
function strict(
    text: string,
    values: ReadonlyMap<string, number>,
    write: (bytes: Uint8Array) => string,
): Uint8Array<ArrayBuffer> | undefined {
    const bytes = read(text, values);
    return write(bytes) === text ? bytes : undefined;
}

/**
 * `bytes`, the bytes a reader read, written at the start of `into`, and how many: nothing where
 * the reader read nothing, or where the bytes do not fit.
 */
function into(bytes: Uint8Array | undefined, room: Uint8Array): number | undefined {
    if (bytes === undefined || bytes.length > room.length) {
        return undefined;
    }
    room.set(bytes);
    return bytes.length;
}

/** `bytes` in standard base64 (RFC 4648, section 4) with its padding. */
export function base64(bytes: Uint8Array): string {
    return written(bytes, BASE64_ALPHABET, '=');
}

/**
 * The bytes `text` writes in standard base64, or nothing where it is not written as
 * {@link base64} writes it: padded, with no other character, no space or line end, and no bit set
 * past the last byte. A value with two spellings is two to whatever remembers the ones it has seen.
 */
export function fromBase64(text: string): Uint8Array<ArrayBuffer> | undefined {
    return strict(text, STANDARD, base64);
}

/**
 * The bytes `text` writes in standard base64, written at the start of `room`, and how many there
 * are: `undefined` where {@link fromBase64} reads nothing, or where the bytes do not fit. A buffer
 * of exactly their length is enough. Where the answer is `undefined`, nothing is written.
 */
export function fromBase64Into(text: string, room: Uint8Array): number | undefined {
    return into(fromBase64(text), room);
}

/** `bytes` in standard base64 without its padding. */
export function base64Unpadded(bytes: Uint8Array): string {
    return written(bytes, BASE64_ALPHABET, '');
}

/**
 * The bytes `text` writes in standard base64 without padding, or nothing where it is not written
 * as {@link base64Unpadded} writes it: a `=` is refused as any other character is.
 */
export function fromBase64Unpadded(text: string): Uint8Array<ArrayBuffer> | undefined {
    return strict(text, STANDARD, base64Unpadded);
}

/**
 * `bytes` in base64url without padding (RFC 4648, section 5), which a JWT, a JWK and a PKCE
 * verifier are written in.
 */
export function base64url(bytes: Uint8Array): string {
    return written(bytes, BASE64URL_ALPHABET, '');
}

/**
 * The bytes `text` writes, or nothing where it is not base64url without padding as
 * {@link base64url} writes it: no other character, no length a byte cannot end at, and no bit left
 * over set. A token or a key with two spellings is two to whatever remembers the ones it has seen.
 */
export function fromBase64url(text: string): Uint8Array<ArrayBuffer> | undefined {
    return strict(text, URL_SAFE, base64url);
}

/**
 * The bytes `text` writes in base64url without padding, written at the start of `room`, and how
 * many there are: `undefined` where {@link fromBase64url} reads nothing, or where the bytes do not
 * fit. A buffer of exactly their length is enough. Where the answer is `undefined`, nothing is
 * written.
 */
export function fromBase64urlInto(text: string, room: Uint8Array): number | undefined {
    return into(fromBase64url(text), room);
}

/** `bytes` in base64url with its padding. */
export function base64urlPadded(bytes: Uint8Array): string {
    return written(bytes, BASE64URL_ALPHABET, '=');
}

/**
 * The bytes `text` writes in base64url with padding, or nothing where it is not written as
 * {@link base64urlPadded} writes it.
 */
export function fromBase64urlPadded(text: string): Uint8Array<ArrayBuffer> | undefined {
    return strict(text, URL_SAFE, base64urlPadded);
}

/** `bytes` in bcrypt's own base64, without padding, as a bcrypt hash writes its salt and hash. */
export function base64Bcrypt(bytes: Uint8Array): string {
    return written(bytes, BCRYPT_ALPHABET, '');
}

/**
 * The bytes `text` writes in bcrypt's own base64, or nothing where it is not written as
 * {@link base64Bcrypt} writes it.
 */
export function fromBase64Bcrypt(text: string): Uint8Array<ArrayBuffer> | undefined {
    return strict(text, BCRYPT, base64Bcrypt);
}

/**
 * The bytes `text` writes in standard base64, read as the one reader that takes more than an
 * encoder writes, for a text nobody here wrote: its padding whole, in part or missing, and bits
 * set past the last byte. Everything else a strict reader refuses is refused: another alphabet, a
 * space or a line end, padding anywhere but at the end or after a whole group, and a length no
 * bytes have.
 */
export function fromLenientBase64(text: string): Uint8Array<ArrayBuffer> | undefined {
    const body = text.replaceAll('=', '');
    const pads = text.length - body.length;
    return LENIENT.test(text) && pads <= Number(MOST_PADS[body.length % 4])
        ? read(body, STANDARD)
        : undefined;
}
