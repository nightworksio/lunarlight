// The headers that hold a browser to what an application means it to do with an answer, written as
// the Rust crate's `SecurityHeaders` writes them: what a page may load, that it is asked for over TLS
// alone, that its media type is believed, what of its address it tells others, who may frame it,
// whether a page of another origin it opens or is opened by keeps a hold on it, which origins may
// load it, which of a browser's features it and the pages it frames may use, and where a browser
// reports what it refused.

import type { Base } from './base.ts';
import { Csp, type Nonce, keyNamed, listed } from './csp.ts';
import type { HostName } from './host.ts';

/** How long a browser asks for a site over TLS alone unless told another: a year, in seconds. */
export const HSTS_SECONDS = 31_536_000;

/** A part of {@link SecurityHeaders}, by the name it is left out by. */
export type SecurityPart =
    | 'csp'
    | 'hsts'
    | 'nosniff'
    | 'referrer'
    | 'framing'
    | 'opener'
    | 'resource'
    | 'permissions'
    | 'reporting';

/**
 * Whether a page keeps a hold on a page of another origin it opens, or that opens it, as
 * `Cross-Origin-Opener-Policy` says: `same-origin` keeps none either way, `same-origin-allow-popups`
 * none but on the pages it opens itself, `noopener-allow-popups` none on what opens it even of its
 * own origin, and `unsafe-none` any, as a browser keeps where nothing is said.
 */
export type OpenerPolicy =
    'same-origin' | 'same-origin-allow-popups' | 'noopener-allow-popups' | 'unsafe-none';

/**
 * Which pages may load an answer where they did not ask with CORS, as
 * `Cross-Origin-Resource-Policy` says: those of its own origin, of its own site, or any.
 */
export type ResourcePolicy = 'same-origin' | 'same-site' | 'cross-origin';

/** Who may use a feature: no page, the page's own origin and hosts besides, or any page. */
type Allowed = 'nobody' | readonly HostName[] | 'anyone';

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
    readonly opener?: OpenerPolicy;
    readonly resource?: ResourcePolicy;
    readonly permissions?: readonly (readonly [string, Allowed])[];
    readonly reporting?: readonly (readonly [string, Base])[];
}

/**
 * The security headers of an answer, each part of them on until it is left out by its name, from
 * {@link SecurityHeaders.strict}'s parts and those the caller adds. Each change answers a new set.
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
     *
     * The rest is the caller's to say, as no one choice of it suits every page that is all its own:
     * an opener policy of `same-origin` cuts off the window of a sign-in it opened at another site,
     * and a resource policy of `same-origin` an image or a script it serves to pages of its own at
     * another origin; which features a page uses, and where it reports, are its own.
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

    /**
     * The same, a page held to `csp`. Its `frame-ancestors`, where it has one, is written where who
     * may frame a page is left out, and stands aside for that choice where it is made.
     */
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

    /** The same, a page keeping a hold on pages of other origins as `opener` says. */
    opener(opener: OpenerPolicy): SecurityHeaders {
        return this.#with({ opener });
    }

    /** The same, the answer loaded by the pages `resource` says. */
    resource(resource: ResourcePolicy): SecurityHeaders {
        return this.#with({ resource });
    }

    /**
     * The same, `feature`, such as `camera`, used by no page, this one or one it frames. It throws a
     * `NameError` for a feature that is no key of a structured field.
     */
    allowingNobody(feature: string): SecurityHeaders {
        return this.#allowing(feature, 'nobody');
    }

    /**
     * The same, `feature` used by this page and the pages of its own origin it frames, and by the
     * pages of `hosts`, over TLS, it frames that are let use it too. It throws as
     * {@link SecurityHeaders.allowingNobody}.
     */
    allowingOwnOrigin(feature: string, hosts: readonly HostName[] = []): SecurityHeaders {
        return this.#allowing(feature, [...hosts]);
    }

    /**
     * The same, `feature` used by this page and any page it frames that is let use it too. It throws
     * as {@link SecurityHeaders.allowingNobody}.
     */
    allowingAnyone(feature: string): SecurityHeaders {
        return this.#allowing(feature, 'anyone');
    }

    /** The same, `feature` used as `allowed` says, in place of what was said of it before. */
    #allowing(feature: string, allowed: Allowed): SecurityHeaders {
        return this.#with({
            permissions: replaced(this.#parts.permissions, keyNamed(feature), allowed),
        });
    }

    /**
     * The same, a browser reporting to `endpoint` what is sent to the group `group`, such as what a
     * policy that says {@link Csp.reportTo} of it refused, in place of the endpoint it had. A
     * browser sends no report to an endpoint over plain HTTP but to this machine. It throws a
     * `NameError` for a group that is no key of a structured field.
     */
    reportingTo(group: string, endpoint: Base): SecurityHeaders {
        return this.#with({
            reporting: replaced(this.#parts.reporting, keyNamed(group), endpoint),
        });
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
        const { csp, hsts, nosniff, referrer, framing, opener, resource, permissions, reporting } =
            this.#parts;
        const headers: (readonly [string, string])[] = [];
        const policy = policyOf(csp, framing, nonce);
        if (policy !== '') {
            headers.push(['content-security-policy', policy]);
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
        if (opener !== undefined) {
            headers.push(['cross-origin-opener-policy', opener]);
        }
        if (resource !== undefined) {
            headers.push(['cross-origin-resource-policy', resource]);
        }
        if (permissions !== undefined) {
            const features = permissions.map(
                ([feature, allowed]) => `${feature}=${allowlist(allowed)}`,
            );
            headers.push(['permissions-policy', features.join(', ')]);
        }
        if (reporting !== undefined) {
            const endpoints = reporting.map(
                ([group, endpoint]) => `${group}=${quoted(endpoint.asStr())}`,
            );
            headers.push(['reporting-endpoints', endpoints.join(', ')]);
        }
        return headers;
    }
}

/** `held` with `value` of `key`, in place of the one it had where it had one, or after the rest. */
function replaced<T>(
    held: readonly (readonly [string, T])[] | undefined,
    key: string,
    value: T,
): readonly (readonly [string, T])[] {
    const kept = held ?? [];
    return kept.some(([named]) => named === key)
        ? kept.map((pair) => (pair[0] === key ? [key, value] : pair))
        : [...kept, [key, value]];
}

/** Who may use a feature, as `Permissions-Policy` writes it. */
function allowlist(allowed: Allowed): string {
    if (allowed === 'nobody') {
        return '()';
    }
    if (allowed === 'anyone') {
        return '*';
    }
    const origins = allowed.map((host) => quoted(`https://${host.folded()}`));
    return `(${['self', ...origins].join(' ')})`;
}

/** `text`, printable ASCII, as a string of a structured field writes it. */
function quoted(text: string): string {
    const escaped = text.replaceAll(/["\\]/g, String.raw`\$&`);
    return `"${escaped}"`;
}

/** The policy `csp` writes, `nonce` in it, with who may frame a page as `framing` says where it does. */
function policyOf(
    csp: Csp | undefined,
    framing: 'nobody' | 'own' | readonly HostName[] | undefined,
    nonce: Nonce | undefined,
): string {
    if (framing === undefined) {
        return csp?.write(nonce) ?? '';
    }
    const held = csp?.without('frame-ancestors').write(nonce) ?? '';
    const framed = listed('frame-ancestors', ancestors(framing));
    return [held, framed].filter((part) => part !== '').join('; ');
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
