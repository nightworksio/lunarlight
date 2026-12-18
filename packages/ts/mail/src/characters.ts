// Text read character by character as the Rust crate reads it: a control is Unicode's `Cc`, white
// space is Unicode's `White_Space`, a length is in bytes of UTF-8, and a text that holds half a
// character is read with U+FFFD in its place, as a string of Rust holds it.

import { holdsControl, lossy, utf8 } from '@nightworksio/lunarlight-bytes';

import { MOST_DOMAIN } from './error.ts';

/** The printable ASCII an atom holds besides letters and digits (RFC 5322 §3.2.3, `atext`). */
export const ATEXT = "!#$%&'*+-/=?^_`{|}~";

/**
 * `text` as a string of Rust holds it: half a character as U+FFFD. A text with none comes back
 * through UTF-8 as it was.
 */
export function wellFormed(text: string): string {
    return lossy(utf8(text));
}

/** Whether `text` holds white space. */
export function whitespace(text: string): boolean {
    return /\p{White_Space}/u.test(text);
}

/** Whether `character`, one character, is a letter or a digit of ASCII. */
export function alphanumeric(character: string): boolean {
    return /[A-Za-z0-9]/.test(character);
}

/**
 * Whether `character` is a format character that hides or reorders text, so that what is written
 * reads as something it is not, such as a right-to-left override that shows `gpj.exe` as `exe.jpg`.
 */
export function hides(character: string): boolean {
    const point = Number(character.codePointAt(0));
    return (
        point === 0xad ||
        point === 0x61c ||
        point === 0x180e ||
        (point >= 0x200b && point <= 0x200f) ||
        (point >= 0x202a && point <= 0x202e) ||
        (point >= 0x2060 && point <= 0x206f) ||
        point === 0xfeff ||
        (point >= 0xfff9 && point <= 0xfffb) ||
        (point >= 0xe0000 && point <= 0xe007f)
    );
}

/**
 * Whether `text` is printable ASCII holding nothing a reader decodes as an encoded-word (RFC 2047
 * §5: "it may be necessary to encode ordinary text that looks like an encoded-word").
 */
export function plain(text: string): boolean {
    return /^[\x20-\x7e]*$/.test(text) && !text.includes('=?');
}

/**
 * Whether `text` is a host name, as an SMTP server, a domain an address is at, the domain of a
 * message id and the name a client greets with are written: labels of ASCII letters, digits and
 * hyphens, each of at most `MOST_LABEL` bytes and none starting or ending with a hyphen, joined by
 * single dots, at most {@link MOST_DOMAIN} bytes in all (RFC 1123 §2.1, RFC 5321 §4.1.2 `Domain`,
 * §4.5.3.1.2).
 *
 * It reads the name as a configuration writes it and DNS looks it up, and nothing else: no trailing
 * dot, which names the root and no host a message goes to; no `_`, which a service's record name
 * holds and no host's; no character beyond ASCII, an international domain written in its `xn--`
 * form (RFC 5890); and no address literal, `[192.0.2.1]` or `[IPv6:…]`, which names no host by
 * name. A dotted IPv4 address is labels of digits, so it reads as one; an IPv6 address does not. A
 * letter may be of either case, which names no other host (RFC 5321 §2.4).
 */
export function isHostName(text: string): boolean {
    // A host name is ASCII alone, so its length in code units is its length in bytes.
    return (
        text.length <= MOST_DOMAIN &&
        text.split('.').every((label) => /^(?!-)[A-Za-z0-9-]{1,63}(?<!-)$/.test(label))
    );
}

/**
 * Whether `text` is a dot-atom: runs of `atext`, and where `utf8` says so of characters beyond
 * ASCII, joined by single dots (RFC 5322 §3.2.3, RFC 6532 §3.2).
 */
export function dotAtom(text: string, utf8Allowed: boolean): boolean {
    return text.split('.').every(
        (run) =>
            run !== '' &&
            Array.from(run).every(
                (character) =>
                    alphanumeric(character) ||
                    // A character of two code units is part of no string of ASCII.
                    ATEXT.includes(character) ||
                    (utf8Allowed && beyondAscii(character)),
            ),
    );
}

/**
 * Whether `character` is beyond ASCII and written in a local part: no control, space, or format
 * character that hides or reorders text, so an address reads as what it is.
 */
function beyondAscii(character: string): boolean {
    return (
        !ascii(character) && !holdsControl(character) && !whitespace(character) && !hides(character)
    );
}

/** Whether `text` is ASCII alone. */
export function ascii(text: string): boolean {
    return /^[\x00-\x7f]*$/.test(text);
}
