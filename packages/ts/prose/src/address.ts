// A URL and an email address.

import { cut, lower } from '@nightworksio/lunarlight-bytes';
import { Url } from '@nightworksio/lunarlight-url';

import { ALNUM, LETTERS, among, holdsAny, madeOf, spaced } from './written.ts';

/**
 * The schemes whose URLs have no `//` after the colon. Any other text of a word, a colon and more
 * is a label and what it labels, `Note: read this`, which a URL parser reads as a URL of the
 * scheme `note`.
 */
export const OPAQUE_SCHEMES: readonly string[] = [
    'about',
    'blob',
    'data',
    'javascript',
    'magnet',
    'mailto',
    'sms',
    'tel',
    'urn',
];

/** Whether the URL package reads `text` as a URL. */
function parses(text: string): boolean {
    try {
        Url.parse(text);
        return true;
    } catch {
        return false;
    }
}

/**
 * Whether `text` is an absolute URL, or one that starts at its host, `//host/path`.
 *
 * The URL Standard reads nearly any text with a colon in it as a URL, and takes white space out of
 * one, so the text is first held to the shape a person means by a URL: no white space, and a
 * scheme followed by `//` or one of {@link OPAQUE_SCHEMES}. The URL package then reads it, so a
 * host no browser takes is no URL here either.
 *
 * The text starts with the letter a scheme starts with. The URL package holds the rest of a scheme
 * to what RFC 3986 writes one with, and it passes over a control character before one, which no
 * person means.
 */
export function isUrl(text: string): boolean {
    if (spaced(text)) {
        return false;
    }
    if (text.startsWith('//')) {
        // A host starts with a letter, a digit or the bracket of an IPv6 address, which tells
        // `//host` from a comment's `// note`.
        return among(`${ALNUM}[`, text[2]) && parses(`https:${text}`);
    }
    const parts = cut(text, ':');
    if (parts === undefined) {
        return false;
    }
    const [scheme, rest] = parts;
    const opaque = OPAQUE_SCHEMES.includes(lower(scheme));
    return (
        among(LETTERS, scheme[0]) &&
        (rest.startsWith('//') || (opaque && rest !== '')) &&
        parses(text)
    );
}

/** The most bytes of the part before the `@`, as RFC 5321 bounds it. */
const LOCAL = 64;

/** The most bytes of a domain, and of one label of it, as DNS bounds them. */
const DOMAIN = 253;
const LABEL = 63;

/** The marks RFC 5322 takes in an atom beside letters and digits. */
const ATEXT = "!#$%&'*+/=?^_`{|}~-";

/**
 * Whether `text` is an email address as most are written: RFC 5322's `addr-spec` with a dot-atom
 * before the `@` and a domain name after it.
 *
 * The quoted form and the address literal, `"a b"@[192.0.2.1]`, are left out: nobody types them,
 * and a reader of them takes prose with an `@` in it. The domain has two labels or more and its
 * last holds a letter, so `me@home` and `3@5.0` are not addresses.
 */
export function isEmail(text: string): boolean {
    const parts = cut(text, '@');
    if (parts === undefined) {
        return false;
    }
    return isLocal(parts[0]) && isDomain(parts[1]);
}

/**
 * Whether `local` is a dot-atom: atoms of letters, digits and marks, with one dot between each
 * two.
 */
function isLocal(local: string): boolean {
    return (
        local.length <= LOCAL &&
        local.split('.').every((atom) => atom !== '' && madeOf(ALNUM + ATEXT, atom))
    );
}

/** Whether `domain` is a name of two labels or more whose last holds a letter. */
function isDomain(domain: string): boolean {
    return (
        domain.length <= DOMAIN &&
        domain.includes('.') &&
        holdsAny(LETTERS, domain.slice(domain.lastIndexOf('.') + 1)) &&
        domain.split('.').every(isLabel)
    );
}

/** Whether `label` is letters, digits and hyphens, with no hyphen at either end. */
function isLabel(label: string): boolean {
    return (
        label.length >= 1 &&
        label.length <= LABEL &&
        !label.startsWith('-') &&
        !label.endsWith('-') &&
        madeOf(`${ALNUM}-`, label)
    );
}
