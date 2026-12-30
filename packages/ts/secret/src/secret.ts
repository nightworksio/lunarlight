import { utf8 } from '@nightworksio/lunarlight-shared';

import { Bound, Carried, type Misdirected, sameBound } from './bound.ts';

/**
 * What is shown in place of a secret's value.
 *
 * One spelling for the whole of Lunarlight, so a reader of a log, a recorded exchange or an error's
 * detail learns one marker, and a scan for it finds every place a value was taken out.
 */
export const REDACTED = '[REDACTED]';

/**
 * What every redaction opens with, named or not: {@link REDACTED} without its closing bracket. It is
 * what a scan for a place a value was taken out looks for, and what a text already redacted is told
 * by, so a redactor outside this package recognises one without writing the marker out itself.
 */
export const REDACTED_PREFIX = '[REDACTED';

/**
 * The value of a stand-in ({@link Secret.standIn}): plain enough for every rule a credential is held
 * to (printable ASCII, no white space, a token of RFC 6750's `Bearer` and a field-value of RFC
 * 9110), and plainly no credential, so a request written with it is written as a real one is and
 * could reach nothing.
 */
export const STAND_IN = 'stand-in';

/** What a named secret is shown opening with, its name and a `]` following. */
const NAMED = `${REDACTED_PREFIX}:`;

/**
 * A secret's value, with the name its configuration gives it where it has one, when it stops being
 * good where it is issued for a time, and the hosts it may be sent to where it is bound to any.
 *
 * Its string, its JSON and what Node's inspector prints are its redaction, `[REDACTED]`, or
 * `[REDACTED:NAME]` where it has a name. The value is held in a private field, so nothing that
 * walks an object's properties reaches it: not `Object.entries`, not `structuredClone`, and not the
 * inspector told to show what is hidden or to pass over what a class says of itself. The value
 * leaves through {@link Secret.expose} and nothing else.
 *
 * A secret bound to hosts ({@link Secret.boundTo}) keeps them through every copy and through every
 * value made from it ({@link Secret.derived}), and the types a secret reaches a request through
 * refuse a request that would take it anywhere else.
 */
export class Secret {
    readonly #value: string;
    /** When it expires, in milliseconds since 1970, where it is issued for a time. */
    #expires: number | undefined;
    /** The hosts it may be sent to, where it is bound to any. */
    #bound: Bound | undefined;
    /**
     * The name the configuration gives it, where it has one. It is shown wherever the value would
     * be, so it is never a part of the secret itself.
     */
    readonly name: string | undefined;

    /**
     * The secret `name` where there is a name, and one with no name where there is none, whose
     * value is `value`, as the Rust crate's `Secret::named_if` makes one. A value made from another
     * secret keeps that secret's name this way, so whatever shows it names the secret it came from.
     */
    constructor(value: string, name?: string) {
        this.#value = value;
        this.name = name;
    }

    /** A secret with no name: a key made in this process, or one whose name would say nothing. */
    static of(value: string): Secret {
        return new Secret(value);
    }

    /** The secret `name`, whose value is `value`. */
    static named(name: string, value: string): Secret {
        return new Secret(value, name);
    }

    /**
     * A stand-in for the secret `name`, for what writes a request it never sends, such as a dry run
     * or a preview: its value is {@link STAND_IN}, so a header written from it is held and sent as
     * one written from the real secret would be, where an empty value would leave a header that
     * cannot be written (`Bearer ` and nothing). It is shown by its name, as the real secret is.
     */
    static standIn(name: string): Secret {
        return new Secret(STAND_IN, name);
    }

