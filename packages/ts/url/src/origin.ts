// A URL's origin: the scheme, host and port that a browser holds apart from every other, and that
// a credential is scoped to.

import type { Host } from './host.ts';

/** A tuple origin's parts: its scheme, its host and its port, none where it is the default. */
export interface OriginTuple {
    readonly scheme: string;
    readonly host: Host;
    readonly port: number | undefined;
}

/**
 * A URL's origin (section 4.5 of the URL Standard, as HTML defines an origin), as the crate's
 * `Origin` holds it.
 *
 * A URL whose scheme is special, but `file`, has a tuple origin: its scheme, host and port. A
 * `blob` URL has the origin of the `http` or `https` URL its path writes. Every other URL has an
 * opaque origin, which is the same origin as no other, and is written `null`.
 */
export class Origin {
    readonly #tuple: OriginTuple | undefined;

    /** @internal */
    constructor(tuple: OriginTuple | undefined) {
        this.#tuple = tuple;
    }

    /** Whether it is a tuple origin. */
    isTuple(): boolean {
        return this.#tuple !== undefined;
    }

    /** The scheme, where it is a tuple origin. */
    scheme(): string | undefined {
        return this.#tuple?.scheme;
    }

    /** The host, where it is a tuple origin. */
    host(): Host | undefined {
        return this.#tuple?.host;
    }

    /** The port, where it is a tuple origin and the port is not its scheme's default. */
    port(): number | undefined {
        return this.#tuple?.port;
    }

    /**
     * Whether it is the same origin as `other`: both tuples, of the same scheme, host and port. An
     * opaque origin is the same as none here, as a URL's opaque origin is made anew each time it
     * is asked for.
     */
    sameOrigin(other: Origin): boolean {
        const one = this.#tuple;
        const two = other.#tuple;
        return (
            one !== undefined &&
            two !== undefined &&
            one.scheme === two.scheme &&
            one.host.kind === two.host.kind &&
            one.host.text === two.host.text &&
            one.port === two.port
        );
    }

    /**
     * The origin as HTML serializes it: `scheme://host`, a `:` and the port where it has one, or
     * `null` where it is opaque.
     */
    toString(): string {
        const tuple = this.#tuple;
        if (tuple === undefined) {
            return 'null';
        }
        const port = tuple.port === undefined ? '' : `:${tuple.port}`;
        return `${tuple.scheme}://${tuple.host.text}${port}`;
    }

    toJSON(): string {
        return this.toString();
    }
}
