// The headers that carry a credential, and how the value of one is shown.
//
// A header's value is a `SecretText`, so a secret in it is redacted wherever it is shown. A caller
// may still give an `Authorization` as plain text, and that is shown nowhere either: by its
// header's name it is known for a credential. What says how it is sent, such as `Bearer `, stays.
import { isWhite, lower, trimmedWhite } from '@nightworksio/lunarlight-shared';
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
 * `token` and `key` among them. A number at the end of a word is none of it: `Session1` is a
 * session.
 */
export const CREDENTIAL_HEADER_WORDS: readonly string[] = [
    'assertion',
    'auth',
    'cookie',
    'csrf',
    'jwt',
    'mfa',
    'otp',
    'phpsessid',
    'session',
    'sessionid',
    'sid',
    'signature',
    'ticket',
    'totp',
    'xsrf',
];

/**
 * Last words of a header's name that say its value is a number, a time or a choice about the
 * credential that is named in front of them, as those of `X-Token-Count` and `X-Token-Expires` do.
 * In front of the credential's name they say nothing of it, as the value of `X-Reset-Token` is a
 * token, and nor do they in front of another word: that of `X-Token-Reset-Code` is a code.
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
    'status',
    'timestamp',
    'type',
    'used',
];

/** What may stand behind one of {@link OPEN_WORDS} and say no more, as in `X-Token-Expires-At`. */
export const OPEN_ENDS: readonly string[] = ['after', 'at', 'in', 'on'];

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
const SCHEMES: ReadonlySet<string> = new Set(AUTHORIZATION_SCHEMES.map((scheme) => lower(scheme)));

/** What a sub-protocol announces a credential by, beside a credential's name. */
export const PROTOCOL_NAMES: readonly string[] = [
    'auth',
    'authorization',
    'jwt',
    'session',
    'ticket',
];

/**
 * What opens nothing though a word of it names a credential, as a header's name writes it, by its
 * whole words: the name of a request, of what a cache holds, of a key and of a handshake's nonce, a
 * key that is published or sorted by, how many tokens a model reads and writes, what a signature
 * covers, and a vendor. The choice about credentials of a request across origins is one of them. A
 * name is read cut where its capitals cut it, and `WebSocket` is.
 */
