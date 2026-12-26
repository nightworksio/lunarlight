// The headers that hold a browser to what an application means it to do with an answer, written as
// the Rust crate's `SecurityHeaders` writes them.

import { Csp, type Nonce, listed } from './csp.ts';
import type { HostName } from './host.ts';

/** How long a browser asks for a site over TLS alone unless told another: a year, in seconds. */
export const HSTS_SECONDS = 31_536_000;

/** A part of {@link SecurityHeaders}, by the name it is left out by. */
export type SecurityPart = 'csp' | 'hsts' | 'nosniff' | 'referrer' | 'framing';

/**
 * What a page tells the site a link or a request of it goes to of its own address. The policies
 * that tell another site a path, which may hold a token, are not among them.
 *
 * A form of a page of `no-referrer` that posts, to its own origin too, is sent with `Origin: null`
 * (Fetch, "append a request `Origin` header",
 * https://fetch.spec.whatwg.org/#append-a-request-origin-header), which a service that holds an
 * `Origin` to its own refuses. `same-origin` tells another site as little and leaves the `Origin`
 * whole.
 */
export type Referrer =
    'no-referrer' | 'same-origin' | 'strict-origin' | 'strict-origin-when-cross-origin';

/** How long a site is asked for over TLS alone, and whether every host under it is too. */
interface Hsts {
    readonly seconds: number;
    readonly subdomains: boolean;
}

/** Each part, or nothing where it is left out; a page framed by `nobody`, its `own` or by hosts. */
interface Parts {
    readonly csp?: Csp;
    readonly hsts?: Hsts;
    readonly nosniff?: true;
    readonly referrer?: Referrer;
    readonly framing?: 'nobody' | 'own' | readonly HostName[];
}

/**
 * The security headers of an answer, each part of them on until it is left out by its name. Each
 * change answers a new set.
 */
export class SecurityHeaders {
    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /**
     * Every part, as strict as a page that is all its own can be held: {@link Csp.strict}, a year of
     * TLS alone for this host, `nosniff`, a referrer of `same-origin`, which tells another site
     * nothing and leaves a page's own forms their `Origin`, and no framing.
     */
    static strict(): SecurityHeaders {
        return new SecurityHeaders({
            csp: Csp.strict(),
            hsts: { seconds: HSTS_SECONDS, subdomains: false },
            nosniff: true,
            referrer: 'same-origin',
            framing: 'nobody',
        });
    }

    #with(parts: Parts): SecurityHeaders {
        return new SecurityHeaders({ ...this.#parts, ...parts });
    }

    /** The same, a page held to `csp`. */
    csp(csp: Csp): SecurityHeaders {
        return this.#with({ csp });
    }

    /**
     * The same, a browser asking for this host over TLS alone for `seconds` from each answer, a
     * whole number: 0 takes back what it was told before. It throws a `RangeError` for any other.
     */
    hsts(seconds: number): SecurityHeaders {
        return this.#with({ hsts: { seconds: whole(seconds), subdomains: false } });
    }

    /**
     * As {@link SecurityHeaders.hsts}, for this host and every host under it: one that is not served
     * over TLS cannot be reached by a browser that read this.
     */
    hstsWithSubdomains(seconds: number): SecurityHeaders {
        return this.#with({ hsts: { seconds: whole(seconds), subdomains: true } });
    }

    /** The same, a page telling others of its address what `referrer` says. */
    referrer(referrer: Referrer): SecurityHeaders {
        return this.#with({ referrer });
    }

    /** The same, a page framed by no page. */
    framedByNobody(): SecurityHeaders {
        return this.#with({ framing: 'nobody' });
    }

    /** The same, a page framed by pages of its own origin alone. */
    framedByOwnPages(): SecurityHeaders {
        return this.#with({ framing: 'own' });
    }

    /**
     * The same, a page framed by pages of `hosts` alone. `X-Frame-Options` cannot name a host, so it
     * is left out, and a browser that reads no `frame-ancestors` lets any page frame this one.
     */
    framedBy(hosts: readonly HostName[]): SecurityHeaders {
        return this.#with({ framing: [...hosts] });
    }

    /** The same, without `part`. */
    without(part: SecurityPart): SecurityHeaders {
        const left = Object.entries(this.#parts).filter(([name]) => name !== part);
        return new SecurityHeaders(Object.fromEntries(left));
    }

    /**
     * Each header's name in lower case and its value, in one order, `nonce` in the policy where the
     * answer has one, and `Strict-Transport-Security` where the client's connection is `encrypted`,
     * as RFC 6797, section 7.2, asks. The policy says who may frame a page whether or not it says
     * anything else.
     */
    write(encrypted: boolean, nonce?: Nonce): readonly (readonly [string, string])[] {
        const { csp, hsts, nosniff, referrer, framing } = this.#parts;
        const headers: (readonly [string, string])[] = [];
        const policy = [
            csp?.write(nonce) ?? '',
            framing === undefined ? '' : listed('frame-ancestors', ancestors(framing)),
        ].filter((part) => part !== '');
        if (policy.length > 0) {
            headers.push(['content-security-policy', policy.join('; ')]);
        }
        if (hsts !== undefined && encrypted) {
            const under = hsts.subdomains ? '; includeSubDomains' : '';
            headers.push(['strict-transport-security', `max-age=${hsts.seconds}${under}`]);
        }
        if (nosniff === true) {
            headers.push(['x-content-type-options', 'nosniff']);
        }
        if (referrer !== undefined) {
            headers.push(['referrer-policy', referrer]);
        }
        if (framing === 'nobody' || framing === 'own') {
            headers.push(['x-frame-options', framing === 'own' ? 'SAMEORIGIN' : 'DENY']);
        }
        return headers;
    }
}

/** The pages that may frame a page, as the policy writes them. */
function ancestors(framing: 'nobody' | 'own' | readonly HostName[]): readonly string[] {
    if (framing === 'nobody') {
        return [];
    }
    return framing === 'own' ? ["'self'"] : framing.map((host) => host.folded());
}

/** `seconds`, where it is a whole number of them. */
function whole(seconds: number): number {
    if (!Number.isSafeInteger(seconds) || seconds < 0) {
        throw new RangeError('a max-age is a whole number of seconds');
    }
    return seconds;
}
