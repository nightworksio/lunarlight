// Cookies, as RFC 6265 writes them and as the Rust crate's `cookie` module reads and writes them: a
// `Set-Cookie` a service answered with, read as a user agent reads one and written as a server
// writes one, and the `Cookie` a request carries. A value is held as a secret wherever it is held,
// and no error repeats a name or a value.

import { cut, holdsControl, longerThan, lower, trimmed } from '@nightworksio/lunarlight-shared';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { httpDate } from './date.ts';
import { isToken } from './field.ts';
import { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP } from './timestamp.ts';

/** The most bytes of one `Set-Cookie` that are read, as RFC 6265 asks a user agent to hold. */
export const MOST_COOKIE_BYTES = 4096;
/** The most bytes of a `Cookie` header that are read. */
export const MOST_COOKIE_HEADER_BYTES: number = 16 << 10;
/** The longest a cookie lives, in seconds: 400 days, at which RFC 6265bis caps a `Max-Age`. */
export const MOST_MAX_AGE: number = 400 * 24 * 60 * 60;

/** The most seconds a cookie's `Max-Age` is written with, as the Rust crate's 32 bits hold. */
const MOST_SECONDS = 4_294_967_295;

/** Where a cookie may be sent from another site, as its `SameSite` writes it. */
export type SameSite = 'Strict' | 'Lax' | 'None';

const SAME_SITE: readonly SameSite[] = ['Strict', 'Lax', 'None'];

/** What a cookie or a `Cookie` header could not be written with, by its name in every language. */
export type CookieKind = 'name' | 'value' | 'attribute';

const SAYS: Readonly<Record<CookieKind, string>> = {
    name: "a cookie's name is a token",
    value: 'a cookie\'s value is printable ASCII without a space, `"`, `,`, `;` or `\\`',
    attribute:
        "a cookie's domain is letters, digits, `-` and `.`, and its path starts with `/` and holds no `;` or control",
};

/** Why a cookie could not be written. It holds the kind alone: a cookie's value is a session. */
export class CookieError extends Error {
    override readonly name = 'CookieError';
    /** The kind's name, the same in every language. */
    readonly kind: CookieKind;

    /** @internal */
    constructor(kind: CookieKind) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/** What a cookie holds beside its name and its value. */
interface Attributes {
    readonly expires: number | undefined;
    readonly maxAge: number | undefined;
    readonly domain: string | undefined;
    readonly path: string | undefined;
    readonly secure: boolean;
    readonly httpOnly: boolean;
    readonly sameSite: SameSite | undefined;
}

const NONE: Attributes = {
    expires: undefined,
    maxAge: undefined,
    domain: undefined,
    path: undefined,
    secure: false,
    httpOnly: false,
    sameSite: undefined,
};

/**
 * One cookie a service sets, or a server is to set: a name, a value held as a secret, and the
 * attributes that say where it goes and how long it lives.
 */
export class SetCookie {
    readonly #name: string;
    readonly #value: Secret;
    readonly #attributes: Attributes;

    private constructor(name: string, value: Secret, attributes: Attributes) {
        this.#name = name;
        this.#value = value;
        this.#attributes = attributes;
    }

    /**
     * The cookie `name` of `value`, with no attribute, for a server to set. A `CookieError` where
     * the name is no token, or the value holds a control, a space, `"`, `,`, `;`, `\` or a character
     * past ASCII.
     */
    static new(name: string, value: Secret): SetCookie {
        check(name, value);
        return new SetCookie(name, value, NONE);
    }

    /**
     * One `Set-Cookie` value read as a user agent reads it (RFC 6265, section 5.2); nothing where it
     * is longer than {@link MOST_COOKIE_BYTES}, holds a control character that is no tab anywhere in
     * it (RFC 6265bis, section 5.6), or has no `=` or an empty name before its first `;`. A cookie
     * read is often set again, and a line feed held in one would end the header it is written to, so
     * {@link SetCookie.header} writes one line, whatever was read. It is nothing too where the
     * `Domain` that holds, the last one, still starts with a `.`, a space or a tab once its one `.`
     * is off: no host is within it, and written again it would read as another domain.
     * An attribute that cannot be read is read past, as an empty `Domain` is, and the last that can
     * holds, but a `Path` that does not start with `/`, a `SameSite` that is none of the three and a
     * `Domain` of a `.` alone are the default, read as none in the place of the one before; a
     * `Max-Age` is 0 for none or less and at most {@link MOST_MAX_AGE}.
     */
    static parse(text: string): SetCookie | undefined {
        if (longerThan(text, MOST_COOKIE_BYTES) || controlled(text)) {
            return undefined;
        }
        // A text split holds one part at least.
        const [pair, ...parts] = text.split(';') as [string, ...string[]];
        const named = cut(pair, '=');
        if (named === undefined || blankless(named[0]) === '') {
            return undefined;
        }
        let read: Attributes = NONE;
        for (const part of parts) {
            const [attribute, value] = cut(part, '=') ?? [part, ''];
            read = { ...read, ...attributeOf(lower(blankless(attribute)), blankless(value), read) };
        }
        // The last `Domain` is the one that holds, so it is judged here and not as each is read.
        if (read.domain !== undefined && !readsBack(read.domain)) {
            return undefined;
        }
        return new SetCookie(blankless(named[0]), Secret.of(blankless(named[1])), read);
    }

