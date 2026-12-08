// The package's own spellings of a value, for a host that has no module, or a module of another
// version, and for a value with half of a pair of surrogates in it, which the module reads as U+FFFD.

import { base64, utf8 } from '@nightworksio/lunarlight-bytes';

import type { Spelling } from './spelling.ts';

/** Every spelling, in the order the spellings of a value are answered in. */
export const SPELLINGS: readonly Spelling[] = Object.freeze([
    'written',
    'url',
    'form',
    'form_spaced',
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
    '"': String.raw`\"`,
    '\\': String.raw`\\`,
    '\n': String.raw`\n`,
    '\r': String.raw`\r`,
    '\t': String.raw`\t`,
    '\b': String.raw`\b`,
    '\f': String.raw`\f`,
};

/**
 * `value` as `spelling` writes it.
 *
 * @throws TypeError for a spelling there is not.
 */
export function written(value: string, spelling: Spelling): string {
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
        case 'form_spaced':
            return percent(utf8(value), FORM_KEPT);
        case 'json':
            return value.replace(
                /[\u0000-\u001f"\\]/g,
                (sign) =>
                    ESCAPES[sign] ??
                    String.raw`\u${Number(sign.codePointAt(0)).toString(16).padStart(4, '0')}`,
            );
        case 'base64':
            return base64(utf8(value));
        case 'base64_unpadded':
            return base64(utf8(value), false);
        case 'base64url':
            return urlSafe(base64(utf8(value)));
        case 'base64url_unpadded':
            return urlSafe(base64(utf8(value), false));
        default:
            throw new TypeError(`there is no spelling ${String(spelling satisfies never)}`);
    }
}

/**
 * Every spelling of `value`, once each, and each followed by its lower case and its upper case
 * where `eitherCase`. A blank value is left to the caller.
 */
export function texts(value: string, eitherCase: boolean): string[] {
    const cased = (text: string): readonly string[] =>
        eitherCase
            ? [
                  text,
                  text.replace(/[A-Z]/g, (letter) => letter.toLowerCase()),
                  text.replace(/[a-z]/g, (letter) => letter.toUpperCase()),
              ]
            : [text];
    return Array.from(new Set(SPELLINGS.flatMap((spelling) => cased(written(value, spelling)))));
}

/** `bytes` with each but a letter, a digit and those `kept` names as `%` and two digits. */
function percent(bytes: Uint8Array, kept: string): string {
    let out = '';
    for (const byte of bytes) {
        const sign = String.fromCodePoint(byte);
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
