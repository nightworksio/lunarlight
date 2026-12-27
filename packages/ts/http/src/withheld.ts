// The headers that carry a credential, and how the value of one is shown.
//
// A header's value is a `SecretText`, so a secret in it is redacted wherever it is shown. A caller
// may still give an `Authorization` as plain text, and that is shown nowhere either: by its
// header's name it is known for a credential. What says how it is sent, such as `Bearer `, stays.
import { isWhite, lower, trimmedWhite } from '@nightworksio/lunarlight-bytes';
import {
    CREDENTIAL_ENDINGS,
    CREDENTIAL_LAST_WORDS,
    REDACTED,
    REDACTED_PREFIX,
    SecretText,
    plainName,
} from '@nightworksio/lunarlight-secret';

/**
 * Headers whose value is a credential: HTTP's own, the cookies of RFC 6265, and each vendor's for a
 * key or a token. It is a list of its own beside the keys of the redactor, so what finds a fault in
 * a redactor's scrubbing by it does not miss what the scrubbing misses.
 */
export const CREDENTIAL_HEADERS: ReadonlySet<string> = new Set([
    'api-key',
    'apikey',
    'authorization',
    'cookie',
    'private-token',
    'proxy-authorization',
    'set-cookie',
    'x-access-token',
    'x-amz-security-token',
    'x-api-key',
    'x-auth-token',
    'x-goog-api-key',
    'x-vault-token',
]);

/** Headers that carry a credential and end in none of {@link CREDENTIAL_ENDINGS}. */
export const WITHHELD_HEADERS: ReadonlySet<string> = new Set([
    'openticket-identifier',
    'x-gotify-key',
]);

/** Headers whose value is a URL. */
export const ADDRESS_HEADERS: ReadonlySet<string> = new Set([
    'content-location',
    'location',
    'referer',
]);

/** The longest name a marker has, in characters: what does not end within them is text. */
export const MOST_MARKER_CHARS = 128;

/** Whether the header `name` carries a credential, in any case, and with `_` for `-`. */
export function carriesCredential(name: string): boolean {
    return CREDENTIAL_HEADERS.has(spelled(name));
}

/**
 * Whether what shows the header `name` withholds its value: it {@link carriesCredential}, or its
 * name says that it does, as one of {@link WITHHELD_HEADERS} or as a credential's key says it
 * ({@link CREDENTIAL_ENDINGS}): each vendor names its own. A `key` alone says nothing, since
 * `Idempotency-Key` opens nothing.
 */
export function withholdsHeader(name: string): boolean {
    const own = spelled(name);
    return (
        CREDENTIAL_HEADERS.has(own) ||
        WITHHELD_HEADERS.has(own) ||
        CREDENTIAL_ENDINGS.some((ending) => plainName(own).endsWith(plainName(ending))) ||
        CREDENTIAL_LAST_WORDS.some((word) => own.split('-').at(-1) === plainName(word))
    );
}

/** `name` as the lists write one. */
function spelled(name: string): string {
    return lower(trimmedWhite(name).replaceAll('_', '-'));
}

/** Whether `text` is what a secret is shown as, named or not, and nothing else. */
export function isMarker(text: string): boolean {
    if (text === REDACTED) {
        return true;
    }
    const opened = `${REDACTED_PREFIX}:`;
    if (!text.startsWith(opened) || !text.endsWith(']')) {
        return false;
    }
    const name = Array.from(text.slice(opened.length, -1));
    return (
        name.length > 0 &&
        name.length <= MOST_MARKER_CHARS &&
        !name.some((character) => character === ']' || isWhite(character))
    );
}

/** One piece of a header's value, and whether it is a credential. */
type Piece = readonly [text: string, secret: boolean];

/** `text` cut after the first `sign` in it, or before it all where there is none. */
function after(text: string, sign: string): [string, string] {
    const at = text.indexOf(sign) + 1;
    return [text.slice(0, at), text.slice(at)];
}

/** A cookie, as its name and `=`, and its value. */
function pair(cookie: string): Piece[] {
    const [name, value] = after(cookie, '=');
    return [
        [name, false],
        [value, true],
    ];
}

/**
 * The value of the header `name`, which {@link carriesCredential} a credential, in pieces: what says how it
 * is sent, such as `Bearer `, stays.
 */
