// A Content-Security-Policy (CSP Level 3) written from typed parts, as the Rust crate's `csp` module
// writes one. A `;` ends a directive and a `,` ends the policy, and no text is put into one here: a
// source is a word of a fixed list, a host a `HostName` holds, a digest or a nonce, none of which
// holds either character. A name a policy writes, of a report group or of a Trusted Types policy, is
// held to its grammar, which has neither.

import { base64 } from '@nightworksio/lunarlight-encoding';
import type { Said, Says } from '@nightworksio/lunarlight-said';
import { REDACTED, inspectedAsRedacted } from '@nightworksio/lunarlight-secret';

import type { HostName } from './host.ts';
import { nameRefused } from './messages.ts';

/**
 * What a directive of a policy says the sources of. `frame-ancestors`, the pages that may frame this
 * one, is written by a {@link SecurityHeaders} from its own choice of who may frame a page, with
 * `X-Frame-Options` beside it, in place of the policy's own, where that choice is made.
 */
export type Directive =
    | 'default-src'
    | 'script-src'
    | 'style-src'
    | 'img-src'
    | 'font-src'
    | 'connect-src'
    | 'media-src'
    | 'object-src'
    | 'frame-src'
    | 'worker-src'
    | 'manifest-src'
    | 'base-uri'
    | 'form-action'
    | 'frame-ancestors';

/** A source that names nothing, by the word it is known by here, and as a policy writes it. */
const WORDS = {
    self: "'self'",
    https: 'https:',
    data: 'data:',
    blob: 'blob:',
    'strict-dynamic': "'strict-dynamic'",
    'wasm-unsafe-eval': "'wasm-unsafe-eval'",
    'unsafe-inline': "'unsafe-inline'",
    'unsafe-eval': "'unsafe-eval'",
} as const;

/**
 * Where something a directive names may come from: a word, `nonce` for whatever carries the
 * answer's nonce, a host at its scheme's port or at one it names, every host under a name, or the
 * inline script or style whose text has a SHA-256, SHA-384 or SHA-512 digest.
 */
export type Source =
    | keyof typeof WORDS
    | 'nonce'
    | { readonly host: HostName; readonly port?: number }
    | { readonly under: HostName }
    | Digested;

/** A source that is the inline script or style whose text has a digest. */
type Digested =
    | { readonly sha256: Uint8Array }
    | { readonly sha384: Uint8Array }
    | { readonly sha512: Uint8Array };

/** How many random bytes a nonce is made of. */
const NONCE_BYTES = 16;

/** The kinds of digest a source may be of. */
type Digest = 'sha256' | 'sha384' | 'sha512';

/** How many bytes a digest of each kind is, and what is said of one that is not. */
const DIGESTS: Readonly<Record<Digest, readonly [number, string]>> = {
    sha256: [32, 'a SHA-256 digest is 32 bytes'],
    sha384: [48, 'a SHA-384 digest is 48 bytes'],
    sha512: [64, 'a SHA-512 digest is 64 bytes'],
};

/**
 * A name a policy or a security header was given that its grammar does not hold: one that is empty,
 * or holds a character that could end what it stands in. It holds no name: it is the caller's
 * mistake, and says so.
 */
export class NameError extends RangeError implements Says {
    override readonly name = 'NameError';
    /** The kind's name, the same in every language. */
    readonly kind = 'name';
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor() {
        const message = nameRefused();
        super(message.english);
        this.said = message.said;
    }
}

/**
 * `name` where it is a key of a structured field (RFC 9651 §3.1.2), as a report group and a
 * browser feature are named: a lower-case letter or `*`, then lower-case letters, digits, `_`, `-`,
 * `.` and `*`. It throws a {@link NameError} for any other.
 */
export function keyNamed(name: string): string {
    if (!/^[a-z*][a-z0-9_\-.*]*$/.test(name)) {
        throw new NameError();
    }
    return name;
}

