// A cookie jar, as the Rust crate's `jar` module keeps one: the cookies responses set, kept within
// bounds and offered back to the requests they belong to.
//
// RFC 6265 scopes a cookie to a host and leaves its port out, so a store that follows it hands a
// session one service set to every other service on the same address. So a jar keeps cookies by
// origin unless asked otherwise: each held to the scheme, host and port that set it. `host` keeps
// them as the RFC does. Either way a cookie is checked as RFC 6265bis checks one before it is kept,
// and in origin scope a `Domain` widens nothing. A cookie lives as its `Max-Age`, or else its
// `Expires`, says, read on a clock and never past 400 days. Every value is a secret, and nothing
// the jar says shows a name or a value.
//
// Which names are public suffixes is the Public Suffix List's to say. A jar knows only that a name
// of one label is one until it is handed the list's rules (`publicSuffixes`), such as those of the
// list the entry `./psl` carries (`publicSuffixList`). In host scope, without them, a `Domain` of
// `co.uk` set from `evil.co.uk` is kept and sent to every site under `co.uk`; a client that keeps
// cookies by host takes the list.

import { LATEST_TIMESTAMP_MILLIS, lower, thrownAs, utf8 } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { agreed, originOf } from './base.ts';
import { MOST_COOKIE_BYTES, MOST_MAX_AGE, type SetCookie, controlled } from './cookie.ts';
import { numeric } from './host.ts';
import { split } from './reference.ts';
import { type HttpResponse, cookiesSetBy } from './response.ts';
import { Suffixes } from './suffixes.ts';

/** Which requests a cookie is sent with: those to its origin alone, or those RFC 6265 sends it with. */
export type Scope = 'origin' | 'host';

/** Why a jar did not keep a cookie, by its name in every language. */
export type JarKind =
    | 'url'
    | 'character'
    | 'too_long'
    | 'domain'
    | 'public_suffix'
    | 'secure'
    | 'overwrite'
    | 'same_site'
    | 'prefix';

const SAYS: Readonly<Record<JarKind, string>> = {
    url: 'a cookie is kept for an `http` or `https` URL with a host',
    character: 'a cookie holds no control character',
    too_long: "a cookie's name and value are 4096 bytes at most together",
    domain: "a cookie's domain is one the host that set it is within",
    public_suffix: "a cookie's domain is no public suffix",
    secure: 'a secure cookie is set over `https`',
    overwrite: 'plain `http` sets no cookie beside a secure one of its name',
    same_site: 'a cookie sent from every site is secure',
    prefix: 'a `__Secure-` cookie is secure, and a `__Host-` one secure, with no domain and the path `/`',
};

/**
 * Refuses a cookie whose `path` holds a control character, or whose `name` and `value` are longer
 * than {@link MOST_COOKIE_BYTES}. A cookie holds no control character as it is read or made, so
 * only the path the URL gives one without a `Path` can.
 */
function checkedText(name: string, value: string, path: string): void {
    if (controlled(path)) {
        throw new JarError('character');
    }
    if (utf8(name).length + utf8(value).length > MOST_COOKIE_BYTES) {
        throw new JarError('too_long');
    }
}

/**
 * Whether a cookie's `lowered` name holds to its prefix: `__Secure-` asks it to be `secure`, and
 * `__Host-` that it is set `asHost`, secure, for no domain and for `/`.
 */
function prefixHolds(lowered: string, secure: boolean, asHost: boolean): boolean {
    if (lowered.startsWith('__secure-')) {
        return secure;
    }
    return asHost || !lowered.startsWith('__host-');
}

/** Why a jar did not keep a cookie. It holds the kind alone: a cookie's value is a session. */
export class JarError extends Error {
    override readonly name = 'JarError';
    /** The kind's name, the same in every language. */
    readonly kind: JarKind;

