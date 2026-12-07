// A known value in each way a text carries it.
//
// A redactor looks for a known value as it is written. A service that echoes it back has often
// written it again: into a URL, a form, a JSON string or Base64. Each of those is a value of its
// own to look for, and these are the ones a caller hands to a redactor's `known` beside the value.

import { base64, utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';

/**
 * One way a text carries a value, by its name in every language.
 *
 * - `written`: as it is.
 * - `url`: percent-encoded as RFC 3986 has a URL's query or path carry it: every byte of its UTF-8
 *   but a letter, a digit, `-`, `.`, `_` and `~` as `%` and two upper-case hexadecimal digits.
 * - `form`: as a form carries it, `application/x-www-form-urlencoded`: a space as `+`, and every
 *   byte but a letter, a digit, `*`, `-`, `.` and `_` as `%` and two upper-case hexadecimal digits.
 * - `json`: inside a JSON string, without its quotes: `"` and `\` escaped, a control character as
 *   `\n`, `\r`, `\t`, `\b`, `\f` or `\u` and four lower-case hexadecimal digits, and nothing else
 *   escaped.
 * - `base64` and `base64_unpadded`: Base64 with `+` and `/`, padded with `=` and without.
 * - `base64url` and `base64url_unpadded`: Base64 with `-` and `_`, as a URL carries it, padded and
 *   without, as a JWT carries it.
 */
export type Spelling =
    | 'written'
    | 'url'
    | 'form'
    | 'json'
    | 'base64'
    | 'base64_unpadded'
    | 'base64url'
    | 'base64url_unpadded';

/** Every spelling, in the order {@link spellings} answers them in. */
export const SPELLINGS: readonly Spelling[] = Object.freeze([
    'written',
    'url',
    'form',
    'json',
    'base64',
    'base64_unpadded',
    'base64url',
    'base64url_unpadded',
]);

/** The bytes a URL carries as they are, beside the letters and the digits. */
const URL_KEPT = '-._~';

/** The bytes a form carries as they are, beside the letters and the digits. */
const FORM_KEPT = '*-._';

/** How JSON escapes a character below U+0020 that has an escape of its own, and `"` and `\`. */
const ESCAPES: Readonly<Record<string, string>> = {
    '"': '\\"',
    '\\': '\\\\',
    '\n': '\\n',
    '\r': '\\r',
    '\t': '\\t',
    '\b': '\\b',
    '\f': '\\f',
};

/** `value` as `spelling` writes it. */
export function spelled(value: string, spelling: Spelling): string {
    switch (spelling) {
        case 'written':
            return value;
        case 'url':
            return percent(utf8(value), URL_KEPT);
        case 'form':
            return value
                .split(' ')
                .map((part) => percent(utf8(part), FORM_KEPT))
                .join('+');
        case 'json':
            return value.replace(
                /[\u0000-\u001f"\\]/g,
                (sign) => ESCAPES[sign] ?? `\\u${sign.charCodeAt(0).toString(16).padStart(4, '0')}`,
            );
        case 'base64':
            return base64(utf8(value));
        case 'base64_unpadded':
            return base64(utf8(value), false);
        case 'base64url':
            return urlSafe(base64(utf8(value)));
        case 'base64url_unpadded':
            return urlSafe(base64(utf8(value), false));
    }
}

/**
 * `secret` in every {@link Spelling}, each text once, in the order of {@link SPELLINGS}. Each
 * carries the secret's name, so a report counts it under the name the secret has.
 *
 * A blank secret has no spellings: it is in every text.
 */
export function spellings(secret: Secret): Secret[] {
    return each(secret, (text) => [text]);
}

/**
 * The same as {@link spellings}, with each spelling also in lower case and in upper case, for a
 * service that writes back what it was sent in a case of its own: a hexadecimal token, or the
 * digits of a percent-encoding. Each spelling is followed by its lower case and then its upper
 * case, and each text is kept the first time it comes.
 *
 * The case is changed for the letters `A` to `Z` alone. Which other letters have a case, and what
 * it is, differs between languages and their versions, and the answer must be the same in each.
 */
export function spellingsInEitherCase(secret: Secret): Secret[] {
    return each(secret, (text) => [
        text,
        text.replace(/[A-Z]/g, (letter) => letter.toLowerCase()),
        text.replace(/[a-z]/g, (letter) => letter.toUpperCase()),
    ]);
}

/** Whether `text` is nothing but white space, which is in every text. */
export function isBlank(text: string): boolean {
    return !/\P{White_Space}/u.test(text);
}

/** Every spelling of `secret`, as `cased` writes each, once each. */
function each(secret: Secret, cased: (text: string) => readonly string[]): Secret[] {
    const value = secret.expose();
    if (isBlank(value)) {
        return [];
    }
    const texts = new Set(SPELLINGS.flatMap((spelling) => cased(spelled(value, spelling))));
    return Array.from(texts, (text) => new Secret(text, secret.name));
}

/** `bytes` with each but a letter, a digit and those `kept` names as `%` and two digits. */
function percent(bytes: Uint8Array, kept: string): string {
    let out = '';
    for (const byte of bytes) {
        const sign = String.fromCharCode(byte);
        out +=
            /^[A-Za-z0-9]$/.test(sign) || kept.includes(sign)
                ? sign
                : `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
    }
    return out;
}

/** Base64 as a URL carries it. */
function urlSafe(written: string): string {
    return written.replaceAll('+', '-').replaceAll('/', '_');
}
