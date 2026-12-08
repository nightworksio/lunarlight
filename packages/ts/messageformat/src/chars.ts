// The characters of a message, and what each is to it. A message is read as its bytes of UTF-8,
// as the Rust crate reads it, so that every place is the same byte in every language.

import { utf8 } from '@nightworksio/lunarlight-bytes';

/** How many bytes the character that starts with `lead` has. */
export function width(lead: number): number {
    if (lead < 0xc0) {
        return 1;
    }
    if (lead < 0xe0) {
        return 2;
    }
    return lead < 0xf0 ? 3 : 4;
}

/** The item at `at` of `list`, or `otherwise` where it has none, as before its start or past its end. */
export function item<T>(list: ArrayLike<T>, at: number, otherwise: T): T {
    return list[at] ?? otherwise;
}

/** The code point of the character at `at` in `bytes`, which are UTF-8. */
export function point(bytes: Uint8Array, at: number): number {
    const lead = item(bytes, at, 0);
    const wide = width(lead);
    if (wide === 1) {
        return lead;
    }
    // A lead byte holds as many bits of the code as are left after its `wide` ones and a zero.
    let code = lead & (0xff >> (wide + 1));
    for (let next = 1; next < wide; next++) {
        code = (code << 6) | (item(bytes, at + next, 0) & 0x3f);
    }
    return code;
}

/** Marks that only say in which direction to read. */
export function isBidi(code: number): boolean {
    return (
        code === 0x61c || code === 0x200e || code === 0x200f || (code >= 0x2066 && code <= 0x2069)
    );
}

/** The white space of MF2. */
export function isSpace(code: number): boolean {
    return code === 0x20 || code === 0x09 || code === 0x0d || code === 0x0a || code === 0x3000;
}

/** Unicode's White_Space, which is Rust's `char::is_whitespace`. */
export function isWhitespace(code: number): boolean {
    return (
        (code >= 0x09 && code <= 0x0d) ||
        code === 0x20 ||
        code === 0x85 ||
        code === 0xa0 ||
        code === 0x1680 ||
        (code >= 0x2000 && code <= 0x200a) ||
        code === 0x2028 ||
        code === 0x2029 ||
        code === 0x202f ||
        code === 0x205f ||
        code === 0x3000
    );
}

/** Whether a name may start with it. */
export function startsName(code: number): boolean {
    if (code === 0x2b || code === 0x5f) {
        return true;
    }
    if (code <= 0xa0) {
        return (code >= 0x41 && code <= 0x5a) || (code >= 0x61 && code <= 0x7a);
    }
    if (
        code === 0x61c ||
        code === 0x1680 ||
        (code >= 0x2000 && code <= 0x200a) ||
        code === 0x200e ||
        code === 0x200f ||
        (code >= 0x2028 && code <= 0x202f) ||
        code === 0x205f ||
        (code >= 0x2066 && code <= 0x2069) ||
        code === 0x3000 ||
        (code >= 0xfdd0 && code <= 0xfdef)
    ) {
        return false;
    }
    // The last two of every plane are not characters.
    return (code & 0xfffe) !== 0xfffe;
}

/** Whether it may be in a name, or in a value without quotes. */
export function inName(code: number): boolean {
    return startsName(code) || isDigit(code) || code === 0x2d || code === 0x2e;
}

export function isDigit(code: number): boolean {
    return code >= 0x30 && code <= 0x39;
}

/** The code points of `text`. */
export function points(text: string): number[] {
    return Array.from(text, (character) => Number(character.codePointAt(0)));
}

/** `text` without Unicode's white space at either end, as Rust's `str::trim`. */
export function trim(text: string): string {
    const all = points(text);
    let start = 0;
    let end = all.length;
    while (start < end && isWhitespace(item(all, start, 0))) {
        start++;
    }
    while (end > start && isWhitespace(item(all, end - 1, 0))) {
        end--;
    }
    return String.fromCodePoint(...all.slice(start, end));
}

/** `text` in NFC, the one form of the texts that only differ in how their characters are put together. */
export function nfc(text: string): string {
    return text.normalize('NFC');
}

/**
 * -1, 0 or 1, as `one` is before, the same as or after `other` in the order of their bytes of
 * UTF-8, which is the order of their code points, and the order every language sorts names in.
 * The order of UTF-16 code units puts a character past U+FFFF before U+E000.
 */
export function byBytes(one: string, other: string): number {
    const [a, b] = [points(one), points(other)];
    for (let at = 0; at < Math.min(a.length, b.length); at++) {
        const [x, y] = [item(a, at, 0), item(b, at, 0)];
        if (x !== y) {
            return x < y ? -1 : 1;
        }
    }
    return Math.sign(a.length - b.length);
}

/** `text` with half a character as U+FFFD, which is what a string of Rust holds. */
export function whole(text: string): string {
    return text.replace(/\p{Cs}/gu, '�');
}

/** How many bytes `text` has in UTF-8. */
export function byteLength(text: string): number {
    return utf8(text).length;
}

/**
 * `text` without the run of `character` at its end, read a character at a time from the end, where
 * a pattern anchored at the end would be tried again from every character of a long run.
 */
export function trimmedEnd(text: string, character: string): string {
    let end = text.length;
    while (text.charAt(end - 1) === character) {
        end -= 1;
    }
    return text.slice(0, end);
}