    /** @internal */
    constructor(kind: JarKind) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/** How many cookies one origin, or one domain by host, holds unless the caller says otherwise. */
export const JAR_PER_KEY = 50;
/** How many cookies a jar holds in all unless the caller says otherwise. */
export const JAR_TOTAL = 3000;

/** One cookie held, its times in milliseconds since 1970. */
interface Kept {
    readonly key: string;
    readonly name: string;
    readonly value: ReturnType<SetCookie['value']>;
    readonly domain: string;
    readonly hostOnly: boolean;
    readonly path: string;
    readonly secure: boolean;
    readonly expires: number | undefined;
    readonly created: number;
    used: number;
}

/**
 * What a cookie is held under: what its limit is counted by, its domain, and whether it goes to that
 * domain alone.
 */
interface HeldUnder {
    readonly key: string;
    readonly domain: string;
    readonly hostOnly: boolean;
}

/**
 * Whether `kept` is the cookie of `name` held under `key`, `hostOnly` and `path`: one a cookie set
 * the same way takes the place of. The key is the domain by host and the origin, which names the
 * host, by origin: one of the same key is of the same domain.
 */
function isSame(kept: Kept, key: string, name: string, hostOnly: boolean, path: string): boolean {
    return (
        kept.key === key && kept.name === name && kept.hostOnly === hostOnly && kept.path === path
    );
}

/** Where a request goes, as a cookie is matched against it. */
interface Place {
    readonly origin: string;
    readonly host: string;
    readonly path: string;
    readonly secure: boolean;
}

/**
 * The cookies responses set, kept for the requests they belong to: by origin unless
 * {@link Jar.scope} says by host. It holds at most {@link JAR_PER_KEY} cookies for one origin, or
 * one domain by host, and {@link JAR_TOTAL} in all, RFC 6265's minimums; past either, the expired
 * go first and then the one sent or set longest ago.
 *
 * What it holds is in fields of its own, which no inspection and no JSON reaches.
 */
export class Jar {
    readonly #clock: Clock;
    #scope: Scope = 'origin';
    #perKey = JAR_PER_KEY;
    #total = JAR_TOTAL;
    readonly #suffixes = new Suffixes();
    #cookies: Kept[] = [];
    /** Counts each cookie set and each header written, which orders what happens to them. */
    #tick = 0;

    /** An empty jar that keeps cookies by origin and reads the time from `clock`. */
    constructor(clock: Clock) {
        this.#clock = clock;
    }

    /** The same, keeping cookies as `scope` says. */
    scope(scope: Scope): this {
        this.#scope = scope;
        return this;
    }

    /**
     * The same, holding at most `perKey` cookies for one origin, or one domain by host, and `total` in
     * all; a `RangeError` unless both are whole numbers above 0, as the Rust crate's are.
     */
    limits(perKey: number, total: number): this {
        if (![perKey, total].every((most) => Number.isSafeInteger(most) && most > 0)) {
            throw new RangeError('a jar holds a whole number of cookies above 0');
        }
        this.#perKey = perKey;
        this.#total = total;
        return this;
    }

    /**
     * The same, refusing a `Domain` that `rules` make a public suffix, such as `co.uk`, unless it is
     * the host itself, beside a domain of one label, which always is one. The rules are added to
     * those it holds.
     *
     * Each is a line of the Public Suffix List as its own file writes it: a name, a `*.` wildcard of
     * every name of one label under one, or a `!` exception to a wildcard, read up to the first
     * white space, with comments (`//`) and blank lines skipped and a name in Unicode matched by its
     * A-label. `publicSuffixList()` of the entry `./psl` is the list
     * itself.
     */
    publicSuffixes(rules: Iterable<string>): this {
        for (const rule of rules) {
            this.#suffixes.add(rule);
        }
        return this;
    }

    /** How it keeps cookies. */
    keptBy(): Scope {
        return this.#scope;
    }

    /**
     * Every cookie `response` sets kept for `url`, the URL the request it answered was sent to; each
     * refused, with why, in the order they were sent.
     */
    store(url: string, response: HttpResponse): JarError[] {
        return cookiesSetBy(response).flatMap((cookie) => {
            try {
                this.set(url, cookie);
                return [];
            } catch (error) {
                return [thrownAs(error, JarError)];
            }
        });
    }