/**
 * `name` where it names a Trusted Types policy: letters, digits, `-`, `#`, `=`, `_`, `/`, `@`, `.`
 * and `%`, at least one. It throws a {@link NameError} for any other.
 */
function policyNamed(name: string): string {
    if (!/^[A-Za-z0-9\-#=_/@.%]+$/.test(name)) {
        throw new NameError();
    }
    return name;
}

/** The largest port. */
const MOST_PORT = 65_535;

/**
 * A nonce, a number used once, which marks the scripts and the styles the writer of a page put in
 * it. A page that is kept and answered again carries the same one each time, so an answer that
 * carries one is never kept. Its string, its JSON and what Node's inspector prints are its
 * redaction; the page is written with {@link Nonce.expose}.
 */
export class Nonce {
    readonly #written: string;

    private constructor(written: string) {
        this.#written = written;
    }

    /** The nonce of `drawn`, 16 random bytes drawn anew for each answer. */
    static of(drawn: Uint8Array): Nonce {
        if (drawn.length !== NONCE_BYTES) {
            throw new RangeError('a nonce is made of 16 random bytes');
        }
        return new Nonce(base64(drawn));
    }

    /** The nonce as the page writes it, which an attribute holds as it is. */
    expose(): string {
        return this.#written;
    }

    /** What it is shown as. */
    redacted(): string {
        return REDACTED;
    }

    toString(): string {
        return this.redacted();
    }

    toJSON(): string {
        return this.redacted();
    }
}

inspectedAsRedacted(Nonce);

/** What a policy says besides its directives' sources, each where it is said. */
interface Besides {
    readonly upgrading?: true;
    readonly requiringTrustedTypes?: true;
    readonly trustedTypes?: readonly string[];
    readonly reportTo?: string;
}

/**
 * A Content-Security-Policy: each directive once, with its sources, in the order they were first
 * set, and after them what a page asks over TLS, its Trusted Types and where it reports, each where
 * it is said. Each change answers a new policy.
 */
export class Csp {
    readonly #directives: ReadonlyMap<Directive, readonly Source[]>;
    readonly #besides: Besides;

    private constructor(directives: ReadonlyMap<Directive, readonly Source[]>, besides: Besides) {
        this.#directives = directives;
        this.#besides = besides;
    }

    /** A policy with no directive, which holds a page to nothing. */
    static empty(): Csp {
        return new Csp(new Map(), {});
    }

    /**
     * The policy of a page that loads what is its own: everything from its own origin, a script and
     * a style inline only with the answer's nonce, no plugin, no `<base>`, and its forms sent to its
     * own origin.
     */
    static strict(): Csp {
        return Csp.empty()
            .set('default-src', ['self'])
            .set('script-src', ['self', 'nonce'])
            .set('style-src', ['self', 'nonce'])
            .set('object-src', [])
            .set('base-uri', [])
            .set('form-action', ['self']);
    }

    /**
     * The same, `directive` letting in `sources` and nothing else, in place of what it let in
     * before: nothing at all, `'none'`, where there are none. It throws a `RangeError` for a port
     * that is none and a digest that is not as long as its kind's.
     */
    set(directive: Directive, sources: readonly Source[]): Csp {
        for (const source of sources) {
            held(source);
        }
        return new Csp(new Map(this.#directives).set(directive, [...sources]), this.#besides);
    }

    /**
     * The same, without `directive`: what it held is then held by `default-src`, but a `<base>`, a
     * form and who may frame a page, which nothing holds.
     */
    without(directive: Directive): Csp {
        const left = new Map(this.#directives);
        left.delete(directive);
        return new Csp(left, this.#besides);
    }

    /**
     * The same, a page asking for what it names over plain HTTP over TLS instead, as
     * `upgrade-insecure-requests` says.
     */
    upgradingInsecureRequests(): Csp {
        return new Csp(this.#directives, { ...this.#besides, upgrading: true });
    }

    /**
     * The same, a script handing the DOM no text where it would run as HTML or as a script but
     * through a Trusted Types policy, as `require-trusted-types-for 'script'` says.
     */
    requiringTrustedTypes(): Csp {
        return new Csp(this.#directives, { ...this.#besides, requiringTrustedTypes: true });
    }

    /**
     * The same, a page making the Trusted Types policies of `names` alone, each once, as
     * `trusted-types` says: none at all, `'none'`, where there are none. A page that makes one of
     * them twice is refused the second. It throws a {@link NameError} for a name that is empty or holds
     * a character other than letters, digits, `-`, `#`, `=`, `_`, `/`, `@`, `.` and `%`.
     */
    trustedTypes(names: readonly string[]): Csp {
        const trustedTypes = names.map(policyNamed);
        return new Csp(this.#directives, { ...this.#besides, trustedTypes });
    }

    /**
     * The same, a browser reporting what the policy refused to the group `group`, which
     * `Reporting-Endpoints` names the address of, as {@link SecurityHeaders.reportingTo} writes
     * it. It throws a {@link NameError} for a group that is no key of a structured field.
     */
    reportTo(group: string): Csp {
        return new Csp(this.#directives, { ...this.#besides, reportTo: keyNamed(group) });
    }

    /**
     * The policy as its header's value, with `nonce` where the answer has one: each directive and
     * its sources, and after them what the page asks over TLS, its Trusted Types and where it
     * reports. It is empty where the policy says nothing. A directive whose one source was a nonce
     * the answer does not have lets in nothing.
     */
    write(nonce?: Nonce): string {
        const { upgrading, requiringTrustedTypes, trustedTypes, reportTo } = this.#besides;
        return [
            ...[...this.#directives].map(([directive, sources]) =>
                listed(
                    directive,
                    sources.flatMap((source) => written(source, nonce)),
                ),
            ),
            ...(upgrading === true ? ['upgrade-insecure-requests'] : []),
            ...(requiringTrustedTypes === true ? ["require-trusted-types-for 'script'"] : []),
            ...(trustedTypes === undefined ? [] : [listed('trusted-types', trustedTypes)]),
            ...(reportTo === undefined ? [] : [`report-to ${reportTo}`]),
        ].join('; ');
    }
}

/** That `source` can be written: its port is one, and its digest is as long as its kind's. */
function held(source: Source): void {
    if (typeof source === 'string' || 'under' in source) {
        return;
    }
    if ('host' in source) {
        if (source.port !== undefined && !isPort(source.port)) {
            throw new RangeError('a port is a whole number up to 65535');
        }
        return;
    }
    const [kind, digest] = digestOf(source);
    const [bytes, said] = DIGESTS[kind];
    if (digest.length !== bytes) {
        throw new RangeError(said);
    }
}

/** The kind and the bytes of the digest `source` is of. */
function digestOf(source: Digested): readonly [Digest, Uint8Array] {
    if ('sha256' in source) {
        return ['sha256', source.sha256];
    }
    return 'sha384' in source ? ['sha384', source.sha384] : ['sha512', source.sha512];
}

/** Whether `port` is a port. */
function isPort(port: number): boolean {
    return Number.isInteger(port) && port >= 0 && port <= MOST_PORT;
}

/** `source` as a policy writes it, or nothing for a nonce the answer does not have. */
function written(source: Source, nonce: Nonce | undefined): readonly string[] {
    if (source === 'nonce') {
        return nonce === undefined ? [] : [`'nonce-${nonce.expose()}'`];
    }
    if (typeof source === 'string') {
        return [WORDS[source]];
    }
    if ('under' in source) {
        return [`*.${source.under.folded()}`];
    }
    if ('host' in source) {
        const host = source.host.folded();
        return [source.port === undefined ? host : `${host}:${source.port}`];
    }
    const [kind, digest] = digestOf(source);
    return [`'${kind}-${base64(digest)}'`];
}

/** The directive `name` of `sources`, or of `'none'` where there are none. */
export function listed(name: string, sources: readonly string[]): string {
    return `${name} ${sources.length === 0 ? "'none'" : sources.join(' ')}`;
}