    /**
     * The cookie, expiring at `at`, in whole seconds since 1970; a `RangeError` where it is no moment
     * the Rust crate holds, from {@link EARLIEST_TIMESTAMP} to {@link LATEST_TIMESTAMP}.
     */
    expires(at: number): SetCookie {
        if (!Number.isInteger(at) || at < EARLIEST_TIMESTAMP || at > LATEST_TIMESTAMP) {
            throw new RangeError('a cookie expires at a whole second the Rust crate holds');
        }
        return this.#with({ expires: at });
    }

    /**
     * The cookie, living `seconds` from when it is set: 0 takes it away, as less does. A `RangeError`
     * where it is no whole number of seconds or more than 32 bits hold, as the Rust crate holds one.
     */
    maxAge(seconds: number): SetCookie {
        if (!Number.isInteger(seconds) || seconds > MOST_SECONDS) {
            throw new RangeError('a cookie lives a whole number of seconds that 32 bits hold');
        }
        return this.#with({ maxAge: Math.max(0, seconds) });
    }

    /**
     * The cookie, sent to `domain` and the hosts under it, kept without a `.` before it as
     * {@link SetCookie.parse} keeps one; a `CookieError` where it would not read back.
     */
    domain(domain: string): SetCookie {
        const held = named(domain);
        if (held === undefined || !readsBack(held) || !/^[A-Za-z0-9.-]+$/.test(held)) {
            throw new CookieError('attribute');
        }
        return this.#with({ domain: held });
    }

    /** The cookie, sent below `path`; a `CookieError` where it does not start with `/` or holds a `;` or a control. */
    path(path: string): SetCookie {
        if (!path.startsWith('/') || path.includes(';') || holdsControl(path)) {
            throw new CookieError('attribute');
        }
        return this.#with({ path });
    }

    /** The cookie, sent over a secure connection alone. */
    secure(): SetCookie {
        return this.#with({ secure: true });
    }

    /** The cookie, kept from a page's scripts. */
    httpOnly(): SetCookie {
        return this.#with({ httpOnly: true });
    }

    /** The cookie, sent from another site as `sameSite` says. */
    sameSite(sameSite: SameSite): SetCookie {
        return this.#with({ sameSite });
    }

    /** Its name, as written. */
    name(): string {
        return this.#name;
    }

    /** Its value, as written. */
    value(): Secret {
        return this.#value;
    }

    /** When it expires, in seconds since 1970, where its `Expires` says. */
    expiresAt(): number | undefined {
        return this.#attributes.expires;
    }

    /** How many seconds it lives from when it is set, where its `Max-Age` says; 0 takes it away. */
    maxAgeSeconds(): number | undefined {
        return this.#attributes.maxAge;
    }

    /** The domain it is sent to, in lower case, without a `.` before it and never empty, where it names one. */
    domainNamed(): string | undefined {
        return this.#attributes.domain;
    }

    /** The path it is sent below, where its `Path` names one. */
    pathNamed(): string | undefined {
        return this.#attributes.path;
    }

    /** Whether it is sent over a secure connection alone. */
    isSecure(): boolean {
        return this.#attributes.secure;
    }

    /** Whether it is kept from a page's scripts. */
    isHttpOnly(): boolean {
        return this.#attributes.httpOnly;
    }

    /** Where it may be sent from another site, where its `SameSite` says. */
    sameSiteNamed(): SameSite | undefined {
        return this.#attributes.sameSite;
    }

