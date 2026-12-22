/** What a URL's host is, as the crate's `Host` tells them apart. */
export type HostKind = 'domain' | 'ipv4' | 'ipv6' | 'opaque' | 'empty';
/** A URL's host: what it is, and its text as the URL writes it, an IPv6 address in brackets. */
export interface Host {
    readonly kind: HostKind;
    readonly text: string;
}
/** Why a text is no URL. The platform says no more than that, so neither does this. */
export declare class UrlError extends Error {
    readonly name = "UrlError";
    /** The kind of refusal: the platform tells no two apart. */
    readonly kind = "invalid";
    constructor();
}
/** Whether `scheme` is special: `ftp`, `file`, `http`, `https`, `ws` or `wss`. */
export declare function isSpecial(scheme: string): boolean;
/** The default port of `scheme`, where it is special and has one. */
export declare function defaultPort(scheme: string): number | undefined;
/** A URL's username and password, which nothing but a method named `expose…` shows. */
export declare class Userinfo {
    #private;
    constructor(name: string, word: string | undefined);
    /** The username, percent-encoded as the URL writes it. */
    exposeUsername(): string;
    /** The password, percent-encoded as the URL writes it, where there is one. */
    exposePassword(): string | undefined;
    /** Whether it holds a password. */
    hasPassword(): boolean;
    /** What it is shown as anywhere: `[REDACTED]`. */
    redacted(): string;
    toString(): string;
    toJSON(): string;
}
/**
 * A URL, read as the URL Standard reads one, as the crate reads it: by the platform's `URL`.
 *
 * Its login is shown by nothing but a method whose name starts with `expose`: its string, its JSON
 * and what Node's inspector prints write the URL with its username and password as `[REDACTED]`.
 */
export declare class Url {
    #private;
    private constructor();
    /**
     * The URL `input` writes, on its own.
     *
     * @throws {UrlError} When `input` is no URL.
     */
    static parse(input: string): Url;
    /**
     * The URL `input` writes, resolved against this one, as a browser resolves a link against the
     * page it is on.
     *
     * @throws {UrlError} When `input` is no URL, even against this one.
     */
    join(input: string): Url;
    /** The URL's text, its login among it: the standard's `href`. */
    exposeHref(): string;
    /** The scheme, in lower case, without its `:`. */
    scheme(): string;
    /** Whether the scheme is special. */
    isSpecial(): boolean;
    /** The username and password, where the URL holds either. */
    userinfo(): Userinfo | undefined;
    /** The host, where the URL has one. */
    host(): Host | undefined;
    /** The host as the URL writes it, an IPv6 address in brackets: the standard's `hostname`. */
    hostStr(): string | undefined;
    /** The port, where the URL names one other than its scheme's default. */
    port(): number | undefined;
    /** The port, or the default port of a special scheme where it names none. */
    portOrKnownDefault(): number | undefined;
    /** The path, as the URL writes it: the standard's `pathname`. */
    path(): string;
    /** Whether the path is opaque, as that of `mailto:x` is: no host, and no `/` to start it. */
    hasOpaquePath(): boolean;
    /** The path's segments, parted by `/`, where the path is not opaque. */
    pathSegments(): string[] | undefined;
    /** The query, without its `?`, where the URL has one: an empty one too, as `a?` has. */
    query(): string | undefined;
    /** The fragment, without its `#`, where the URL has one: an empty one too, as `a#` has. */
    fragment(): string | undefined;
    /** The URL's origin as HTML serializes it, `null` where it is opaque. */
    origin(): string;
    /** The URL's text with its login, where it has one, written as `[REDACTED]`. */
    redacted(): string;
    toString(): string;
    toJSON(): string;
}