    /**
     * `cookie` kept, as the answer to a request sent to `url` set it, in the place of one of the same
     * name, domain and path, keeping when that one was made; one that has expired takes the one it
     * names away. A `JarError` where RFC 6265bis would not keep it, and nothing held changes then.
     */
    set(url: string, cookie: SetCookie): void {
        const place = placeOf(url);
        if (place === undefined) {
            throw new JarError('url');
        }
        const now = this.#clock.now().getTime();
        const name = cookie.name();
        const value = cookie.value().expose();
        const path = cookie.pathNamed() ?? defaultPath(place.path);
        const named = cookie.domainNamed();
        checkedText(name, value, path);
        const { key, domain, hostOnly } = this.#heldUnder(place, named);
        const byHost = this.#scope === 'host';
        const secure = cookie.isSecure();
        if (secure && !place.secure) {
            throw new JarError('secure');
        }
        this.#prune(now);
        // A secure cookie set over plain `http` was refused above.
        const shadows =
            byHost &&
            !place.secure &&
            this.#cookies.some(
                (old) =>
                    old.secure &&
                    old.name === name &&
                    (domainsMatch(old.domain, domain) || domainsMatch(domain, old.domain)) &&
                    pathsMatch(path, old.path),
            );
        if (shadows) {
            throw new JarError('overwrite');
        }
        if (cookie.sameSiteNamed() === 'None' && !secure) {
            throw new JarError('same_site');
        }
        const asHost = secure && named === undefined && cookie.pathNamed() === '/';
        if (!prefixHolds(lower(name), secure, asHost)) {
            throw new JarError('prefix');
        }
        const expires = expiry(cookie, now);
        const same = this.#cookies.find((old) => isSame(old, key, name, hostOnly, path));
        const tick = ++this.#tick;
        const created = same?.created ?? tick;
        this.#cookies = this.#cookies.filter((kept) => kept !== same);
        if (expires !== undefined && expires <= now) {
            return;
        }
        this.#cookies.push({
            key,
            name,
            value: cookie.value(),
            domain,
            hostOnly,
            path,
            secure,
            expires,
            created,
            used: tick,
        });
        this.#bounded(key);
    }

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
    letGo(url: string, cookie: SetCookie): void {
        const place = placeOf(url);
        if (place === undefined) {
            return;
        }
        let held: HeldUnder;
        try {
            held = this.#heldUnder(place, cookie.domainNamed());
        } catch {
            return;
        }
        const { key, hostOnly } = held;
        const path = cookie.pathNamed() ?? defaultPath(place.path);
        const name = cookie.name();
        this.#cookies = this.#cookies.filter((old) => !isSame(old, key, name, hostOnly, path));
    }

    /**
     * What a cookie set from `place` with the domain `named`, where it names one, is held under:
     * what its limit is counted by, its domain, and whether it goes to that domain alone. A
     * `JarError` of the kind `public_suffix` or `domain` where the domain is not one the host may
     * set a cookie for.
     */
    #heldUnder(place: Place, named: string | undefined): HeldUnder {
        const widened = this.#widened(place.host, named);
        // In origin scope a cookie is held to the origin that set it.
        const byHost = this.#scope === 'host';
        const wide = byHost ? widened : undefined;
        const domain = wide ?? place.host;
        return { key: byHost ? domain : place.origin, domain, hostOnly: wide === undefined };
    }

    /**
     * The domain `named` widens a cookie set by `host` to, past the host alone: nothing for a cookie
     * that names none, or names a public suffix that is the host itself.
     */
    #widened(host: string, named: string | undefined): string | undefined {
        if (named === undefined) {
            return undefined;
        }
        if (this.#public(named)) {
            if (named !== host) {
                throw new JarError('public_suffix');
            }
            return undefined;
        }
        if (!domainsMatch(host, named)) {
            throw new JarError('domain');
        }
        return named;
    }

    /** Drops the cookies set or sent longest ago past what `key` and the jar may hold. */
    #bounded(key: string): void {
        while (this.#cookies.filter((kept) => kept.key === key).length > this.#perKey) {
            this.#dropOldest((kept) => kept.key === key);
        }
        while (this.#cookies.length > this.#total) {
            this.#dropOldest(() => true);
        }
    }

    /**
     * The `Cookie` header a request to `url` carries: every cookie held for it, those of the longest
     * path first and of a path as long the one made first first, each value held as a secret.
     * Nothing where it holds none, or `url` is no `http` or `https` URL with a host. A client's every
     * request is its own, so `SameSite` and `HttpOnly` hold nothing back.
     */
    header(url: string): SecretText | undefined {
        const place = placeOf(url);
        if (place === undefined) {
            return undefined;
        }
        this.#prune(this.#clock.now().getTime());
        const tick = ++this.#tick;
        const sent = this.#cookies
            .filter((kept) => this.#goes(kept, place))
            .sort(
                (one, other) =>
                    utf8(other.path).length - utf8(one.path).length || one.created - other.created,
            );
        if (sent.length === 0) {
            return undefined;
        }
        return sent.reduce((header, kept, at) => {
            kept.used = tick;
            return header.and(`${at === 0 ? '' : '; '}${kept.name}=`).andSecret(kept.value);
        }, SecretText.empty());
    }

    /** How many cookies it holds that have not expired. */
    len(): number {
        this.#prune(this.#clock.now().getTime());
        return this.#cookies.length;
    }

    /** Whether it holds no cookie that has not expired. */
    isEmpty(): boolean {
        return this.len() === 0;
    }

    /** Every cookie let go, as at the end of a session. */
    clear(): void {
        this.#cookies = [];
    }

    /** Whether `domain` is a public suffix: one label, or one the rules it holds make one. */
    #public(domain: string): boolean {
        return this.#suffixes.isPublic(domain);
    }

    /** Whether `kept` goes with a request to `place`. */
    #goes(kept: Kept, place: Place): boolean {
        return (
            this.#reaches(kept, place) &&
            pathsMatch(place.path, kept.path) &&
            (place.secure || !kept.secure)
        );
    }

    /** Whether `kept` is for `place`'s host, or in origin scope its origin. */
    #reaches(kept: Kept, place: Place): boolean {
        if (this.#scope === 'origin') {
            return kept.key === place.origin;
        }
        return kept.hostOnly ? kept.domain === place.host : domainsMatch(place.host, kept.domain);
    }

    /** Every cookie that has expired by `now` let go. */
    #prune(now: number): void {
        this.#cookies = this.#cookies.filter(
            (kept) => kept.expires === undefined || kept.expires > now,
        );
    }

    /** The cookie used longest ago of those `among` takes, and of two used at once the one made first, let go. */
    #dropOldest(among: (kept: Kept) => boolean): void {
        const [oldest] = this.#cookies
            .filter(among)
            .sort((one, other) => one.used - other.used || one.created - other.created);
        this.#cookies = this.#cookies.filter((kept) => kept !== oldest);
    }
}

