// A Content-Security-Policy (CSP Level 3) written from typed parts, as the Rust crate's `csp` module
// writes one. A `;` ends a directive and a `,` ends the policy, and no text is put into one here: a
// source is a word of a fixed list, a host a `HostName` holds, a digest or a nonce, none of which
// holds either character.

import { base64 } from '@nightworksio/lunarlight-encoding';
import { REDACTED, inspectedAsRedacted } from '@nightworksio/lunarlight-secret';

import type { HostName } from './host.ts';

/**
 * What a directive of a policy says the sources of. Who may frame a page is none of them, as
 * `X-Frame-Options` says it too: a {@link SecurityHeaders} writes both from one choice.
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
    | 'form-action';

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
 * inline script or style whose text has a SHA-256 digest.
 */
export type Source =
    | keyof typeof WORDS
    | 'nonce'
    | { readonly host: HostName; readonly port?: number }
    | { readonly under: HostName }
    | { readonly sha256: Uint8Array };

/** How many random bytes a nonce is made of. */
const NONCE_BYTES = 16;

/** How many bytes a SHA-256 digest is. */
const DIGEST_BYTES = 32;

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

/**
 * A Content-Security-Policy: each directive once, with its sources, in the order they were first
 * set. Each change answers a new policy.
 */
export class Csp {
    readonly #directives: ReadonlyMap<Directive, readonly Source[]>;

    private constructor(directives: ReadonlyMap<Directive, readonly Source[]>) {
        this.#directives = directives;
    }

    /** A policy with no directive, which holds a page to nothing. */
    static empty(): Csp {
        return new Csp(new Map());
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
     * that is none and a digest that is not of 32 bytes.
     */
    set(directive: Directive, sources: readonly Source[]): Csp {
        for (const source of sources) {
            held(source);
        }
        return new Csp(new Map(this.#directives).set(directive, [...sources]));
    }

    /** The same, without `directive`. */
    without(directive: Directive): Csp {
        const left = new Map(this.#directives);
        left.delete(directive);
        return new Csp(left);
    }

    /**
     * The policy as its header's value, with `nonce` where the answer has one: empty where the
     * policy has no directive. A directive whose one source was a nonce the answer does not have
     * lets in nothing.
     */
    write(nonce?: Nonce): string {
        return [...this.#directives]
            .map(([directive, sources]) =>
                listed(
                    directive,
                    sources.flatMap((source) => written(source, nonce)),
                ),
            )
            .join('; ');
    }
}

/** That `source` can be written: its port is one, and its digest is as long as SHA-256's. */
function held(source: Source): void {
    if (typeof source === 'string') {
        return;
    }
    if ('sha256' in source && source.sha256.length !== DIGEST_BYTES) {
        throw new RangeError('a SHA-256 digest is 32 bytes');
    }
    if ('host' in source && source.port !== undefined && !isPort(source.port)) {
        throw new RangeError('a port is a whole number up to 65535');
    }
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
    if ('sha256' in source) {
        return [`'sha256-${base64(source.sha256)}'`];
    }
    if ('under' in source) {
        return [`*.${source.under.folded()}`];
    }
    const host = source.host.folded();
    return [source.port === undefined ? host : `${host}:${source.port}`];
}

/** The directive `name` of `sources`, or of `'none'` where there are none. */
export function listed(name: string, sources: readonly string[]): string {
    return `${name} ${sources.length === 0 ? "'none'" : sources.join(' ')}`;
}