    /**
     * The same secret, good until `at` and not from then on: a credential issued for a time, such as
     * a token minted for an hour. The instant is no secret, and {@link Secret.expires} answers it,
     * but the secret is shown by its name alone, as every secret is. A redactor holds the value until
     * a while after it, and the caller that sends the value asks {@link Secret.expiredAt} whether to
     * renew it first, at the instant its clock tells.
     *
     * @throws {RangeError} where `at` is an Invalid Date, which is no instant
     */
    withExpires(at: Date): Secret {
        const held = this.derived(this.#value);
        held.#expires = instant(at);
        return held;
    }

    /**
     * The same secret, sent to `hosts` alone and over `https` alone: each a host name or an address
     * as {@link Bound.of} reads one, matched exactly, with no wildcard and whatever the port.
     *
     * It is said where the secret is read, by the code that knows the service it is for, so that a
     * configuration that keeps the secret's name and writes another URL does not send it there.
     *
     * @throws {BoundError} where an entry is not a host on its own, naming its place and never the
     * entry
     */
    onlyTo(hosts: Iterable<string>): Secret {
        return this.boundTo(Bound.of(hosts));
    }

    /**
     * The same secret, sent only where `bound` lets it go, and only where what it was bound to
     * before lets it go too: a secret bound a second time is narrowed ({@link Bound.narrowed}), and
     * nothing widens a binding or takes it off.
     */
    boundTo(bound: Bound): Secret {
        const held = this.derived(this.#value);
        held.#expires = this.#expires;
        held.#bound = this.#bound === undefined ? bound : this.#bound.narrowed(bound);
        return held;
    }

    /** The hosts it may be sent to, where it is bound to any. A secret bound to none may be sent anywhere. */
    get bound(): Bound | undefined {
        return this.#bound;
    }

    /**
     * A secret whose value is `value`, made from this one: its encoding, a signature made with it or
     * the text it is written into. It keeps this secret's name, so whatever shows the value names
     * the secret it came from, and the hosts this secret is bound to, so what is made from a bound
     * secret goes where the secret may and nowhere else. When this secret expires is not kept: what
     * is made from it is good for as long as its own maker says.
     */
    derived(value: string): Secret {
        const made = new Secret(value, this.name);
        made.#bound = this.#bound;
        return made;
    }

    /**
     * The secret as something that holds its value in bytes of its own carries it: its name and its
     * hosts, without its value. Nothing where it is bound to no hosts, since there is nothing to
     * hold it to.
     */
    carried(): Carried | undefined {
        return Carried.of(this.name, this.#bound);
    }

    /**
     * Why the secret may not be sent to `host`, the host of a request's URL as it is written, over
     * `https` where `secure` says so and over plain `http` otherwise; or nothing where it may, as it
     * always may where it is bound to no hosts. Nothing for `host` is a URL with no host that every
     * reader of it finds, which a bound secret is not sent to.
     *
     * It names the secret and the host, and never the value.
     */
    misdirected(host: string | undefined, secure: boolean): Misdirected | undefined {
        return this.#bound?.judged(this.name, host, secure);
    }

    /** When it stops being good, where it was issued for a time: a copy, which the caller may change. */
    get expires(): Date | undefined {
        return this.#expires === undefined ? undefined : new Date(this.#expires);
    }

    /**
     * Whether it is no longer good at `now`: from the instant it expires on, that instant included,
     * as a token valid until a time is refused at it. A secret issued for no time never expires.
     *
     * @throws {RangeError} where `now` is an Invalid Date, which is no instant
     */
    expiredAt(now: Date): boolean {
        return expired(this.#expires, now);
    }

    /**
     * The value, for the code that sends it and nothing else.
     *
     * This is the only way out. Whatever is done with what it answers, writing it to a log
     * included, is done by a caller that wrote `expose`.
     *
     * A value that left this way has left what the secret is bound to as well: nothing holds a
     * plain text to a host. A bound secret reaches a request through a type that carries it, a
     * header's or a URL's `SecretText` or a body sealed from one, and what is made from it is
     * {@link Secret.derived} from it, so the binding goes along.
     */
    expose(): string {
        return this.#value;
    }

    /** How it is shown wherever a value would be: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
    redacted(): string {
        return redaction(this.name);
    }

    /**
     * Whether `other` has the same name, the same expiry, the same hosts it is bound to and the same
     * value. Every byte of the values is compared whatever the first difference, so the time taken
     * says nothing of where they differ.
     */
    sameAs(other: Secret): boolean {
        return (
            this.name === other.name &&
            this.#expires === other.#expires &&
            sameBound(this.#bound, other.#bound) &&
            same(utf8(this.#value), utf8(other.#value))
        );
    }

    /**
     * Whether `presented`, such as a token that came with a request, is the value as UTF-8, compared
     * as {@link same} compares them: in time that tells neither where the two differ nor how long
     * the value is. The name and the expiry are not asked, since what was presented has neither.
     */
    matches(presented: Uint8Array): boolean {
        return same(utf8(this.#value), presented);
    }

    /** The redaction. */
    toString(): string {
        return this.redacted();
    }

    /** The redaction. */
    toJSON(): string {
        return this.redacted();
    }
}

/**
 * How a secret named `name` is shown: `[REDACTED:NAME]`, with the name as it is, or `[REDACTED]`
 * where it has no name. It is what {@link Secret.redacted} answers, for a caller that writes a
 * redaction by a name it holds no secret of.
 */
export function redaction(name: string | undefined): string {
    return name === undefined ? REDACTED : `${NAMED}${name}]`;
}

/**
 * Whether a secret that expires at `expires`, in milliseconds since 1970, is no longer good at
 * `now`, that instant included. One issued for no time never expires.
 *
 * @throws {RangeError} where `now` is an Invalid Date, which is no instant
 */
export function expired(expires: number | undefined, now: Date): boolean {
    const at = instant(now);
    return expires !== undefined && at >= expires;
}

/**
 * The milliseconds since 1970 of `at`.
 *
 * @throws {RangeError} where `at` is an Invalid Date, which is no instant
 */
export function instant(at: Date): number {
    const milliseconds = at.getTime();
    if (Number.isNaN(milliseconds)) {
        throw new RangeError('an Invalid Date is no instant');
    }
    return milliseconds;
}

/**
 * Whether `presented` is `held`, in time that says nothing of either but the length presented: a
 * credential that came with a request, compared with the one kept, as the Rust crate's `same`
 * compares them.
 *
 * Every byte presented is compared with a byte held, the held ones taken in turn by their place
 * modulo the held length, whatever the first difference. An empty held value is read as one zero
 * byte, so every byte presented is compared with something there too. So the time taken follows
 * the length presented, which its sender knows already, and tells neither where the two differ, nor
 * how long the held one is, nor whether it is empty.
 */
export function same(held: Uint8Array, presented: Uint8Array): boolean {
    const length = Math.max(held.length, 1);
    let differs = held.length ^ presented.length;
    presented.forEach((byte, at) => {
        // Of an empty held value, the one place read holds no byte, which is read as a zero.
        differs |= byte ^ (held[at % length] ?? 0);
    });
    return differs === 0;
}

/**
 * Makes what Node's inspector prints for an instance of `type` its redaction. It is set on the
 * prototype rather than written in the class, since a declaration file cannot name a member whose
 * name is a symbol made at run time. A package's own type that shows itself as `redacted()` is
 * inspected through it too.
 */
export function inspectedAsRedacted(type: { readonly prototype: { redacted(): string } }): void {
    Object.defineProperty(type.prototype, Symbol.for('nodejs.util.inspect.custom'), {
        value(this: { redacted(): string }): string {
            return this.redacted();
        },
    });
}

/** What Node's inspector is handed to inspect what a hook answers. */
type Inspect = (value: unknown, options: object) => string;

/**
 * Makes what Node's inspector prints for an instance of `type` its `name` and what `view` makes of
 * it, in place of what it holds: its JSON, most often, in which every credential is a redaction.
 * A type that holds a credential, or what may be one, keeps it in a private field, which nothing
 * that walks an object's properties reaches, so this hook is what decides what a log of one shows,
 * and every package that shows a type of its own sets it through here.
 *
 * It is set on the prototype rather than written in the class, since a declaration file cannot
 * name a member whose name is a symbol made at run time.
 */
export function inspectedAs<T>(
    type: { readonly prototype: T },
    name: string,
    view: (value: T) => object,
): void {
    Object.defineProperty(type.prototype, Symbol.for('nodejs.util.inspect.custom'), {
        value(this: T, _depth: number, options: object, inspect: Inspect): string {
            return `${name} ${inspect(view(this), options)}`;
        },
    });
}

inspectedAsRedacted(Secret);