export const OPEN_KEYS: readonly string[] = [
    'accept-signature',
    'access-control-allow-credentials',
    'auth0',
    'cache-key',
    'completion-tokens',
    'idempotency-key',
    'input-tokens',
    'key-id',
    'max-tokens',
    'output-tokens',
    'prompt-tokens',
    'public-key',
    'sec-web-socket-key',
    'sec-websocket-key',
    'signature-input',
    'sort-key',
    'surrogate-key',
    'total-tokens',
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
 * few names that open nothing, such as `Idempotency-Key`, are {@link OPEN_KEYS}, and so is what one
 * of {@link OPEN_WORDS} at the end says is no credential, and a number of `tokens` a limit of a rate
 * counts, as `X-RateLimit-Remaining-Tokens` does.
 */
export function withholdsHeader(name: string): boolean {
    const whole = spelled(name);
    return (
        CREDENTIAL_HEADERS.has(whole) || WITHHELD_HEADERS.has(whole) || cuts(name).some(namesOne)
    );
}

/** Whether a word of `name`, as one of its {@link cuts} writes it, says that it is a credential. */
function namesOne(name: string): boolean {
    const rated = /rate-?limit/.test(name);
    const words = name.split('-').filter((word) => word !== '');
    const open = openPlaces(words);
    const says = words.some((_, at) => !open.has(at) && saysCredential(words, at, rated));
    return authorizes(name) || (says && !endsOpen(words));
}

/**
 * Whether the word at `at` of `words`, a header's name, names a credential. A limit of a rate counts
 * `tokens`, but for those that are named, as access tokens are.
 */
function saysCredential(words: readonly string[], at: number, rated: boolean): boolean {
    const word = String(words[at]);
    if (rated && word === 'tokens' && !isAKeyName(words.slice(at - 1, at + 1).join(''))) {
        return false;
    }
    const one = word.replace(/(?<!\d)\d+$/, '').replace(/s$/, '');
    return namesAKey(word) || CREDENTIAL_HEADER_WORDS.includes(one);
}

/** Where in `words` the words of one of {@link OPEN_KEYS} stand. */
function openPlaces(words: readonly string[]): ReadonlySet<number> {
    const places = new Set<number>();
    for (const open of OPEN_KEYS) {
        const { length } = open.split('-');
        for (const at of words.keys()) {
            if (words.slice(at, at + length).join('-') === open) {
                Array.from({ length }, (_, next) => places.add(at + next));
            }
        }
    }
    return places;
}

/**
 * Whether `words`, a header's name, end with one of {@link OPEN_WORDS}, whichever of
 * {@link OPEN_ENDS} stands behind it.
 */
function endsOpen(words: readonly string[]): boolean {
    const last = words.at(OPEN_ENDS.includes(String(words.at(-1))) ? -2 : -1);
    return OPEN_WORDS.includes(String(last));
}

/** The word that names an `Authorization`, and more than one. */
const AUTHORIZATIONS: ReadonlySet<string> = new Set(['authorization', 'authorizations']);

/** Whether the header `name`, as one of its {@link cuts} writes it, is an `Authorization`, whoever hands it on. */
function authorizes(name: string): boolean {
    return name.split('-').some((word) => AUTHORIZATIONS.has(word));
}

/** The last word of `name`, as one of its {@link cuts} writes it. */
function lastWord(name: string): string {
    return name.slice(name.lastIndexOf('-') + 1);
}

/**
 * `name` as the lists write one, cut where a capital begins a word too, in the two ways one does.
 * `X-SessionId` is `x-session-id` in both, for a capital behind a small letter. For one behind two
 * others, `X-OTPCode` is `x-otp-code` in the second alone, and `X-JWTs` is `x-jwts` in the first
 * alone: a header is withheld where either says so. Behind one capital none begins a word, so
 * `X-OAuth-Scopes` holds no `auth`.
 */
function cuts(name: string): string[] {
    const first = name.replace(/(?<=[a-z0-9])(?=[A-Z])/g, '-');
    return [first, first.replace(/(?<=[A-Z]{2})(?=[A-Z][a-z])/g, '-')].map(spelled);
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
    if (
        ADDRESS_HEADERS.has(own) ||
        cuts(name).some((cut) => ADDRESS_LAST_WORDS.includes(lastWord(cut)))
    ) {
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
    if (cuts(name).some(authorizes)) {
        return authorization(value.redacted());
    }
    if (withholdsHeader(name)) {
        return maskedHeader(name, value.redacted());
    }
    const shown = isAUrl(bare) ? address(bare) : urlsWithin(bare);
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

/**
 * Whether `value`, of a header that is no `Authorization`, is written as one is: one of
 * {@link AUTHORIZATION_SCHEMES}, and white space and more after it.
 *
 * @internal
 */
export function opensWithAScheme(value: string): boolean {
    const [scheme, more] = value.split(/[ \t]/u).filter((word) => word !== '');
    return scheme !== undefined && more !== undefined && SCHEMES.has(lower(scheme));
}

/** Whether `value` is, whole, a URL, or a path with a query. */
function isAUrl(value: string): boolean {
    return (
        /^(?:[A-Za-z][A-Za-z0-9+.-]*:\/\/|\/[^?]*\?)/.test(value) &&
        !Array.from(value).some((character) => isWhite(character))
    );
}

/**
 * `value`, a text, with each URL in it as a URL is shown. What parts one from what is around it is
 * white space, a quote, a `<` or a `>`, none of which a URL holds. A `,` or a `;` may be a part of
 * its query, and goes with it.
 */
function urlsWithin(value: string): string {
    return value
        .split(/([\p{White_Space}"'<>])/u)
        .map(shownWord)
        .join('');
}

/**
 * Whether `text`, of no `/`, reads as a key.
 *
 * @internal
 */
export function readsAsKey(text: string): boolean {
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

/**
 * `protocol`, which names a credential, with what stands in front of that name withheld where it may
 * be the credential itself: a `:` or a `=` stands behind it, as in `given:token` and
 * `given:access-token`, or a word of it holds letters and digits, as `hunter2` does, and is no
 * version. `openai-api-key` is shown whole.
 */
function withoutFront(protocol: string): string {
    // Each word, and the sign after it.
    const pieces = protocol.split(/([.:=_-])/);
    const front = pieces.slice(0, Math.max(pieces.findIndex(announces), 0));
    const written = front.join('');
    // The sign in front of the name stays.
    const ends = front.some(isMixed)
        ? written.length - 1
        : Math.max(written.lastIndexOf(':'), written.lastIndexOf('='));
    return ends === -1 ? protocol : `${REDACTED}${protocol.slice(ends)}`;
}

/** Whether `word` holds letters and digits, and is no version, as `v2` is. */
function isMixed(word: string): boolean {
    const number = word.replace(/^v/i, '');
    return /\d/.test(number) && /\D/.test(number);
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
            // A name at its end may still announce the next.
            this.#afterAName = announces(String(protocol.split(/[.:=_-]/).pop()));
            // What stands in front may hold a key of its own.
            return readsAsKey(name) ? REDACTED : `${withoutFront(name)}${REDACTED}`;
        }
        if (readsAsKey(protocol)) {
            return REDACTED;
        }
        this.#afterAName = announces(protocol);
        return this.#afterAName ? withoutFront(protocol) : protocol;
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
 * part between a `-` and a `_`: `api-key.<key>` and `token-<token>`, while `openai-api-key` and
 * `session-refresh-token` are names to their end.
 */
function heldAfterAName(protocol: string): number | undefined {
    let starts = 0;
    for (const part of protocol.split(/[.:=]/)) {
        const ends = starts + part.length;
        const words = part.split(/[-_]/);
        const names = words.findIndex(announces);
        if (names !== -1) {
            const more = words.slice(names + 1);
            if (more.length === 0 || goesOnAsAName(more)) {
                return ends < protocol.length ? ends + 1 : undefined;
            }
            return starts + words.slice(0, names + 1).join('-').length + 1;
        }
        starts = ends + 1;
    }
    return undefined;
}

/**
 * Whether `more`, the words joined to one that announces a credential, are a part of its name: such
 * names, of which the last may be of several words.
 */
function goesOnAsAName(more: readonly string[]): boolean {
    // Where each word is such a name, the last is what is left.
    const other = more.findIndex((word) => !isAName(word));
    return isAName(more.slice(other).join(''));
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

/** What parts the links of a `Link`, where there is any: an empty element is passed over. */
const PARTS = /[\t ,]*/y;

/** The white space that may stand around each piece of a link. */
const BLANK = /[\t ]*/y;

/** The name of a parameter, where one stands. */
const NAME = /[!#$%&'*+.^_`|~0-9A-Za-z-]*/y;

/** A value that is not quoted, which may hold any character that ends none. */
const PLAIN = /[^\t ;,"]*/y;

/**
 * `value` of a `Link`, read by RFC 8288, with the target of each link in it and each parameter that
 * holds a URL shown as a URL is, or a marker where it is no list of links: where a credential
 * stands is not told then.
 */
function links(value: string): string {
    let shown = '';
    let at = 0;
    // The run of characters at `at`, which may be of none: each is read once, whatever follows it.
    const next = (run: RegExp): string => {
        run.lastIndex = at;
        const found = String(run.exec(value));
        at += found.length;
        return found;
    };
    // What stands at `at` as the value of the parameter `name`, in its quotes where it has them.
    const held = (name: string): string => {
        const end = value.startsWith('"', at) ? closing(value, at + 1) : undefined;
        if (end === undefined) {
            return parameterValue(name, next(PLAIN));
        }
        const quoted = parameterValue(name, value.slice(at + 1, end));
        at = end + 1;
        return `"${quoted}"`;
    };
    // Where the target of the next link ends, or -1 where no link follows.
    const target = (): number => {
        shown += next(PARTS);
        return value.startsWith('<', at) ? value.indexOf('>', at) : -1;
    };
    for (let end = target(); end !== -1; end = target()) {
        shown += `<${address(value.slice(at + 1, end))}>`;
        at = end + 1;
        shown += next(BLANK);
        while (value.startsWith(';', at)) {
            at += 1;
            const opens = next(BLANK);
            const name = next(NAME);
            shown += `;${opens}${name}${next(BLANK)}`;
            if (name !== '' && value.startsWith('=', at)) {
                at += 1;
                shown += `=${next(BLANK)}${held(name)}`;
            }
            shown += next(BLANK);
        }
        if (at < value.length && !value.startsWith(',', at)) {
            return REDACTED;
        }
    }
    return at === value.length ? shown : REDACTED;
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
    return Array.from(trimmedWhite(url)).some((character) => isWhite(character))
        ? REDACTED
        : SecretText.of(url).withoutCredentials();
}
