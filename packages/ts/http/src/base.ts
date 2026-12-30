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
//
// The text is split as RFC 3986 splits a URI, and sent by a client that reads it as the WHATWG URL
// standard does, as `fetch` and the `URL` class do. The two agree on most URLs and not on all: to
// WHATWG a `\` in an `http` or `https` URL is a `/`, so it ends the authority, and a tab or a
// newline anywhere is dropped. So `https://evil.example\@api.example/` has the host `api.example`
// to RFC 3986 and is sent to `evil.example`. A URL the two read differently where it matters is
// given no origin and is below no base: what is judged here is where the request goes.

import { lower, trimmed, trimmedEnd } from '@nightworksio/lunarlight-shared';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import * as messages from './messages.ts';
import { split } from './reference.ts';

/**
 * Where plain `http` may be sent: nowhere, to this machine's own loopback address alone
 * (`localhost`, `127.0.0.1` or `[::1]`), or to any host, as the caller allowed.
 */
export type Plain = 'refused' | 'loopback' | 'allowed';

/**
 * What is wrong with a text that is no base, by its name in every language.
 *
 * `host_not_ascii` is a host written past ASCII, as `bücher.example` is, which is not
 * percent-encoded: it is written in its ASCII form, here `xn--bcher-kva.example`. The Rust crate
 * `lunarlight-idna` writes that form, and so does the platform's own `URL`, in its `hostname`. It is
 * not written so for the caller, so that where a credential goes is what the caller wrote.
 */
export type BaseFault =
    'character' | 'host_not_ascii' | 'scheme' | 'plain' | 'login' | 'host' | 'query' | 'fragment';

/** What each fault says, as a sentence without its full stop. */
const SAID: Readonly<Record<BaseFault, () => Message>> = {
    character: messages.baseCharacter,
    host_not_ascii: messages.baseHostNotAscii,
    scheme: messages.baseScheme,
    plain: messages.basePlain,
    login: messages.baseLogin,
    host: messages.baseHost,
    query: messages.baseQuery,
    fragment: messages.baseFragment,
};

/** The hosts that are this machine's own, as a URL writes them. */
const LOOPBACK: ReadonlySet<string> = new Set(['localhost', '127.0.0.1', '[::1]']);

/** Printable ASCII but the `\`, which a WHATWG reader of an `http` or `https` URL reads as `/`. */
const READ_AS_WRITTEN = /^[\x21-\x5b\x5d-\x7e]*$/;

/**
 * The characters of a host written as a name that RFC 3986 leaves in the host and WHATWG's URL
 * standard reads otherwise: `%`, which it decodes, and `<`, `>`, `[`, `]`, `^` and `|`, for which it
 * refuses the URL. They are the code points it forbids in a domain, less those that end a host here
 * before they can be in one (`#`, `/`, `:`, `?`, `@`), the `\` that ends the authority to WHATWG
 * alone, and those that are not printable.
 */
const READ_OTHERWISE = /[%<>[\]^|]/;

/**
 * An address in brackets as every reader reads it: hexadecimal digits, `:` and `.` alone. A host in
 * brackets ends at its first `]`.
 */
const ADDRESS = /^\[[\da-fA-F:.]+\]/;

/** The port each scheme an origin is read for has as its own. */
const OWN_PORTS: ReadonlyMap<string, number> = new Map([
    ['https', 443],
    ['http', 80],
]);

/**
 * Why a text is no base. It holds the fault and never the text: a text that is no base may hold a
 * login, and a login is a credential.
 */
export class BaseError extends Error implements Says {
    override readonly name = 'BaseError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The fault's name, the same in every language. */
    readonly kind: BaseFault;

