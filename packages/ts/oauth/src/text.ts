// Base64url, and the `application/x-www-form-urlencoded` form, as every implementation writes and
// reads them.

import { base64, utf8 } from '@nightworksio/lunarlight-bytes';

/** `bytes` in base64url without padding (RFC 4648, section 5), as a JWT and a PKCE verifier are written. */
export function base64url(bytes: Uint8Array): string {
    return base64(bytes, false).replaceAll('+', '-').replaceAll('/', '_');
}

/**
 * `text` written as one value of a form, as the URL Standard serialises it, which
 * `URLSearchParams` and every browser follow: ASCII letters, digits and `*-._` as they are, a
 * space as `+`, and every other byte of the UTF-8 as `%XX` in capitals.
 */
export function encoded(text: string): string {
    let written = '';
    for (const byte of utf8(text)) {
        const character = String.fromCharCode(byte);
        written += /^[A-Za-z0-9*._-]$/.test(character)
            ? character
            : byte === 0x20
              ? '+'
              : `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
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
    const bytes = Array.from(utf8(written.replaceAll('+', ' ')));
    const out: number[] = [];
    for (let at = 0; at < bytes.length; at++) {
        const hex = String.fromCharCode(bytes[at + 1] ?? 0, bytes[at + 2] ?? 0);
        if (bytes[at] === 0x25 && /^[0-9A-Fa-f]{2}$/.test(hex)) {
            out.push(Number.parseInt(hex, 16));
            at += 2;
        } else {
            out.push(bytes[at] ?? 0);
        }
    }
    return LOSSY.decode(Uint8Array.from(out));
}
