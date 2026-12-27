// The headers that carry a credential, and how the value of one is shown.
//
// A header's value is a `SecretText`, so a secret in it is redacted wherever it is shown. A caller
// may still give an `Authorization` as plain text, and that is shown nowhere either: by its
// header's name it is known for a credential. What says how it is sent, such as `Bearer `, stays.
import { isWhite, lower, trimmedWhite } from '@nightworksio/lunarlight-bytes';
import {
    REDACTED,
    REDACTED_PREFIX,
    SecretText,
    isAKeyName,
    namesAKey,
    pathWithoutCredentials,
} from '@nightworksio/lunarlight-secret';

import { percentDecoded } from './percent.ts';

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

/** Headers that carry a credential, which no word of their name says. */
export const WITHHELD_HEADERS: ReadonlySet<string> = new Set(['openticket-identifier']);

/**
 * Words of a header's name that say its value is a credential, beside those that name one anywhere,
 * `token` and `key` among them.
 */
export const CREDENTIAL_HEADER_WORDS: readonly string[] = [
    'assertion',
    'cookie',
    'jwt',
    'otp',
    'session',
];

/**
 * Words of a header's name that say its value is a number, a time or a choice, whatever it is of, as
 * those of `X-Token-Count` and `Access-Control-Allow-Credentials` do.
 */
export const OPEN_WORDS: readonly string[] = [
    'algorithm',
    'allow',
    'count',
    'expires',
    'limit',
    'ratelimit',
    'remaining',
    'reset',
    'used',
];

/**
 * The schemes an `Authorization` is written in: those that are registered, and those that real
 * services ask for. What stands first in one of another scheme may be the credential itself, so
 * nothing of it is shown.
 */
export const AUTHORIZATION_SCHEMES: readonly string[] = [
    'ApiKey',
    'AWS',
    'AWS4-HMAC-SHA256',
    'Basic',
    'Bearer',
    'Bot',
    'Concealed',
    'Digest',
    'DPoP',
    'GenieKey',
    'GNAP',
    'GoogleLogin',
    'Hawk',
    'HMAC',
    'HOBA',
    'Key',
    'Klaviyo-API-Key',
    'MAC',
    'Mutual',
    'Negotiate',
    'NTLM',
    'OAuth',
    'PrivateToken',
    'SCRAM-SHA-1',
    'SCRAM-SHA-256',
    'SharedAccessSignature',
    'SharedKey',
    'SharedKeyLite',
    'Signature',
    'Splunk',
    'SSWS',
    'Token',
    'vapid',
    'Zoho-oauthtoken',
];

/** The same, as one is compared. */
const SCHEMES: ReadonlySet<string> = new Set(AUTHORIZATION_SCHEMES.map(lower));

/** What a sub-protocol announces a credential by, beside a credential's name. */
export const PROTOCOL_NAMES: readonly string[] = [
    'auth',
    'authorization',
    'jwt',
    'session',
    'ticket',
];

/**
 * The keys that open nothing, as a header's name writes them: the name of a request, of what a cache
 * holds, of a handshake's nonce, and a key that is published.
 */
export const OPEN_KEYS: readonly string[] = [
    'cache-key',
    'idempotency-key',
    'public-key',
    'sec-websocket-key',
    'surrogate-key',
];

/** Headers whose value is a URL, beside those {@link ADDRESS_LAST_WORDS} tells. */
export const ADDRESS_HEADERS: ReadonlySet<string> = new Set([
    'azure-asyncoperation',
    'destination',
    'origin',
    'referer',
    'sourcemap',
]);

/**
 * The last word of a header's name that says its value is a URL or a path, as `Location`,
 * `X-Original-URL` and `X-Forwarded-Path` do.
 */
export const ADDRESS_LAST_WORDS: readonly string[] = ['location', 'path', 'redirect', 'uri', 'url'];

/** The longest name a marker has, in characters: what does not end within them is text. */
export const MOST_MARKER_CHARS = 128;

/** Whether the header `name` carries a credential, in any case, and with `_` for `-`. */
export function carriesCredential(name: string): boolean {
    return CREDENTIAL_HEADERS.has(spelled(name));
}

/**
 * Whether what shows the header `name` withholds its value: it {@link carriesCredential}, or its
 * name says that it does, as one of {@link WITHHELD_HEADERS} or by a word of it, whole, as a path's
 * segment says it or as one of {@link CREDENTIAL_HEADER_WORDS} does: each vendor names its own. The
 * few keys that open nothing, such as `Idempotency-Key`, are {@link OPEN_KEYS}, and so is what one
 * of {@link OPEN_WORDS} says is no credential.
 */
export function withholdsHeader(name: string): boolean {
    const own = spelled(name);
    const words = own.split('-');
    const named = OPEN_KEYS.reduce((left, open) => left.replaceAll(open, ''), own);
    const says =
        namesAKey(named) ||
        words.some((word) => CREDENTIAL_HEADER_WORDS.includes(word.replace(/s$/, '')));
    return (
        CREDENTIAL_HEADERS.has(own) ||
        WITHHELD_HEADERS.has(own) ||
        authorizes(own) ||
        (says && !words.some((word) => OPEN_WORDS.includes(word)))
    );
}