    /** @internal */
    constructor(kind: BaseFault) {
        const message = SAID[kind]();
        super(message.english);
        this.said = message.said;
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
            throw new BaseError(hostPastAscii(text) ? 'host_not_ascii' : 'character');
        }
        const parts = split(text);
        if (
            parts.authority === undefined ||
            (parts.scheme !== 'https' && parts.scheme !== 'http')
        ) {
            throw new BaseError('scheme');
        }
        if (hasLogin(text)) {
            throw new BaseError('login');
        }
        const found = agreed(text);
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
            (plain === 'loopback' && LOOPBACK.has(lower(found[1])));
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
     * Whether `url` is below it, where its credential may go: of the same origin, with no login,
     * with a path that is its path, its `/` at the end left out, and then a `/` and more.
     *
     * A URL with a login in it is below no base, as no base has one: a client sends the login on
     * as a credential of its own, beside the base's.
     *
     * The path is compared as it is written, so it is below only where a client sends that path:
     * one with a `\`, which a client reads as a `/`, a character that is not printable ASCII,
     * among them the tab and the newline a client drops, or a dot segment, which a client
     * resolves, is below no base. `/api/v4/../../admin` begins with `/api/v4/` and is sent as
     * `/admin`.
     */
    holds(url: string): boolean {
        const root = trimmedEnd(this.path(), '/');
        const { path } = split(url);
        return (
            originOf(url) === this.origin() &&
            !hasLogin(url) &&
            sentAsWritten(path) &&
            path.startsWith(root) &&
            path[root.length] === '/'
        );
    }
}

/** What comes before the first `:`, where a character past ASCII is in it. */
const PAST_ASCII = /^[^:]*[\u0080-\uffff]/;

/**
 * Whether `url` has a host with a character past ASCII in it: what is after the last `@` of its
 * authority, as RFC 3986 splits it, and before the first `:` there. A login, a port or a path past
 * ASCII is none.
 */
function hostPastAscii(url: string): boolean {
    const { authority } = split(url);
    return (
        authority !== undefined && PAST_ASCII.test(authority.slice(authority.lastIndexOf('@') + 1))
    );
}

/**
 * Whether a reader of `url` finds a login in it: a user, and perhaps a password, before an `@` in
 * its authority. A client sends a login on as a credential of its own, beside any it was given, so
 * a URL a service led to that carries one is followed by none, and a URL a credential may be sent
 * to has none.
 *
 * It is read as RFC 3986 splits it and as the WHATWG URL standard reads it, as a client does, and a
 * login either finds is one. The two differ: to WHATWG a `\` in an `http` or `https` URL ends the
 * authority, any run of `/` and `\` after the scheme opens it, so `https:u@h/` has the login `u`,
 * and a tab or a newline anywhere is dropped. A reference with no scheme is taken to be read
 * against an `http` or `https` URL, where `//` or `\\` opens an authority. An empty login, as in
 * `https://@h/`, is one all the same.
 */
export function hasLogin(url: string): boolean {
    return (
        split(url).authority?.includes('@') === true || webAuthority(url)?.includes('@') === true
    );
}

/**
 * `url` with its login left out, as {@link hasLogin} finds one, and as it is where it has none: a
 * URL that is read again, as a base links are read against, keeps no credential it was written
 * with.
 *
 * Nothing where a login cannot be left out so that every reader finds the one host after: where
 * the authority is not printable ASCII, holds a `\` or is not opened by `//` in both readings, so
 * RFC 3986 and WHATWG's URL standard would each end it elsewhere. Nothing else of the URL is
 * changed.
 */
export function withoutLogin(url: string): string | undefined {
    if (!hasLogin(url)) {
        return url;
    }
    const { scheme, authority } = split(url);
    if (authority === undefined || !/^[!-[\]-~]*$/.test(authority)) {
        return undefined;
    }
    // Where RFC 3986 finds no `@` in the authority, only a WHATWG reader finds the login, and
    // nothing is left out: the URL is refused below, as it holds the login still.
    const at = authority.lastIndexOf('@');
    // The authority follows the scheme and its `:`, where there is one, and the `//`.
    const opening = (scheme === undefined ? 0 : scheme.length + 1) + 2;
    const without =
        url.slice(0, opening) + authority.slice(at + 1) + url.slice(opening + authority.length);
    return hasLogin(without) ? undefined : without;
}

/**
 * The schemes the WHATWG URL standard calls special, but `file`, whose authority holds no login:
 * after one, any run of `/` and `\` opens the authority, and a `\` ends it as a `/` does.
 */
const SPECIAL: ReadonlySet<string> = new Set(['http', 'https', 'ws', 'wss', 'ftp']);

/** The C0 controls and the space, which a WHATWG reader drops at either end of a URL. */
const C0_AND_SPACE = String.fromCodePoint(...Array.from({ length: 0x21 }, (_, unit) => unit));

/**
 * The authority a WHATWG reader of `url` finds in it, where it finds one, with a reference that
 * names no scheme read against a special one.
 *
 * The reader drops the space and the controls at either end and every tab and newline before it
 * reads. A special scheme is followed by its authority after any run of `/` and `\`, none among
 * them, and the authority ends at a `/`, `\`, `?` or `#`; a reference with no scheme opens one with
 * two of `/` and `\`; any other scheme opens one with `//`, and ends it at a `/`, `?` or `#`.
 */
function webAuthority(url: string): string | undefined {
    // Trimmed a code unit at a time: a pattern anchored at the end would read a long run of them
    // again from each of its characters.
    const text = trimmed(url, C0_AND_SPACE).replace(/[\t\n\r]/g, '');
    const scheme = /^([A-Za-z][A-Za-z0-9+.-]*):/.exec(text)?.[1];
    const rest = scheme === undefined ? text : text.slice(scheme.length + 1);
    const special = scheme === undefined || SPECIAL.has(lower(scheme));
    let after: string;
    if (special) {
        after = rest.replace(/^[/\\]+/, '');
        if (scheme === undefined && rest.length - after.length < 2) {
            return undefined;
        }
    } else if (rest.startsWith('//')) {
        after = rest.slice(2);
    } else {
        return undefined;
    }
    const end = after.search(special ? /[/\\?#]/ : /[/?#]/);
    return end < 0 ? after : after.slice(0, end);
}

/**
 * The origin of `url`, its scheme, host and port as a browser compares them, where it is an
 * `http` or `https` URL with a host that every reader of it finds: the scheme and the host in
 * lower case, any login left out, and the port only where it is not the scheme's own, without the
 * zeros it began with.
 *
 * Nothing else is changed: a host is not decoded, mapped to its ASCII form or read as an address,
 * so two spellings of one address are two origins.
 *
 * A URL whose host a client could read as another has none: one with a `\`, a character that is
 * not printable ASCII before its path, a host written as a name with a `%`, `<`, `>`, `[`, `]`,
 * `^` or `|` in it, or an address in brackets with more than hexadecimal digits, `:` and `.`. So
 * `https://evil.example\@blobs.example/`, which a client sends to `evil.example`, is given no
 * origin rather than that of `blobs.example`. A login, kept apart from the host by its last `@`
 * in both readings, is left out.
 */
export function originOf(url: string): string | undefined {
    const found = agreed(url);
    if (found === undefined) {
        return undefined;
    }
    const [scheme, host, port] = found;
    const shownPort = port === undefined || port === OWN_PORTS.get(scheme) ? '' : `:${port}`;
    return `${scheme}://${lower(host)}${shownPort}`;
}

/**
 * The GraphQL endpoint beside the REST API at `base`: the base with the segment `version` its path
 * ends in taken off, where it ends in that segment, and `graphql` below what is left.
 *
 * A service that answers both kinds of request puts its GraphQL endpoint where its REST API's
 * version would be: a server whose REST API is at `https://git.example/api/v4` answers GraphQL at
 * `https://git.example/api/graphql`, and one whose REST API is the root of a host,
 * `https://api.example`, at `https://api.example/graphql`. The caller names the version its
 * service's REST API is under, as only it knows the service: a base whose path ends in another
 * segment keeps it.
 *
 * A `/` at the end of the path is read past, the version is compared as a path is, case and all,
 * and only in the path, so a host named as the version is no version; a query or a fragment, which
 * a base has none of, is left out. The rest is kept as written.
 */
export function graphqlEndpoint(base: string, version: string): string {
    // A text split holds one part at least.
    const [written] = base.split(/[?#]/u) as [string, ...string[]];
    // What RFC 3986 splits as the path is all of the text after its authority, as nothing follows
    // it here.
    const { path } = split(written);
    const before = written.slice(0, written.length - path.length);
    const kept = trimmedEnd(path, '/');
    const rest = kept.endsWith(version) ? kept.slice(0, kept.length - version.length) : undefined;
    const root = rest?.endsWith('/') === true ? rest.slice(0, -1) : kept;
    return `${before}${root}/graphql`;
}

/**
 * A URL a service led to, such as a redirect's or one it handed out: its origin shown, so that an
 * error says where it led, and the rest held as a secret, because a service signs the URLs it hands
 * out and a signature in a query is a credential. The secret is named `name`, so that a caller that
 * refuses a secret with no name to say what it is takes each page a listing follows as it takes the
 * first: {@link LED} where the caller has no word of its own for what led there.
 *
 * The origin is shown where `url` begins with it as {@link originOf} writes it, as a URL parser
 * writes a URL back. Anything else is held whole: a URL with a login in it, one written with an
 * upper-case scheme or host, and one that is not `http` or `https`.
 */
export function led(url: string, name: string): SecretText {
    return shown(url, (rest) => Secret.named(name, rest));
}

/**
 * `url`, a URL written from the secret `source`, shown as {@link led} shows one, with what is held
 * bound to the hosts `source` is bound to, as the Rust crate's `led_from` holds it.
 *
 * A URL that is itself a credential, as an incoming webhook's is, is held as one secret, and is
 * shown by its origin where a request is written from it. What is held of it stays bound as the
 * secret was, so a request to the URL is held to those hosts, and so is one to a URL made from it,
 * such as the same webhook with a path or a query added.
 */
export function ledFrom(source: Secret, url: string, name: string): SecretText {
    const { bound } = source;
    return shown(url, (rest) => {
        const held = Secret.named(name, rest);
        return bound === undefined ? held : held.boundTo(bound);
    });
}

/**
 * `url` shown by its origin, where it begins with it as {@link originOf} writes it, with the rest
 * as `held` holds it, or all of it held.
 */
function shown(url: string, held: (rest: string) => Secret): SecretText {
    const origin = originOf(url);
    return origin !== undefined && url.startsWith(origin)
        ? SecretText.of(origin).andSecret(held(url.slice(origin.length)))
        : SecretText.of(held(url));
}

/**
 * What the secret part of a URL a service led to is named where the caller has no word of its own
 * for it, as {@link led} takes a name.
 */
export const LED = 'a URL the service led to';

/**
 * The scheme in lower case, the host as written and the port of `url`, where it is an `http` or
 * `https` URL whose host every reader finds.
 *
 * It is split as RFC 3986 splits it, and the host is the one a WHATWG reader finds only where
 * nothing before the path is read differently by it. To WHATWG a `\` ends the authority as a `/`
 * does, so a login before it is a host; a tab or a newline is dropped, and a character that is
 * not printable ASCII is mapped or encoded; and a host written as a name is decoded, or refused for
 * a character no domain holds. So the authority is printable ASCII with no `\`, the host after
 * its last `@`, where both readers find it, holds none of {@link READ_OTHERWISE}, and an address in
 * brackets holds hexadecimal digits, `:` and `.` alone.
 *
 * A login is kept apart from the host by its last `@` in both readings, so it is allowed here; a
 * caller that must not send one, as a {@link Base} must not, refuses it on its own.
 */
export function agreed(
    url: string,
): readonly [scheme: string, host: string, port: number | undefined] | undefined {
    const { scheme: written, authority } = split(url);
    if (written === undefined || authority === undefined) {
        return undefined;
    }
    const scheme = lower(written);
    if (!OWN_PORTS.has(scheme) || !READ_AS_WRITTEN.test(authority)) {
        return undefined;
    }
    const found = authorityOf(authority.slice(authority.lastIndexOf('@') + 1));
    if (typeof found === 'string') {
        return undefined;
    }
    const [host, port] = found;
    const alike = host.startsWith('[') ? ADDRESS.test(host) : !READ_OTHERWISE.test(host);
    return alike ? [scheme, host, port] : undefined;
}

/**
 * Whether a client sends `path` as it is written: it holds only printable ASCII, no `\` and no dot
 * segment.
 *
 * A WHATWG reader of an `http` or `https` URL reads a `\` as a `/`, drops a tab or a newline, and
 * resolves a segment of `.` or `..`, each dot written as itself or as `%2e`; it encodes what else
 * is not printable ASCII, which changes no segment, and this rule refuses it all the same, as a base
 * refuses it.
 */
function sentAsWritten(path: string): boolean {
    return (
        READ_AS_WRITTEN.test(path) &&
        !path.split('/').some((segment) => {
            const dots = lower(segment).replaceAll('%2e', '.');
            return dots === '.' || dots === '..';
        })
    );
}

/** Why an authority's host and port cannot be read, by its name in every language. */
export type AuthorityFault = 'host' | 'port';

const AUTHORITY_SAYS: Readonly<Record<AuthorityFault, string>> = {
    host: 'has no host that can be read',
    port: 'has a port that is not a number up to 65535',
};

/**
 * Why an authority's host and port cannot be read, as {@link hostAndPort} reads them. It says which
 * part is wrong and never what it holds: an authority may have been taken from a URL that carries a
 * credential.
 */
export class AuthorityError extends Error {
    override readonly name = 'AuthorityError';
    /** The fault's name, the same in every language. */
    readonly kind: AuthorityFault;

    /** @internal */
    constructor(kind: AuthorityFault) {
        super(`the authority ${AUTHORITY_SAYS[kind]}`);
        this.kind = kind;
    }
}

/**
 * The host of `authority`, a URL's host and port, and the port where it names one: one reading of
 * an authority for every component that dials or matches a host, as the Rust crate reads it.
 *
 * The host is all before the first `:`, or an address in brackets, kept with its brackets, to the
 * first `]`, where a `:` or nothing follows. A port is decimal digits, any zeros before it among
 * them, and no more than 65535; an empty port, which the readers of a URL each read their own way,
 * is none. A login, a path and anything else of a URL are the caller's to take off first.
 *
 * @throws {AuthorityError} `host` where there is no host or the brackets of an address are not
 *   closed, and `port` where what follows the host is no `:` and a port
 */
export function hostAndPort(authority: string): readonly [host: string, port: number | undefined] {
    const found = authorityOf(authority);
    if (typeof found === 'string') {
        throw new AuthorityError(found);
    }
    return found;
}

/** The host of `authority` and its port, as {@link hostAndPort} reads them, or why they cannot be. */
function authorityOf(
    authority: string,
): readonly [host: string, port: number | undefined] | AuthorityFault {
    const parts = authority.startsWith('[') ? bracketed(authority) : named(authority);
    if (typeof parts === 'string') {
        return parts;
    }
    const [host, port] = parts;
    if (host === '' || host === '[]') {
        return 'host';
    }
    if (port === undefined) {
        return [host, undefined];
    }
    // A port is 16 bits. A long run of digits reads as a number past them, however long, as a
    // number is never read past its largest.
    const number = Number(port);
    return /^\d+$/.test(port) && number <= 65_535 ? [host, number] : 'port';
}

/** The host in brackets that opens `authority` and the port after it, or which of them is wrong. */
function bracketed(authority: string): readonly [string, string | undefined] | AuthorityFault {
    const end = authority.indexOf(']');
    if (end === -1) {
        return 'host';
    }
    const after = authority.slice(end + 1);
    if (after !== '' && !after.startsWith(':')) {
        return 'port';
    }
    return [authority.slice(0, end + 1), after === '' ? undefined : after.slice(1)];
}

/** The host named by `authority` and the port after its first `:`, where it has one. */
function named(authority: string): readonly [string, string | undefined] {
    const at = authority.indexOf(':');
    return at < 0 ? [authority, undefined] : [authority.slice(0, at), authority.slice(at + 1)];
}
