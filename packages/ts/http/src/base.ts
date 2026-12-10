// The URL a credential may be sent below, and the origin of any URL, as the Rust crate
// `lunarlight-http` reads them.
//
// A client that holds a token sends it with every request below the API it was given, so where
// that API is decides who may read the token. Its URL is `https`, or `http` where the caller
// allows plain HTTP, and never one with a login in it, which a client would send on as a
// credential of its own. A base has no fragment, which no server is sent, and no query, which the
// paths below it could not keep; an endpoint, a URL that is itself asked, may have a query
// (RFC 6749, section 3.1).
//
// The rule is read from the text the caller gave, byte by byte, and the text is kept as written,
// so every language refuses the same URLs and sends to the same ones.

import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { split } from './reference.ts';
import { trimmedEnd } from './trim.ts';

/**
 * Where plain `http` may be sent: nowhere, to this machine's own loopback address alone
 * (`localhost`, `127.0.0.1` or `[::1]`), or to any host, as the caller allowed.
 */
export type Plain = 'refused' | 'loopback' | 'allowed';

/** What is wrong with a text that is no base, by its name in every language. */
export type BaseFault = 'character' | 'scheme' | 'plain' | 'login' | 'host' | 'query' | 'fragment';

/** What each fault says, as a sentence without its full stop. */
const SAYS: Readonly<Record<BaseFault, string>> = {
    character: 'holds a character a URL writes encoded',
    scheme: 'is neither https nor http',
    plain: 'is plain http to a host it may not be sent to',
    login: 'has a login in it',
    host: 'has no host, or a port that is not a number up to 65535',
    query: 'has a query',
    fragment: 'has a fragment',
};

/** The hosts that are this machine's own, as a URL writes them. */
const LOOPBACK: ReadonlySet<string> = new Set(['localhost', '127.0.0.1', '[::1]']);

/** The port each scheme an origin is read for has as its own. */
const OWN_PORTS: ReadonlyMap<string, string> = new Map([
    ['https', '443'],
    ['http', '80'],
]);

/**
 * Why a text is no base. It holds the fault and never the text: a text that is no base may hold a
 * login, and a login is a credential.
 */
export class BaseError extends Error {
    override readonly name = 'BaseError';
    /** The fault's name, the same in every language. */
    readonly kind: BaseFault;

    /** @internal */
    constructor(kind: BaseFault) {
        super(`the URL ${SAYS[kind]}`);
        this.kind = kind;
    }
}

/**
 * A URL a credential may be sent below: `https`, or `http` where the caller allows it, with a
 * host, and with no login and no fragment. It is kept as written; {@link Base.origin} is the form
 * it is compared in.
 */
export class Base {
    readonly #text: string;

    private constructor(text: string) {
        this.#text = text;
    }

    /**
     * `text` as a base: a root other URLs are below, with no query.
     *
     * @throws {BaseError} where it is no base, as its fault says
     */
    static new(text: string, plain: Plain = 'refused'): Base {
        return Base.#read(text, plain, false);
    }

    /**
     * `text` as an endpoint: a URL that is itself asked, which may have a query, kept as
     * parameters are added to it.
     *
     * @throws {BaseError} where it is no endpoint: as {@link Base.new} refuses, but for a query
     */
    static endpoint(text: string, plain: Plain = 'refused'): Base {
        return Base.#read(text, plain, true);
    }