    /**
     * The cookie as a `Set-Cookie` writes it, its value held as a secret. It is one line and one
     * cookie: none read or made here holds a control character but a tab, or a `;` in its name,
     * value, domain or path.
     */
    header(): SecretText {
        const { expires, maxAge, domain, path, secure, httpOnly, sameSite } = this.#attributes;
        const attributes = [
            expires === undefined ? '' : `; Expires=${new Date(expires * 1000).toUTCString()}`,
            maxAge === undefined ? '' : `; Max-Age=${maxAge}`,
            domain === undefined ? '' : `; Domain=${domain}`,
            path === undefined ? '' : `; Path=${path}`,
            secure ? '; Secure' : '',
            httpOnly ? '; HttpOnly' : '',
            sameSite === undefined ? '' : `; SameSite=${sameSite}`,
        ].join('');
        return SecretText.of(`${this.#name}=`).andSecret(this.#value).and(attributes);
    }

    #with(changed: Partial<Attributes>): SetCookie {
        return new SetCookie(this.#name, this.#value, { ...this.#attributes, ...changed });
    }
}

/** Anything but a tab, printable ASCII and what is past ASCII: a control character. */
const CONTROL = /[^\t -~\u0080-\uffff]/;

/**
 * Whether `text` holds a control character no cookie is read or kept with (RFC 6265bis, section
 * 5.6): any but a tab, which a field value may hold.
 *
 * @internal
 */
export function controlled(text: string): boolean {
    return CONTROL.test(text);
}

/**
 * The cookies of a `Cookie` header, each a name and a value held as a secret, in the order written;
 * none where the header is longer than {@link MOST_COOKIE_HEADER_BYTES}. A pair without an `=` or
 * with an empty name is read past; a value keeps its quotes, and a name written twice is kept twice.
 */
export function cookiesOf(header: string): (readonly [string, Secret])[] {
    if (longerThan(header, MOST_COOKIE_HEADER_BYTES)) {
        return [];
    }
    return header.split(';').flatMap((pair) => {
        const named = cut(pair, '=');
        return named === undefined || blankless(named[0]) === ''
            ? []
            : [[blankless(named[0]), Secret.of(blankless(named[1]))] as const];
    });
}

/**
 * A `Cookie` header carrying `pairs`, each a name and its value: `a=1; b=2`. A `CookieError` where a
 * name is no token or a value holds a character a cookie does not.
 */
export function cookieHeader(pairs: readonly (readonly [string, Secret])[]): SecretText {
    return pairs.reduce((header, [name, value], at) => {
        check(name, value);
        return header.and(`${at === 0 ? '' : '; '}${name}=`).andSecret(value);
    }, SecretText.empty());
}

/** The attribute `attribute` of `value` read into what `read` holds, or nothing where it is read past. */
function attributeOf(attribute: string, value: string, read: Attributes): Partial<Attributes> {
    switch (attribute) {
        case 'expires':
            return { expires: httpDate(value) ?? read.expires };
        case 'max-age':
            return { maxAge: seconds(value) ?? read.maxAge };
        case 'domain':
            return value === '' ? {} : { domain: named(value) };
        case 'path':
            return { path: value.startsWith('/') ? value : undefined };
        case 'secure':
            return { secure: true };
        case 'httponly':
            return { httpOnly: true };
        case 'samesite':
            return { sameSite: SAME_SITE.find((kind) => lower(kind) === lower(value)) };
        default:
            return {};
    }
}

/**
 * The domain a `Domain` of `value` names, as a cookie holds one: without the `.` before it and in
 * lower case, or nothing where that leaves it empty, which is the host that set the cookie. The
 * reader and the writer both hold a domain through here, so neither holds an empty one.
 */
function named(value: string): string | undefined {
    const bare = lower(value.startsWith('.') ? value.slice(1) : value);
    return bare === '' ? undefined : bare;
}

/**
 * Whether `domain`, as {@link named} gives one, is written and read again as itself: it starts with
 * no `.`, which a reader takes off, and with no space or tab, which a reader reads past. One that
 * does is within no host, and written again it would name another domain.
 */
function readsBack(domain: string): boolean {
    return !/^[. \t]/.test(domain);
}

/** A `Max-Age` as a user agent reads it: digits after an optional `-`; 0 for none or less, capped. */
function seconds(value: string): number | undefined {
    const digits = value.startsWith('-') ? value.slice(1) : value;
    if (!/^\d+$/.test(digits)) {
        return undefined;
    }
    if (digits !== value) {
        return 0;
    }
    // A long run of digits reads as a number past the cap, however long.
    return Math.min(Number(digits), MOST_MAX_AGE);
}

/** Whether `name` and `value` are a cookie's as a server writes them: a `CookieError` where not. */
function check(name: string, value: Secret): void {
    if (!isToken(name)) {
        throw new CookieError('name');
    }
    if (/[^\x21\x23-\x2b\x2d-\x3a\x3c-\x5b\x5d-\x7e]/.test(value.expose())) {
        throw new CookieError('value');
    }
}

/** `text` without the space and tabs around it, which RFC 6265 reads past. */
function blankless(text: string): string {
    return trimmed(text, ' \t');
}
