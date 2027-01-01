// A marker as it is written: U+200C and tag characters, the invisible twins of ASCII, that say `(`,
// the name, its check and `|` before a text, and `)`, the check and `|` after it.
import { textOf, utf8 } from '@nightworksio/lunarlight-shared';

/**
 * What stands before the tag characters of a marker. Without it an emoji that a text ends in would
 * take them for its own, as a flag's do, and letters that are set apart would be set apart by the
 * marker too.
 */
export const LEAD = '\u200C';

/** The longest name, in bytes of UTF-8. A gettext catalog names a text by its source, which may be a paragraph. */
export const MOST_NAME = 4096;

/** How many characters check a name. */
export const CHECKED = 4;

/** The characters a check is written in: those of base64url. */
const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';

/** Where the tag characters begin: each is its ASCII and this. */
const TAGS = 0xe0000;

/** ASCII as the tag characters that are its twins. */
function tagged(ascii: string): string {
    return Array.from(ascii, (sign) =>
        String.fromCodePoint(TAGS + Number(sign.codePointAt(0))),
    ).join('');
}

/** The ASCII that `tags`, all of them tag characters, are the twins of. */
export function ascii(tags: string): string {
    return Array.from(tags, (tag) => String.fromCodePoint(Number(tag.codePointAt(0)) - TAGS)).join(
        '',
    );
}

/** The marker before a text named `name`. */
export function start(name: string): string {
    return LEAD + tagged(`(${escaped(name)}${check(name)}|`);
}

/** The marker after a text named `name`. */
export function end(name: string): string {
    return LEAD + tagged(`)${check(name)}|`);
}

/**
 * `name` as a marker holds it: an ASCII sign as itself, and every other byte, and each sign that
 * means something in a marker, as `%` and two hexadecimal digits.
 */
function escaped(name: string): string {
    return Array.from(utf8(name), (byte) => {
        const sign = String.fromCodePoint(byte);
        return /[^!-~]|[()|%]/.test(sign)
            ? `%${byte.toString(16).toUpperCase().padStart(2, '0')}`
            : sign;
    }).join('');
}

/**
 * The name `held` and `checked` say, what a marker before a text has between its first and its last
 * character. None where the check is another name's, where the name is longer than
 * {@link MOST_NAME}, or where it is written otherwise than {@link start} writes it.
 */
export function named(held: string, checked: string): string | undefined {
    const bytes = Array.from(held.matchAll(/%([\dA-F]{2})|[^]/g), ([sign, digits]) =>
        digits === undefined ? Number(sign.codePointAt(0)) : Number.parseInt(digits, 16),
    );
    const name = textOf(Uint8Array.from(bytes));
    const same =
        bytes.length <= MOST_NAME &&
        name !== undefined &&
        name !== '' &&
        escaped(name) === held &&
        check(name) === checked;
    return same ? name : undefined;
}

/**
 * The four characters that check `name`: OpenPGP's CRC-24 of its bytes, six bits to a character, the
 * highest first.
 */
function check(name: string): string {
    let crc = 0xb704ce;
    for (const byte of utf8(name)) {
        crc ^= byte << 16;
        for (let bit = 0; bit < 8; bit++) {
            crc = (crc << 1) ^ (crc & 0x800000 ? 0x1864cfb : 0);
        }
    }
    return [18, 12, 6, 0].map((shift) => ALPHABET.charAt((crc >> shift) & 0x3f)).join('');
}
