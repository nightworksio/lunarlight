// The grammar of an email address's local part that every package reads one by, as the Rust
// crate's `email` module holds it: `atext`, a dot-atom, and which characters beyond ASCII a local
// part may hold. `schema`, `mail` and `prose` each read an address by it, so that an address a form
// takes is one the mailer takes too; each keeps its own domain.

import { holdsControl } from '@nightworksio/lunarlight-shared';

/** The printable ASCII an atom holds besides letters and digits (RFC 5322 §3.2.3, `atext`). */
export const ATEXT = "!#$%&'*+-/=?^_`{|}~";

/**
 * Which characters a local part may hold: `atext` alone, or with any character beyond ASCII but a
 * control, a space and one that hides or reorders text (RFC 6532 §3.2).
 */
export type Characters = 'ascii' | 'utf8';

/** The code points {@link hides} finds, each range by its first and its last. */
export const HIDDEN: readonly (readonly [number, number])[] = [
    [0xad, 0xad],
    [0x61c, 0x61c],
    [0x180e, 0x180e],
    [0x200b, 0x200f],
    [0x202a, 0x202e],
    [0x2060, 0x206f],
    [0xfeff, 0xfeff],
    [0xfff9, 0xfffb],
    [0xe0000, 0xe007f],
];

/**
 * Whether `text` is a dot-atom: runs of `atext`, and where `characters` says so of characters
 * beyond ASCII, joined by single dots (RFC 5322 §3.2.3, RFC 6532 §3.2).
 */
export function dotAtom(text: string, characters: Characters): boolean {
    return text.split('.').every(
        (run) =>
            run !== '' &&
            Array.from(run).every(
                (character) =>
                    /^[A-Za-z0-9]$/.test(character) ||
                    // A character of two code units is part of no string of ASCII.
                    ATEXT.includes(character) ||
                    (characters === 'utf8' && beyondAscii(character)),
            ),
    );
}

/**
 * Whether `character`, one character, is beyond ASCII and may be written in a local part: no
 * control, space, or format character that hides or reorders text, so an address reads as what it
 * is.
 */
export function beyondAscii(character: string): boolean {
    return (
        Number(character.codePointAt(0)) > 0x7f &&
        !holdsControl(character) &&
        !/\p{White_Space}/u.test(character) &&
        !hides(character)
    );
}

/**
 * Whether `character`, one character, is a format character that hides or reorders text, so that
 * what is written reads as something it is not, such as a right-to-left override that shows
 * `gpj.exe` as `exe.jpg`: one of {@link HIDDEN}.
 */
export function hides(character: string): boolean {
    const point = Number(character.codePointAt(0));
    return HIDDEN.some(([first, last]) => point >= first && point <= last);
}
