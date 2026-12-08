// The `application/x-www-form-urlencoded` form, as every implementation writes and reads it.

import { utf8 } from '@nightworksio/lunarlight-bytes';

/**
 * `text` written as one value of a form, as the URL Standard serialises it, which
 * `URLSearchParams` and every browser follow: ASCII letters, digits and `*-._` as they are, a
 * space as `+`, and every other byte of the UTF-8 as `%XX` in capitals.
 */
export function encoded(text: string): string {
    let written = '';
    for (const byte of utf8(text)) {
        const character = String.fromCodePoint(byte);
        if (/^[A-Za-z0-9*._-]$/.test(character)) {
            written += character;
        } else {
            written += byte === 0x20 ? '+' : `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
        }
    }
    return written;
}

/**
 * The name and the value of each field of `written`, a form or a query, in the order they are
 * written and decoded as the URL Standard decodes them: `+` is a space, `%2F` its byte, and what is
 * then no UTF-8 is U+FFFD. A field without `=` has an empty value, and nothing between two `&` is
 * no field.
 */
export function fields(written: string): [string, string][] {
    return written
        .split('&')
        .filter((field) => field !== '')
        .map((field) => {
            const at = field.indexOf('=');
            return at < 0
                ? [decoded(field), '']
                : [decoded(field.slice(0, at)), decoded(field.slice(at + 1))];
        });
}

const LOSSY = new TextDecoder('utf-8', { ignoreBOM: true });

/** `written` with `+` as a space and each `%XX` as its byte, read as UTF-8 with U+FFFD for what is none. */
function decoded(written: string): string {
    // Each byte is held as the character of its value, so an escape is read where it stands.
    const bytes = Array.from(utf8(written.replaceAll('+', ' ')), (byte) =>
        String.fromCodePoint(byte),
    );
    const unescaped = bytes
        .join('')
        .replace(/%([0-9A-Fa-f]{2})/g, (_, hex: string) =>
            String.fromCodePoint(Number.parseInt(hex, 16)),
        );
    return LOSSY.decode(Uint8Array.from(unescaped, (one) => Number(one.codePointAt(0))));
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
