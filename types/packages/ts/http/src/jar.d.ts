import type { Clock } from '../../clock/src/index.ts';
import { SecretText } from '../../secret/src/index.ts';
import { type SetCookie } from './cookie.ts';
import { type HttpResponse } from './response.ts';
/** Which requests a cookie is sent with: those to its origin alone, or those RFC 6265 sends it with. */
export type Scope = 'origin' | 'host';
/** Why a jar did not keep a cookie, by its name in every language. */
export type JarKind = 'url' | 'character' | 'too_long' | 'domain' | 'public_suffix' | 'secure' | 'overwrite' | 'same_site' | 'prefix';
/** Why a jar did not keep a cookie. It holds the kind alone: a cookie's value is a session. */
export declare class JarError extends Error {
    readonly name = "JarError";
    /** The kind's name, the same in every language. */
    readonly kind: JarKind;
    /** @internal */
    constructor(kind: JarKind);
}
/** How many cookies one origin, or one domain by host, holds unless the caller says otherwise. */
export declare const JAR_PER_KEY = 50;
/** How many cookies a jar holds in all unless the caller says otherwise. */
export declare const JAR_TOTAL = 3000;
/**
 * The cookies responses set, kept for the requests they belong to: by origin unless
 * {@link Jar.scope} says by host. It holds at most {@link JAR_PER_KEY} cookies for one origin, or
 * one domain by host, and {@link JAR_TOTAL} in all, RFC 6265's minimums; past either, the expired
 * go first and then the one sent or set longest ago.
 *
 * What it holds is in fields of its own, which no inspection and no JSON reaches.
 */
export declare class Jar {
    #private;
    /** An empty jar that keeps cookies by origin and reads the time from `clock`. */
    constructor(clock: Clock);
    /** The same, keeping cookies as `scope` says. */
    scope(scope: Scope): this;
    /**
     * The same, holding at most `perKey` cookies for one origin, or one domain by host, and `total` in
     * all; a `RangeError` unless both are whole numbers above 0, as the Rust crate's are.
     */
    limits(perKey: number, total: number): this;
    /**
     * The same, refusing a `Domain` that is one of `suffixes`, such as `co.uk`, unless it is the host
     * itself, beside a domain of one label, which always is one.
     */
    publicSuffixes(suffixes: readonly string[]): this;
    /** How it keeps cookies. */
    keptBy(): Scope;
    /**
     * Every cookie `response` sets kept for `url`, the URL the request it answered was sent to; each
     * refused, with why, in the order they were sent.
     */
    store(url: string, response: HttpResponse): JarError[];
    /**
     * `cookie` kept, as the answer to a request sent to `url` set it, in the place of one of the same
     * name, domain and path, keeping when that one was made; one that has expired takes the one it
     * names away. A `JarError` where RFC 6265bis would not keep it, and nothing held changes then.
     */
    set(url: string, cookie: SetCookie): void;
    /**
     * The cookie of `cookie`'s name, domain and path that an answer to a request sent to `url` set,
     * let go, where the jar holds it: a session's id, which a session signed in to again lets go of.
     *
     * None of the rules `set` keeps a cookie by is asked, as a `Max-Age` of 0 would ask them: they
     * guard what is kept, and one would keep a plain cookie set over `http` beside a `Secure` one of
     * its name, which is a session's id all the same.
     *
     * @internal
     */
    letGo(url: string, cookie: SetCookie): void;
    /**
     * The `Cookie` header a request to `url` carries: every cookie held for it, those of the longest
     * path first and of a path as long the one made first first, each value held as a secret.
     * Nothing where it holds none, or `url` is no `http` or `https` URL with a host. A client's every
     * request is its own, so `SameSite` and `HttpOnly` hold nothing back.
     */
    header(url: string): SecretText | undefined;
    /** How many cookies it holds that have not expired. */
    len(): number;
    /** Whether it holds no cookie that has not expired. */
    isEmpty(): boolean;
    /** Every cookie let go, as at the end of a session. */
    clear(): void;
}