    static #read(text: string, plain: Plain, query: boolean): Base {
        if (!/^[\x21-\x7e]*$/.test(text)) {
            throw new BaseError('character');
        }
        const parts = split(text);
        if (
            parts.authority === undefined ||
            (parts.scheme !== 'https' && parts.scheme !== 'http')
        ) {
            throw new BaseError('scheme');
        }
        if (parts.authority.includes('@')) {
            throw new BaseError('login');
        }
        const found = hostAndPort(parts.authority);
        if (found === undefined) {
            throw new BaseError('host');
        }
        if (parts.fragment !== undefined) {
            throw new BaseError('fragment');
        }
        if (parts.query !== undefined && !query) {
            throw new BaseError('query');
        }
        const reached =
            parts.scheme === 'https' ||
            plain === 'allowed' ||
            (plain === 'loopback' && LOOPBACK.has(lowered(found[0])));
        if (!reached) {
            throw new BaseError('plain');
        }
        return new Base(text);
    }

    /** The URL, as it was written. */
    asStr(): string {
        return this.#text;
    }

    /** The URL, as it was written: {@link Base.asStr}. */
    toString(): string {
        return this.#text;
    }

    /** Whether it is plain `http`. */
    isPlain(): boolean {
        return this.#text.startsWith('http:');
    }

    /** Its path, as it was written: empty where it has none. */
    path(): string {
        return split(this.#text).path;
    }

    /** Its query, as it was written, where it has one. */
    query(): string | undefined {
        return split(this.#text).query;
    }

    /** Whether it is an origin alone: a path of at most `/`, and no query. */
    isOrigin(): boolean {
        return ['', '/'].includes(this.path()) && this.query() === undefined;
    }

    /** Its origin, in the form origins are compared in, as {@link originOf} writes it. */
    origin(): string {
        // A base is HTTP's, with a host, so it has an origin.
        return String(originOf(this.#text));
    }

    /**
     * Whether `url` is below it, where its credential may go: of the same origin, with a path that
     * is its path, its `/` at the end left out, and then a `/` and more.
     */
    holds(url: string): boolean {
        const root = trimmedEnd(this.path(), /\//);
        const { path } = split(url);
        return (
            originOf(url) === this.origin() && path.startsWith(root) && path[root.length] === '/'
        );
    }
}

/**
 * The origin of `url`, its scheme, host and port as a browser compares them, where it is an
 * `http` or `https` URL with a host: the scheme and the host in lower case, any login left out,
 * and the port only where it is not the scheme's own, without the zeros it began with.
 *
 * Nothing else is changed: a host is not decoded, mapped to its ASCII form or read as an address,
 * so two spellings of one address are two origins.
 */
export function originOf(url: string): string | undefined {
    const { scheme: written, authority } = split(url);
    const scheme = lowered(written ?? '');
    const own = OWN_PORTS.get(scheme);
    if (own === undefined || authority === undefined) {
        return undefined;
    }
    const found = hostAndPort(authority.slice(authority.lastIndexOf('@') + 1));
    if (found === undefined) {
        return undefined;
    }
    const [host, port] = found;
    const trimmed = port?.replace(/^0+/, '') ?? own;
    const shown = trimmed === '' ? '0' : trimmed;
    const shownPort = shown === own ? '' : `:${shown}`;
    return `${scheme}://${lowered(host)}${shownPort}`;
}

/**
 * A URL a service led to, such as a redirect's or one it handed out: its origin shown, so that an
 * error says where it led, and the rest held as a secret, because a service signs the URLs it hands
 * out and a signature in a query is a credential.
 *
 * The origin is shown where `url` begins with it as {@link originOf} writes it, as a URL parser
 * writes a URL back. Anything else is held whole: a URL with a login in it, one written with an
 * upper-case scheme or host, and one that is not `http` or `https`.
 */
export function led(url: string): SecretText {
    const origin = originOf(url);
    return origin !== undefined && url.startsWith(origin)
        ? SecretText.of(origin).thenSecret(Secret.of(url.slice(origin.length)))
        : SecretText.of(Secret.of(url));
}

/** `text` with the capitals of ASCII alone in lower case, as a URL's scheme and host compare. */
function lowered(text: string): string {
    return text.replace(/[A-Z]+/g, (capitals) => capitals.toLowerCase());
}

/**
 * The host of `authority` and its port, where it has a host and any port is digits that name a
 * port: 65535 at most, with any zeros before.
 */
export function hostAndPort(authority: string): readonly [string, string | undefined] | undefined {
    let host: string;
    let port: string | undefined;
    if (authority.startsWith('[')) {
        const end = authority.indexOf(']');
        if (end < 0) {
            return undefined;
        }
        host = authority.slice(0, end + 1);
        const after = authority.slice(end + 1);
        if (after !== '' && !after.startsWith(':')) {
            return undefined;
        }
        port = after === '' ? undefined : after.slice(1);
    } else {
        const at = authority.indexOf(':');
        host = at < 0 ? authority : authority.slice(0, at);
        port = at < 0 ? undefined : authority.slice(at + 1);
    }
    // A port is 16 bits; its digits are counted before any is read as a number, so a long run of
    // them is refused without overflow.
    const significant = port?.replace(/^0+/, '') ?? '';
    const digits =
        port === undefined ||
        (/^\d+$/.test(port) && significant.length <= 5 && Number(significant) <= 65_535);
    return host !== '' && host !== '[]' && digits ? [host, port] : undefined;
}
