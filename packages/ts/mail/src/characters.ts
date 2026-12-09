// Text read character by character as the Rust crate reads it: a control is Unicode's `Cc`, white
// space is Unicode's `White_Space`, a length is in bytes of UTF-8, and a text that holds half a
// character is read with U+FFFD in its place, as a string of Rust holds it.

import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';

/** The printable ASCII an atom holds besides letters and digits (RFC 5322 §3.2.3, `atext`). */
export const ATEXT = "!#$%&'*+-/=?^_`{|}~";

/** `text` as a string of Rust holds it: half a character as U+FFFD. */
export function wellFormed(text: string): string {
    return /[\uD800-\uDFFF]/.test(text) ? lossy(utf8(text)) : text;
}

/** How many bytes `text` takes in UTF-8. */
export function bytesOf(text: string): number {
    return utf8(text).length;
}

/** Whether `text` holds a control character. */
export function control(text: string): boolean {
    return /\p{Cc}/u.test(text);
}

/** Whether `text` holds white space. */
export function whitespace(text: string): boolean {
    return /\p{White_Space}/u.test(text);
}

/**
 * `text` without the white space of Unicode around it, which `String.prototype.trim` is not. Each
 * end is read a character at a time, where a pattern anchored at the end would be tried again from
 * every character of a long run.
 */
export function trimmed(text: string): string {
    let start = 0;
    while (whitespace(text.charAt(start))) {
        start += 1;
    }
    let end = text.length;
    while (whitespace(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(start, end);
}

/** Whether `character` is a letter or a digit of ASCII. */
export function alphanumeric(character: string): boolean {
    return /^[A-Za-z0-9]$/.test(character);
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
 * Whether `text` is a host name: labels of letters, digits and hyphens, none starting or ending
 * with a hyphen, joined by single dots (RFC 1123 §2.1, RFC 5321 §4.1.2 `Domain`).
 */
export function hostName(text: string): boolean {
    return text.split('.').every((label) => /^(?!-)[A-Za-z0-9-]{1,63}(?<!-)$/.test(label));
}

/**
 * Whether `text` is a dot-atom: runs of `atext`, and where `utf8` says so of characters beyond
 * ASCII, joined by single dots (RFC 5322 §3.2.3, RFC 6532 §3.2).
 */
export function dotAtom(text: string, utf8Allowed: boolean): boolean {
    return text
        .split('.')
        .every(
            (run) =>
                run !== '' &&
                Array.from(run).every(
                    (character) =>
                        alphanumeric(character) ||
                        (character.length === 1 && ATEXT.includes(character)) ||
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
        Number(character.codePointAt(0)) > 0x7f &&
        !control(character) &&
        !whitespace(character) &&
        !hides(character)
    );
}

/** Whether `text` is ASCII alone. */
export function ascii(text: string): boolean {
    return /^[\x00-\x7f]*$/.test(text);
}