/** The place of `url`, where it is an `http` or `https` URL with a host that every reader finds. */
function placeOf(url: string): Place | undefined {
    const origin = originOf(url);
    const found = agreed(url);
    const { path } = split(url);
    return origin === undefined || found === undefined
        ? undefined
        : {
              origin,
              host: lower(found[1]),
              path: path === '' ? '/' : path,
              secure: found[0] === 'https',
          };
}

/**
 * When `cookie`, set at `now`, expires: its `Max-Age` from now, or else its `Expires`, held to 400
 * days, as a cookie written with a longer `Max-Age` is too.
 */
function expiry(cookie: SetCookie, now: number): number | undefined {
    const after = (seconds: number): number =>
        Math.min(now + seconds * 1000, LATEST_TIMESTAMP_MILLIS);
    const maxAge = cookie.maxAgeSeconds();
    const expires = cookie.expiresAt();
    if (maxAge !== undefined) {
        return after(Math.min(maxAge, MOST_MAX_AGE));
    }
    return expires === undefined ? undefined : Math.min(expires * 1000, after(MOST_MAX_AGE));
}

/** The path a cookie without a `Path` goes below: the request's up to its last `/`, or `/`. */
function defaultPath(path: string): string {
    const at = path.lastIndexOf('/');
    return at <= 0 ? '/' : path.slice(0, at);
}

/** Whether a request's `path` is `below` or below it, the rest beginning after a `/`. */
function pathsMatch(path: string, below: string): boolean {
    if (!path.startsWith(below)) {
        return false;
    }
    const rest = path.slice(below.length);
    return rest === '' || below.endsWith('/') || rest.startsWith('/');
}

/** Whether `host` is `domain` or a host under it: an address is under nothing but itself. */
function domainsMatch(host: string, domain: string): boolean {
    return host === domain || (!isAddress(host) && host.endsWith(`.${domain}`));
}

/** Whether `host` is an address: bracketed IPv6, or a last label a URL parser reads as a number. */
function isAddress(host: string): boolean {
    const bare = host.endsWith('.') ? host.slice(0, -1) : host;
    return host.startsWith('[') || numeric(bare.slice(bare.lastIndexOf('.') + 1));
}
