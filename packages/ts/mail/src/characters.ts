// Text read character by character as the Rust crate reads it: a control is Unicode's `Cc`, white
// space is Unicode's `White_Space`, a length is in bytes of UTF-8, and a text that holds half a
// character is read with U+FFFD in its place, as a string of Rust holds it.

import { lossy, utf8 } from '@nightworksio/lunarlight-shared';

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

/**
 * Whether `text` is printable ASCII holding nothing a reader decodes as an encoded-word (RFC 2047
 * §5: "it may be necessary to encode ordinary text that looks like an encoded-word").
 */
export function plain(text: string): boolean {
    return /^[\x20-\x7e]*$/.test(text) && !text.includes('=?');
}

/**
 * Whether `text` is a host name, as an SMTP server, a domain an address is at, the domain of a
 * message id and the name a client greets with are written: the grammar every package holds a
 * host's name to, as the Rust crate `lunarlight-idna` reads it. Labels of ASCII letters, digits and
 * hyphens, each of at most `MOST_LABEL` bytes and none starting or ending with a hyphen, joined by
 * single dots, at most `MOST_DOMAIN` bytes in all, the last no number. No trailing dot, no `_`, no
 * character beyond ASCII, and no address, bare or in brackets as RFC 5321 §4.1.3 writes one.
 */
export { isHostName } from '@nightworksio/lunarlight-shared';

/** Whether `text` is ASCII alone. */
export function ascii(text: string): boolean {
    return /^[\x00-\x7f]*$/.test(text);
}
