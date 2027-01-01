import { type Bound, Carried, type Misdirected, sameBound } from './bound.ts';

/**
 * What a secret holds beside its value, whether that is a text or bytes: its name, when it stops
 * being good and the hosts it may be sent to, none of which is a secret.
 *
 * `Secret` and `SecretBytes` each hold one and ask it everything that is not about the value, as the
 * Rust crate's one `Secret<T>` answers for both: what a copy keeps, how a binding is narrowed and
 * when a secret has expired are decided here alone. It is never changed once made.
 */
export class Held {
    readonly name: string | undefined;
    readonly bound: Bound | undefined;
    /** When the secret expires, in milliseconds since 1970, where it is issued for a time. */
    readonly #expires: number | undefined;

    constructor(name: string | undefined, bound?: Bound, expires?: number) {
        this.name = name;
        this.bound = bound;
        this.#expires = expires;
    }

    /** The same, good until `at`. */
    withExpires(at: Date): Held {
        return new Held(this.name, this.bound, instant(at));
    }

    /** The same, sent only where `bound` and what it was bound to before both let it go. */
    boundTo(bound: Bound): Held {
        const narrowed = this.bound === undefined ? bound : this.bound.narrowed(bound);
        return new Held(this.name, narrowed, this.#expires);
    }

    /** What a secret made from this one holds: its name and its hosts, and not when it expires. */
    derived(): Held {
        return new Held(this.name, this.bound);
    }

    carried(): Carried | undefined {
        return Carried.of(this.name, this.bound);
    }

    misdirected(host: string | undefined, secure: boolean): Misdirected | undefined {
        return this.bound?.judged(this.name, host, secure);
    }

    /** When it expires: a copy, which the caller may change. */
    get expires(): Date | undefined {
        return this.#expires === undefined ? undefined : new Date(this.#expires);
    }

    /** Whether it is no longer good at `now`, that instant included. */
    expiredAt(now: Date): boolean {
        const at = instant(now);
        return this.#expires !== undefined && at >= this.#expires;
    }

    sameAs(other: Held): boolean {
        return (
            this.name === other.name &&
            this.#expires === other.#expires &&
            sameBound(this.bound, other.bound)
        );
    }
}

/**
 * The milliseconds since 1970 of `at`.
 *
 * @throws {RangeError} where `at` is an Invalid Date, which is no instant
 */
function instant(at: Date): number {
    const milliseconds = at.getTime();
    if (Number.isNaN(milliseconds)) {
        throw new RangeError('an Invalid Date is no instant');
    }
    return milliseconds;
}