function pieces(name: string, value: string): Piece[] {
    switch (lower(name)) {
        case 'authorization':
        case 'proxy-authorization': {
            const [scheme, held] = after(value, ' ');
            return [
                [scheme, false],
                [held, true],
            ];
        }
        case 'set-cookie': {
            const end = value.indexOf(';');
            const cut = end === -1 ? value.length : end;
            return [...pair(value.slice(0, cut)), [value.slice(cut), false]];
        }
        case 'cookie':
            return value.split(/(?<=;)/u).flatMap((cookie) => {
                const ended = cookie.endsWith(';');
                const held = ended ? cookie.slice(0, -1) : cookie;
                return [...pair(held), [ended ? ';' : '', false] as const];
            });
        default:
            return [[value, true]];
    }
}

/**
 * `value`, that of the header `name`, which {@link carriesCredential}, with a marker for the
 * credential in it. A marker that stands there stays.
 */
export function maskedHeader(name: string, value: string): string {
    return pieces(name, value)
        .map(([piece, secret]) => (secret && piece !== '' && !isMarker(piece) ? REDACTED : piece))
        .join('');
}

/**
 * The credentials in `value`, that of the header `name`, which {@link carriesCredential}: none
 * where a marker stands in its place.
 */
export function credentialsOf(name: string, value: string): string[] {
    return pieces(name, value)
        .filter(([piece, secret]) => secret && piece !== '' && !isMarker(piece))
        .map(([piece]) => piece);
}

/**
 * `value` as the header `name` is shown with it: each secret in it by its redaction, and where
 * {@link withholdsHeader}, what was given as plain text withheld too. One that holds a URL, such as
 * `Location`, or several, as `Link` does, shows each as a URL is shown, and withholds what does not
 * read as one.
 */
export function shownHeader(name: string, value: SecretText): string {
    const own = spelled(name);
    const bare = value.redactedWith(() => REDACTED);
    if (ADDRESS_HEADERS.has(own)) {
        return address(bare);
    }
    if (own === 'link') {
        return links(bare);
    }
    if (own === 'refresh') {
        return refresh(bare);
    }
    return withholdsHeader(name) ? maskedHeader(name, value.redacted()) : value.redacted();
}

/**
 * `value` of a `Link`, with the target of each link in it, which stands between `<` and `>`, shown
 * as a URL is, or a marker where it is no list of links: a target is never told from what is beside
 * it then.
 */
function links(value: string): string {
    const [before = '', ...parts] = value.split('<');
    if (trimmedWhite(before) !== '') {
        return REDACTED;
    }
    let shown = before;
    for (const part of parts) {
        const at = part.indexOf('>');
        if (at < 0 || !/^\s*(?:[;,]|$)/.test(part.slice(at + 1))) {
            return REDACTED;
        }
        shown += `<${address(part.slice(0, at))}${part.slice(at)}`;
    }
    return shown;
}

/** The time of a `Refresh` and what parts it from the URL, by the HTML standard's reading of one. */
const TIMED = /^[\t\n\f\r ]*[\d.]+(?:[\t\n\f\r ]*[;,][\t\n\f\r ]*|[\t\n\f\r ]+)/;

/** What names the URL of a `Refresh`. */
const NAMED = /^url[\t\n\f\r ]*=[\t\n\f\r ]*/i;

/**
 * `value` of a `Refresh`, with the URL after its time shown as a URL is, by the steps the HTML
 * standard reads one in ("shared declarative refresh steps"): a time, a `;`, a `,` or white space,
 * and the URL, after `url=` or not and in quotes or not. What follows the closing quote is read by
 * nobody and withheld. A value that is none is shown as a URL whole.
 */
function refresh(value: string): string {
    const time = TIMED.exec(value)?.[0];
    if (time === undefined) {
        return address(value);
    }
    const rest = value.slice(time.length);
    const [name = ''] = NAMED.exec(rest) ?? [];
    const url = rest.slice(name.length);
    const opens = `${time}${name}`;
    const quote = url.charAt(0);
    if (quote !== '"' && quote !== "'") {
        return `${opens}${address(url)}`;
    }
    const end = url.indexOf(quote, 1);
    if (end === -1) {
        return `${opens}${quote}${address(url.slice(1))}`;
    }
    const after = url.slice(end + 1);
    const shown = `${opens}${quote}${address(url.slice(1, end))}${quote}`;
    return trimmedWhite(after) === '' ? `${shown}${after}` : `${shown}${REDACTED}`;
}

/**
 * `url`, in which every secret is a marker, as a URL is shown. One with white space within it is no
 * URL, and what it holds is withheld.
 */
function address(url: string): string {
    return Array.from(trimmedWhite(url)).some(isWhite)
        ? REDACTED
        : SecretText.of(url).withoutCredentials();
}
