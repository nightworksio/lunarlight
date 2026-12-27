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
    isAKeyName,
    namesAKey,
    pathWithoutCredentials,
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

/** Headers that carry a credential, which no ending of their name says. */
export const WITHHELD_HEADERS: ReadonlySet<string> = new Set(['openticket-identifier']);

/**
 * What the few headers end with that end in `-key` and open nothing: the name of a request, of what
 * a cache holds, of a handshake's nonce, and a key that is published.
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
    'content-location',
    'destination',
    'location',
    'operation-location',
    'referer',
]);

/** The last word of a header's name that says its value is a URL, as `X-Original-URL` does. */
export const ADDRESS_LAST_WORDS: readonly string[] = ['uri', 'url'];

/** The longest name a marker has, in characters: what does not end within them is text. */
export const MOST_MARKER_CHARS = 128;

/** Whether the header `name` carries a credential, in any case, and with `_` for `-`. */
export function carriesCredential(name: string): boolean {
    return CREDENTIAL_HEADERS.has(spelled(name));
}

/**
 * Whether what shows the header `name` withholds its value: it {@link carriesCredential}, or its
 * name says that it does, as one of {@link WITHHELD_HEADERS} or as a credential's key says it
 * ({@link CREDENTIAL_ENDINGS}), or as a `-key` at its end does: each vendor names its own. The few
 * keys that open nothing, such as `Idempotency-Key`, are {@link OPEN_KEYS}.
 */
export function withholdsHeader(name: string): boolean {
    const own = spelled(name);
    return (
        CREDENTIAL_HEADERS.has(own) ||
        WITHHELD_HEADERS.has(own) ||
        CREDENTIAL_ENDINGS.some((ending) => plainName(own).endsWith(plainName(ending))) ||
        CREDENTIAL_LAST_WORDS.some((word) => lastWord(own) === plainName(word)) ||
        (lastWord(own) === 'key' && !OPEN_KEYS.some((open) => own.endsWith(open)))
    );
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
 * `Location`, or several, as `Link` does, shows each as a URL is shown, and withholds what does not
 * read as one. A sub-protocol that carries a credential is withheld by {@link shownProtocols}, and
 * an `Authorization` whose scheme reads as a key is withheld whole.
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
    if (/^(?:proxy-)?authorization$/.test(own) && isKey(String(bare.split(' ', 1)))) {
        return REDACTED;
    }
    return withholdsHeader(name) ? maskedHeader(name, value.redacted()) : value.redacted();
}

/** Whether `text`, of no `/`, reads as a key. */
function isKey(text: string): boolean {
    return pathWithoutCredentials(`/${text}`) !== `/${text}`;
}

/**
 * The sub-protocols of a WebSocket handshake as they are shown. Some services take a credential as
 * one, since a browser sends no header of its own: after a name that says so, `api-key.<key>` or
 * `access_token, <token>`, or as it is. Each such one is withheld, and what names it stays.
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
        if (after && !isAKeyName(protocol)) {
            return REDACTED;
        }
        const parts = protocol.split('.');
        const names = parts.slice(0, -1).findIndex(namesAKey);
        if (names !== -1) {
            return `${parts.slice(0, names + 1).join('.')}.${REDACTED}`;
        }
        if (isKey(protocol)) {
            return REDACTED;
        }
        this.#afterAName = namesAKey(protocol);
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
 * `held`, the value of a link's parameter `name`, as it is shown: `anchor` is a URL, and so is each
 * word of another that holds a `://`. One with an escape in it is no URL as it is written, and is
 * withheld where it is one without.
 */
function parameterValue(name: string, held: string): string {
    const anchor = lower(name) === 'anchor';
    if (held.includes('\\') && (anchor || held.replaceAll('\\', '').includes('://'))) {
        return REDACTED;
    }
    return anchor
        ? address(held)
        : held
              .split(' ')
              .map((word) => (word.includes('://') ? address(word) : word))
              .join(' ');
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
