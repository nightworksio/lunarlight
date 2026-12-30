// A URL read as the WHATWG URL Standard reads one, through the platform's own `URL`, which reads
// it by the same standard, with the parts the Rust crate `lunarlight-url` holds told apart where
// the platform's API runs them together, and its login and query withheld wherever it is shown.

import { longerThan } from '@nightworksio/lunarlight-shared';
import type { Said, Says } from '@nightworksio/lunarlight-said';
import { REDACTED, inspectedAsRedacted, withoutCredentials } from '@nightworksio/lunarlight-secret';

import { kindTooLong, platformInvalid } from './messages.ts';
import { MOST_URL_BYTES, SPECIAL_SCHEMES } from './tables.ts';

/** What a URL's host is, as the crate's `Host` tells them apart. */
export type HostKind = 'domain' | 'ipv4' | 'ipv6' | 'opaque' | 'empty';

/** A URL's host: what it is, and its text as the URL writes it, an IPv6 address in brackets. */
export interface Host {
    readonly kind: HostKind;
    readonly text: string;
}

/**
 * Why a text is no URL: `too_long` where it is longer than {@link MOST_URL_BYTES}, as the crate
 * says, and `invalid` where the platform refused it, which says no more than that.
 */
export type UrlErrorKind = 'invalid' | 'too_long';

/** Why a text is no URL. */
export class UrlError extends Error implements Says {
    override readonly name = 'UrlError';
    /** The kind of refusal. */
    readonly kind: UrlErrorKind;
    /** What it says, in no language. */
    readonly said: Said;

    constructor(kind: UrlErrorKind = 'invalid') {
        const message = kind === 'too_long' ? kindTooLong() : platformInvalid();
        super(message.english);
        this.kind = kind;
        this.said = message.said;
    }
}

/** Whether `scheme` is special: `ftp`, `file`, `http`, `https`, `ws` or `wss`. */
export function isSpecial(scheme: string): boolean {
    return SPECIAL_SCHEMES.some(([special]) => special === scheme);
}

/** The default port of `scheme`, where it is special and has one. */
export function defaultPort(scheme: string): number | undefined {
    return SPECIAL_SCHEMES.find(([special]) => special === scheme)?.[1] ?? undefined;
}

/**
 * A last label of digits alone, after a dot: the standard writes an IPv4 address as four decimal
 * numbers parted by dots, and a special URL's domain never ends in such a label, since one that
 * does is read as an address or refused.
 */
const IPV4 = /\.\d+$/u;

/** A URL's username and password, which nothing but a method named `expose…` shows. */
export class Userinfo {
    readonly #name: string;
    readonly #word: string | undefined;

    constructor(name: string, word: string | undefined) {
        this.#name = name;
        this.#word = word;
    }

    /** The username, percent-encoded as the URL writes it. */
    exposeUsername(): string {
        return this.#name;
    }

    /** The password, percent-encoded as the URL writes it, where there is one. */
    exposePassword(): string | undefined {
        return this.#word;
    }

    /** Whether it holds a password. */
    hasPassword(): boolean {
        return this.#word !== undefined;
    }

    /** What it is shown as anywhere: `[REDACTED]`. */
    redacted(): string {
        return REDACTED;
    }

    toString(): string {
        return REDACTED;
    }

    toJSON(): string {
        return REDACTED;
    }
}

inspectedAsRedacted(Userinfo);

/**
 * A URL, read as the URL Standard reads one, as the crate reads it: by the platform's `URL`.
 *
 * Its login is given by nothing but a method whose name starts with `expose`. Its string, its JSON
 * and what Node's inspector prints write the URL with its login, its whole query, a fragment of
 * parameters and a key in its path as `[REDACTED]`; a caller that shows a query takes it by
 * {@link Url.query}.
 */
export class Url {
    readonly #url: URL;

    private constructor(url: URL) {
        this.#url = url;
    }

    /**
     * The URL `input` writes, on its own.
     *
     * @throws {UrlError} When `input` is no URL, or is longer than {@link MOST_URL_BYTES}.
     */
    static parse(input: string): Url {
        return Url.#read(input, undefined);
    }