/** Whether the header `name`, spelled as the lists write one, is an `Authorization`, whoever hands it on. */
function authorizes(name: string): boolean {
    return name.split('-').includes('authorization');
}

/** The last word of `name`, spelled as the lists write one. */
function lastWord(name: string): string {
    return name.slice(name.lastIndexOf('-') + 1);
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
 * `Location` or any whose whole value reads as one, or several, as `Link` does, shows each as a URL
 * is shown, and withholds what does not read as one. A sub-protocol that carries a credential is
 * withheld by {@link shownProtocols}, and of an `Authorization` no more is shown than its scheme,
 * where that is one of {@link AUTHORIZATION_SCHEMES}.
 */
export function shownHeader(name: string, value: SecretText): string {
    return shownAfter(name, value, new Offered());
}

/**
 * Each of `headers` as {@link shownHeader} shows it, where the lines of one header are read as the
 * one list they are: a credential may stand in another line than its name.
 */
export function shownHeaders(
    headers: readonly (readonly [name: string, value: SecretText])[],
): [name: string, shown: string][] {
    const offered = new Offered();
    return headers.map(([name, value]) => [name, shownAfter(name, value, offered)]);
}

/** `value` as the header `name` is shown with it, after the sub-protocols `offered` has read. */
function shownAfter(name: string, value: SecretText, offered: Offered): string {
    const own = spelled(name);
    const bare = value.redactedWith(() => REDACTED);
    if (ADDRESS_HEADERS.has(own) || ADDRESS_LAST_WORDS.includes(lastWord(own))) {
        return address(bare);
    }
    if (own === 'link') {
        return links(bare);
    }
    if (own === 'refresh') {
        return refresh(bare);
    }
    if (own === 'sec-websocket-protocol') {
        return offered.value(bare);
    }
    if (authorizes(own)) {
        return authorization(value.redacted());
    }
    if (withholdsHeader(name)) {
        return maskedHeader(name, value.redacted());
    }
    const shown = isAUrl(bare) ? address(bare) : bare;
    return shown === bare ? value.redacted() : shown;
}

/**
 * `value` of an `Authorization` with its credential withheld, and all of it where it opens with none
 * of {@link AUTHORIZATION_SCHEMES}. A marker that stands there stays.
 */
function authorization(value: string): string {
    const [scheme] = after(value, ' ');
    if (SCHEMES.has(lower(scheme.slice(0, -1)))) {
        return maskedHeader('authorization', value);
    }
    return value === '' || isMarker(value) ? value : REDACTED;
}

/** Whether `value` is, whole, a URL, or a path with a query. */
function isAUrl(value: string): boolean {
    return (
        /^(?:[A-Za-z][A-Za-z0-9+.-]*:\/\/|\/[^?]*\?)/.test(value) &&
        !Array.from(value).some((character) => isWhite(character))
    );
}

/** Whether `text`, of no `/`, reads as a key. */
function isKey(text: string): boolean {
    return pathWithoutCredentials(`/${text}`) !== `/${text}`;
}

/**
 * The sub-protocols of a WebSocket handshake as they are shown. Some services take a credential as
 * one, since a browser sends no header of its own: after a name that says so, `api-key.<key>`,
 * `token-<token>` or `access_token, <token>`, or as it is. Each such one is withheld, and what names it stays.
 */
export function shownProtocols(offered: readonly string[]): string[] {
    const read = new Offered();
    return offered.map((protocol) => read.shown(protocol));
}

/** What the sub-protocols read so far say of the next. */
class Offered {
    /** Whether the last of them names a credential, which the next one is. */
    #afterAName = false;

    /**
     * `protocol`, the next, as it is shown. An empty one is none, as RFC 9110 has it of a list, and
     * stands between a name and its credential. After a name, one is the credential whatever it
     * says, but for another name.
     */
    shown(protocol: string): string {
        if (protocol === '') {
            return '';
        }
        const after = this.#afterAName;
        this.#afterAName = false;
        if (after && !isAName(protocol)) {
            return REDACTED;
        }
        const held = heldAfterAName(protocol);
        if (held !== undefined) {
            const name = protocol.slice(0, held);
            // What stands in front may hold a key of its own.
            return isKey(name) ? REDACTED : `${name}${REDACTED}`;
        }
        if (isKey(protocol)) {
            return REDACTED;
        }
        this.#afterAName = announces(protocol);
        return protocol;
    }

    /** `value` of a `Sec-WebSocket-Protocol`, a list of the next ones, each shown in its place. */
    value(value: string): string {
        return value
            .split(',')
            .map((element) => {
                const protocol = element.replace(/^[\t ]+|(?<![\t ])[\t ]+$/g, '');
                return element.replace(protocol, () => this.shown(protocol));
            })
            .join(',');
    }
}

/**
 * Where in `protocol` the credential begins that a part of it announces, or nothing where none does,
 * or where it announces the next one. Its parts stand between a `.`, a `:` and a `=`, and a word of a
 * part between a `-` and a `_`: `api-key.<key>` and `token-<token>`, while `openai-api-key` is a name
 * to its end.
 */
function heldAfterAName(protocol: string): number | undefined {
    let starts = 0;
    for (const part of protocol.split(/[.:=]/)) {
        const ends = starts + part.length;
        const words = part.split(/[-_]/);
        if (announces(String(words.pop()))) {
            return ends < protocol.length ? ends + 1 : undefined;
        }
        const names = words.findIndex(announces);
        if (names !== -1) {
            return starts + words.slice(0, names + 1).join('-').length + 1;
        }
        starts = ends + 1;
    }
    return undefined;
}

/** Whether a word of `text` says that a credential follows. */
function announces(text: string): boolean {
    return (
        namesAKey(text) ||
        lower(text)
            .split(/[^a-z0-9]/)
            .some(isAProtocolName)
    );
}

/** Whether `text` is, whole, what announces a credential. */
function isAName(text: string): boolean {
    return isAKeyName(text) || isAProtocolName(lower(text));
}

/** Whether `word`, in small letters, is one of {@link PROTOCOL_NAMES}. */
function isAProtocolName(word: string): boolean {
    return PROTOCOL_NAMES.includes(word);
}

/** What a link of a `Link` opens with: what parts it from the one before, and its target. */
const LINK = /([\t ,]*)<([^>]*)>/y;

/** A parameter of a link up to its value: what parts it from what is before, its name, and a `=`. */
const PARAMETER = /([\t ]*;[\t ]*)(?:([!#$%&'*+.^_`|~0-9A-Za-z-]+)([\t ]*)(=[\t ]*)?)?/y;

/** A value that is not quoted, which may hold any character that ends none. */
const PLAIN = /[^\t ;,"]*/y;

/** What stands after the parameters of a link: the comma in front of the next, or the end. */
const ENDS = /[\t ]*(?=,|$)/y;

/**
 * `value` of a `Link`, read by RFC 8288, with the target of each link in it and each parameter that
 * holds a URL shown as a URL is, or a marker where it is no list of links: where a credential
 * stands is not told then.
 */
function links(value: string): string {
    let shown = '';
    let at = 0;
    const next = (pattern: RegExp): RegExpExecArray | null => {
        pattern.lastIndex = at;
        const found = pattern.exec(value);
        at += found?.[0].length ?? 0;
        return found;
    };
    for (let link = next(LINK); link !== null; link = next(LINK)) {
        shown += `${String(link[1])}<${address(String(link[2]))}>`;
        for (let one = next(PARAMETER); one !== null; one = next(PARAMETER)) {
            const [opens, , name, , equals] = one;
            shown += opens;
            if (equals === undefined) {
                continue;
            }
            const end = value.startsWith('"', at) ? closing(value, at + 1) : undefined;
            if (end === undefined) {
                shown += parameterValue(String(name), String(next(PLAIN)));
            } else {
                shown += `"${parameterValue(String(name), value.slice(at + 1, end))}"`;
                at = end + 1;
            }
        }
        const ends = next(ENDS);
        if (ends === null) {
            return REDACTED;
        }
        shown += ends[0];
    }
    const rest = value.slice(at);
    // An empty element of a list is passed over.
    return /^[\t ,]*$/.test(rest) ? shown + rest : REDACTED;
}

/** A quote, or a backslash and what stands after it, which closes nothing. */
const QUOTE = /\\[^]|"/g;

/** Where the quote is that closes the text at `from`: the first no backslash stands in front of. */
function closing(text: string, from: number): number | undefined {
    QUOTE.lastIndex = from;
    let found = QUOTE.exec(text);
    while (found !== null && found[0] !== '"') {
        found = QUOTE.exec(text);
    }
    return found?.index;
}

/**
 * `held`, the value of a link's parameter `name`, as it is shown: `anchor` is a URL, and so may each
 * word of another be. One whose name says it is a credential is withheld, and so is one that is
 * written with escapes, by a backslash or as RFC 8187 has it after a `*`, where it would lose
 * something written without them.
 */
function parameterValue(name: string, held: string): string {
    if (namesAKey(name)) {
        return REDACTED;
    }
    const extended = name.endsWith('*');
    const anchor = ['anchor', 'anchor*'].includes(lower(name));
    const shown = (text: string): string =>
        anchor ? address(text) : text.split(' ').map(shownWord).join(' ');
    if (!extended && !held.includes('\\')) {
        return shown(held);
    }
    const read = extended ? percentDecoded(held) : held.replaceAll('\\', '');
    return read !== undefined && shown(read) === read ? held : REDACTED;
}

/**
 * `word` of a text, as a URL is shown where it is one: it holds a `://`, or a query with a parameter
 * in it.
 */
function shownWord(word: string): string {
    const query = word.slice(after(word, '?')[0].length);
    const given = query !== word && query.includes('=');
    return given || word.includes('://') ? address(word) : word;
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
