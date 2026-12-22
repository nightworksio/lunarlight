import { Secret, SecretText } from '../../secret/src/index.ts';
/** The most bytes of one `Set-Cookie` that are read, as RFC 6265 asks a user agent to hold. */
export declare const MOST_COOKIE_BYTES = 4096;
/** The most bytes of a `Cookie` header that are read. */
export declare const MOST_COOKIE_HEADER_BYTES: number;
/** The longest a cookie lives, in seconds: 400 days, at which RFC 6265bis caps a `Max-Age`. */
export declare const MOST_MAX_AGE: number;
/** Where a cookie may be sent from another site, as its `SameSite` writes it. */
export type SameSite = 'Strict' | 'Lax' | 'None';
/** What a cookie or a `Cookie` header could not be written with, by its name in every language. */
export type CookieKind = 'name' | 'value' | 'attribute';
/** Why a cookie could not be written. It holds the kind alone: a cookie's value is a session. */
export declare class CookieError extends Error {
    readonly name = "CookieError";
    /** The kind's name, the same in every language. */
    readonly kind: CookieKind;
    /** @internal */
    constructor(kind: CookieKind);
}
/**
 * One cookie a service sets, or a server is to set: a name, a value held as a secret, and the
 * attributes that say where it goes and how long it lives.
 */
export declare class SetCookie {
    #private;
    private constructor();
    /**
     * The cookie `name` of `value`, with no attribute, for a server to set. A `CookieError` where
     * the name is no token, or the value holds a control, a space, `"`, `,`, `;`, `\` or a character
     * past ASCII.
     */
    static new(name: string, value: Secret): SetCookie;
    /**
     * One `Set-Cookie` value read as a user agent reads it (RFC 6265, section 5.2); nothing where it
     * is longer than {@link MOST_COOKIE_BYTES}, or has no `=` or an empty name before its first `;`.
     * An attribute that cannot be read is read past, and the last that can holds, but a `Path` that
     * does not start with `/` and a `SameSite` that is none of the three are the default, read as
     * none in the place of the one before; a `Max-Age` is 0 for none or less and at most
     * {@link MOST_MAX_AGE}.
     */
    static parse(text: string): SetCookie | undefined;
    /**
     * The cookie, expiring at `at`, in whole seconds since 1970; a `RangeError` where it is no moment
     * the Rust crate holds, from {@link EARLIEST_TIMESTAMP} to {@link LATEST_TIMESTAMP}.
     */
    expires(at: number): SetCookie;
    /**
     * The cookie, living `seconds` from when it is set: 0 takes it away, as less does. A `RangeError`
     * where it is no whole number of seconds or more than 32 bits hold, as the Rust crate holds one.
     */
    maxAge(seconds: number): SetCookie;
    /**
     * The cookie, sent to `domain` and the hosts under it, kept without a `.` before it as
     * {@link SetCookie.parse} keeps one; a `CookieError` where it would not read back.
     */
    domain(domain: string): SetCookie;
    /** The cookie, sent below `path`; a `CookieError` where it does not start with `/` or holds a `;` or a control. */
    path(path: string): SetCookie;
    /** The cookie, sent over a secure connection alone. */
    secure(): SetCookie;
    /** The cookie, kept from a page's scripts. */
    httpOnly(): SetCookie;
    /** The cookie, sent from another site as `sameSite` says. */
    sameSite(sameSite: SameSite): SetCookie;
    /** Its name, as written. */
    name(): string;
    /** Its value, as written. */
    value(): Secret;
    /** When it expires, in seconds since 1970, where its `Expires` says. */
    expiresAt(): number | undefined;
    /** How many seconds it lives from when it is set, where its `Max-Age` says; 0 takes it away. */
    maxAgeSeconds(): number | undefined;
    /** The domain it is sent to, in lower case and without a `.` before it, where it names one. */
    domainNamed(): string | undefined;
    /** The path it is sent below, where its `Path` names one. */
    pathNamed(): string | undefined;
    /** Whether it is sent over a secure connection alone. */
    isSecure(): boolean;
    /** Whether it is kept from a page's scripts. */
    isHttpOnly(): boolean;
    /** Where it may be sent from another site, where its `SameSite` says. */
    sameSiteNamed(): SameSite | undefined;
    /** The cookie as a `Set-Cookie` writes it, its value held as a secret. */
    header(): SecretText;
}
/**
 * The cookies of a `Cookie` header, each a name and a value held as a secret, in the order written;
 * none where the header is longer than {@link MOST_COOKIE_HEADER_BYTES}. A pair without an `=` or
 * with an empty name is read past; a value keeps its quotes, and a name written twice is kept twice.
 */
export declare function cookiesOf(header: string): (readonly [string, Secret])[];
/**
 * A `Cookie` header carrying `pairs`, each a name and its value: `a=1; b=2`. A `CookieError` where a
 * name is no token or a value holds a character a cookie does not.
 */
export declare function cookieHeader(pairs: readonly (readonly [string, Secret])[]): SecretText;
