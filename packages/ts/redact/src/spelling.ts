// A known value in each way a text carries it.
//
// A redactor looks for a known value as it is written. A service that echoes it back has often
// written it again: into a URL, a form, a JSON string or Base64. Each of those is a value of its
// own to look for, and these are the ones a caller hands to a redactor's `known` beside the value.
//
// Where the wasm module is in use, the module spells a value, unless it holds half of a pair of
// surrogates.

import { Secret } from '@nightworksio/lunarlight-secret';

import { texts, written } from './spelled.ts';
import { spelledBy, spellingsBy } from './wasm.ts';

/**
 * One way a text carries a value, by its name in every language.
 *
 * - `written`: as it is.
 * - `url`: percent-encoded as RFC 3986 has a URL's query or path carry it: every byte of its UTF-8
 *   but a letter, a digit, `-`, `.`, `_` and `~` as `%` and two upper-case hexadecimal digits.
 * - `form`: as a form carries it, `application/x-www-form-urlencoded`: a space as `+`, and every
 *   byte but a letter, a digit, `*`, `-`, `.` and `_` as `%` and two upper-case hexadecimal digits.
 * - `form_spaced`: as a form carries it, but with a space as `%20` and not as `+`, as some clients
 *   write one.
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
    | 'form_spaced'
    | 'json'
    | 'base64'
    | 'base64_unpadded'
    | 'base64url'
    | 'base64url_unpadded';

/** Every spelling, in the order {@link spellings} answers them in. */
export { SPELLINGS } from './spelled.ts';

/**
 * `value` as `spelling` writes it.
 *
 * @throws TypeError for a spelling there is not.
 */
export function spelled(value: string, spelling: Spelling): string {
    return (wellFormed(value) ? spelledBy(value, spelling) : undefined) ?? written(value, spelling);
}

/**
 * `secret` in every {@link Spelling}, each text once, in the order of {@link SPELLINGS}. Each
 * carries the secret's name, so a report counts it under the name the secret has.
 *
 * A blank secret has no spellings: it is in every text.
 */
export function spellings(secret: Secret): Secret[] {
    return each(secret, false);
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
    return each(secret, true);
}

/** Whether `text` is nothing but white space, which is in every text. */
export function isBlank(text: string): boolean {
    return !/\P{White_Space}/u.test(text);
}

/**
 * Every spelling of `secret`, once each, and in either case where `eitherCase`. The module answers
 * none for a blank one as the package does.
 */
function each(secret: Secret, eitherCase: boolean): Secret[] {
    const value = secret.expose();
    const spelled =
        (wellFormed(value) ? spellingsBy(value, eitherCase) : undefined) ??
        (isBlank(value) ? [] : texts(value, eitherCase));
    return spelled.map((text) => new Secret(text, secret.name));
}

/**
 * Whether `value` holds no half of a pair of surrogates. The module reads a text as UTF-8, where
 * such a half is U+FFFD, and the package's own code writes it as it is where a spelling keeps it.
 */
function wellFormed(value: string): boolean {
    return !/\p{Cs}/u.test(value);
}