    /**
     * The URL `input` writes, resolved against this one, as a browser resolves a link against the
     * page it is on.
     *
     * @throws {UrlError} When `input` is no URL, even against this one, or is longer than
     *     {@link MOST_URL_BYTES}.
     */
    join(input: string): Url {
        return Url.#read(input, this.#url);
    }

    static #read(input: string, base: URL | undefined): Url {
        if (longerThan(input, MOST_URL_BYTES)) {
            throw new UrlError('too_long');
        }
        const url = URL.parse(input, base);
        if (url === null) {
            throw new UrlError();
        }
        return new Url(url);
    }

    /** The URL's text, its login among it: the standard's `href`. */
    exposeHref(): string {
        return this.#url.href;
    }

    /** The scheme, in lower case, without its `:`. */
    scheme(): string {
        return this.#url.protocol.slice(0, -1);
    }

    /** Whether the scheme is special. */
    isSpecial(): boolean {
        return isSpecial(this.scheme());
    }

    /** What follows the scheme's `:`, where the platform's API leaves out what is absent. */
    #rest(): string {
        return this.#url.href.slice(this.#url.protocol.length);
    }

    /** Whether the URL has a host, which `//` after its scheme says. */
    #hasHost(): boolean {
        return this.#rest().startsWith('//');
    }

    /** The username and password, where the URL holds either. */
    userinfo(): Userinfo | undefined {
        const { username, password } = this.#url;
        if (username === '' && password === '') {
            return undefined;
        }
        return new Userinfo(username, password === '' ? undefined : password);
    }

    /** The host, where the URL has one. */
    host(): Host | undefined {
        if (!this.#hasHost()) {
            return undefined;
        }
        const text = this.#url.hostname;
        if (text === '') {
            return { kind: 'empty', text };
        }
        if (text.startsWith('[')) {
            return { kind: 'ipv6', text };
        }
        if (!this.isSpecial()) {
            return { kind: 'opaque', text };
        }
        return { kind: IPV4.test(text) ? 'ipv4' : 'domain', text };
    }

    /** The host as the URL writes it, an IPv6 address in brackets: the standard's `hostname`. */
    hostStr(): string | undefined {
        return this.host()?.text;
    }

    /** The port, where the URL names one other than its scheme's default. */
    port(): number | undefined {
        return this.#url.port === '' ? undefined : Number(this.#url.port);
    }

    /** The port, or the default port of a special scheme where it names none. */
    portOrKnownDefault(): number | undefined {
        return this.port() ?? defaultPort(this.scheme());
    }

    /** The path, as the URL writes it: the standard's `pathname`. */
    path(): string {
        return this.#url.pathname;
    }

    /** Whether the path is opaque, as that of `mailto:x` is: no host, and no `/` to start it. */
    hasOpaquePath(): boolean {
        return !this.#hasHost() && !this.#rest().startsWith('/');
    }

    /** The path's segments, parted by `/`, where the path is not opaque. */
    pathSegments(): string[] | undefined {
        if (this.hasOpaquePath()) {
            return undefined;
        }
        // A path that is not opaque is empty or starts with its `/`.
        return this.path().slice(1).split('/');
    }

    /** The query, without its `?`, where the URL has one: an empty one too, as `a?` has. */
    query(): string | undefined {
        const { search, href } = this.#url;
        if (search !== '') {
            return search.slice(1);
        }
        // A `?` ends the text before the fragment only where it opens an empty query: a path
        // writes its own escaped, and no host or login holds one.
        const fragment = this.fragment();
        const end = fragment === undefined ? href.length : href.length - fragment.length - 1;
        return href.slice(0, end).endsWith('?') ? '' : undefined;
    }

    /** The fragment, without its `#`, where the URL has one: an empty one too, as `a#` has. */
    fragment(): string | undefined {
        const { hash, href } = this.#url;
        if (hash !== '') {
            return hash.slice(1);
        }
        return href.endsWith('#') ? '' : undefined;
    }

    /** The URL's origin as HTML serializes it, `null` where it is opaque. */
    origin(): string {
        return this.#url.origin;
    }

    /** The URL's text with every place a credential may stand in written as `[REDACTED]`. */
    redacted(): string {
        return withoutCredentials(this.#url.href);
    }

    toString(): string {
        return this.redacted();
    }

    toJSON(): string {
        return this.redacted();
    }
}

inspectedAsRedacted(Url);
