import { SecretText } from '../../secret/src/index.ts';
/**
 * Where plain `http` may be sent: nowhere, to this machine's own loopback address alone
 * (`localhost`, `127.0.0.1` or `[::1]`), or to any host, as the caller allowed.
 */
export type Plain = 'refused' | 'loopback' | 'allowed';
/** What is wrong with a text that is no base, by its name in every language. */
export type BaseFault = 'character' | 'scheme' | 'plain' | 'login' | 'host' | 'query' | 'fragment';
/**
 * Why a text is no base. It holds the fault and never the text: a text that is no base may hold a
 * login, and a login is a credential.
 */
export declare class BaseError extends Error {
    readonly name = "BaseError";
    /** The fault's name, the same in every language. */
    readonly kind: BaseFault;
    /** @internal */
    constructor(kind: BaseFault);
}
/**
 * A URL a credential may be sent below: `https`, or `http` where the caller allows it, with a
 * host, and with no login and no fragment. It is kept as written; {@link Base.origin} is the form
 * it is compared in.
 */
export declare class Base {
    #private;
    private constructor();
    /**
     * `text` as a base: a root other URLs are below, with no query.
     *
     * @throws {BaseError} where it is no base, as its fault says
     */
    static new(text: string, plain?: Plain): Base;
    /**
     * `text` as an endpoint: a URL that is itself asked, which may have a query, kept as
     * parameters are added to it.
     *
     * @throws {BaseError} where it is no endpoint: as {@link Base.new} refuses, but for a query
     */
    static endpoint(text: string, plain?: Plain): Base;
    /** The URL, as it was written. */
    asStr(): string;
    /** The URL, as it was written: {@link Base.asStr}. */
    toString(): string;
    /** Whether it is plain `http`. */
    isPlain(): boolean;
    /** Its path, as it was written: empty where it has none. */
    path(): string;
    /** Its query, as it was written, where it has one. */
    query(): string | undefined;
    /** Whether it is an origin alone: a path of at most `/`, and no query. */
    isOrigin(): boolean;
    /** Its origin, in the form origins are compared in, as {@link originOf} writes it. */
    origin(): string;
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
    holds(url: string): boolean;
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
export declare function hasLogin(url: string): boolean;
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
export declare function withoutLogin(url: string): string | undefined;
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
export declare function originOf(url: string): string | undefined;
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
export declare function graphqlEndpoint(base: string, version: string): string;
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
export declare function led(url: string, name: string): SecretText;
/**
 * What the secret part of a URL a service led to is named where the caller has no word of its own
 * for it, as {@link led} takes a name.
 */
export declare const LED = "a URL the service led to";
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
export declare function agreed(url: string): readonly [scheme: string, host: string, port: number | undefined] | undefined;
/** Why an authority's host and port cannot be read, by its name in every language. */
export type AuthorityFault = 'host' | 'port';
/**
 * Why an authority's host and port cannot be read, as {@link hostAndPort} reads them. It says which
 * part is wrong and never what it holds: an authority may have been taken from a URL that carries a
 * credential.
 */
export declare class AuthorityError extends Error {
    readonly name = "AuthorityError";
    /** The fault's name, the same in every language. */
    readonly kind: AuthorityFault;
    /** @internal */
    constructor(kind: AuthorityFault);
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
export declare function hostAndPort(authority: string): readonly [host: string, port: number | undefined];
