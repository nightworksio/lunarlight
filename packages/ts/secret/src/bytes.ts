import { expired, inspectedAsRedacted, instant, redaction, same } from './secret.ts';

/**
 * A secret that is bytes rather than text, such as a key, with the name its configuration gives
 * it where it has one.
 *
 * It is shown as a `Secret` is: its string, its JSON and what Node's inspector prints are its
 * redaction, `[REDACTED]` or `[REDACTED:NAME]`, and the bytes are held in a private field, so
 * nothing that walks an object's properties reaches them. They are copied in when it is made and
 * out when they are exposed, so neither the caller that handed them over nor the one they are
 * exposed to can change what it holds. The bytes leave through {@link SecretBytes.expose} and
 * nothing else.
 */
export class SecretBytes {
    readonly #value: Uint8Array<ArrayBuffer>;
    /** When it expires, in milliseconds since 1970, where it is issued for a time. */
    #expires: number | undefined;
    /**
     * The name the configuration gives it, where it has one. It is shown wherever the bytes would
     * be, so it is never a part of the secret itself.
     */
    readonly name: string | undefined;

    /**
     * The secret `name` where there is a name, and one with no name where there is none, whose
     * bytes are a copy of `value`, as the Rust crate's `Secret::named_if` makes one.
     */
    constructor(value: Uint8Array, name?: string) {
        // A copy: `slice` of a Node `Buffer` is a view of the caller's memory.
        this.#value = new Uint8Array(value);
        this.name = name;
    }

    /** A secret with no name: a key made in this process, or one whose name would say nothing. */
    static of(value: Uint8Array): SecretBytes {
        return new SecretBytes(value);
    }

    /** The secret `name`, whose bytes are `value`. */
    static named(name: string, value: Uint8Array): SecretBytes {
        return new SecretBytes(value, name);
    }

    /**
     * The same secret, good until `at` and not from then on, as {@link Secret.withExpires} makes
     * one: when it expires is no secret, and the bytes are shown by its name alone.
     *
     * @throws {RangeError} where `at` is an Invalid Date, which is no instant
     */
    withExpires(at: Date): SecretBytes {
        const held = new SecretBytes(this.#value, this.name);
        held.#expires = instant(at);
        return held;
    }

    /** When it stops being good, where it is issued for a time. */
    get expires(): Date | undefined {
        return this.#expires === undefined ? undefined : new Date(this.#expires);
    }

    /**
     * Whether it is no longer good at `now`, that instant included. A secret issued for no time
     * never expires.
     *
     * @throws {RangeError} where `now` is an Invalid Date, which is no instant
     */
    expiredAt(now: Date): boolean {
        return expired(this.#expires, now);
    }

    /**
     * The bytes, for the code that uses them and nothing else. A copy, which the caller may wipe
     * once it is done with them.
     *
     * This is the only way out. Whatever is done with what it answers, writing it to a log
     * included, is done by a caller that wrote `expose`.
     */
    expose(): Uint8Array<ArrayBuffer> {
        return new Uint8Array(this.#value);
    }

    /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
    redacted(): string {
        return redaction(this.name);
    }

    /**
     * Whether `other` has the same name, the same expiry and the same bytes. Every byte is compared
     * whatever the first difference, so the time taken says nothing of where they differ.
     */
    sameAs(other: SecretBytes): boolean {
        return (
            this.name === other.name &&
            this.#expires === other.#expires &&
            same(this.#value, other.#value)
        );
    }

    /**
     * Whether `presented` is its bytes, compared as {@link same} compares them: in time that tells
     * neither where the two differ nor how long the bytes are. The name and the expiry are not
     * asked, since what was presented has neither.
     */
    matches(presented: Uint8Array): boolean {
        return same(this.#value, presented);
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

inspectedAsRedacted(SecretBytes);

/**
 * A value made from a secret's bytes, such as a key read from one, which is shown only as that
 * secret.
 *
 * Its string, its JSON and what Node's inspector prints are the redaction of the secret it holds,
 * which names that secret where it has a name, and the secret is held in a private field, so
 * nothing that walks the value's properties reaches it. Every class of the packages that holds a
 * key extends it, so a key is shown one way wherever it is held. The class that extends it says
 * what the bytes are, and lets them out only through a method of its own whose name starts with
 * `expose`, which reads them through {@link HoldsSecret.exposeSecret}.
 */
export abstract class HoldsSecret {
    readonly #secret: SecretBytes;

    protected constructor(secret: SecretBytes) {
        this.#secret = secret;
    }

    /** The name of the secret it was read from, where it has one. */
    name(): string | undefined {
        return this.#secret.name;
    }

    /** How it is shown wherever its bytes would be: the redaction of the secret it was read from. */
    redacted(): string {
        return this.#secret.redacted();
    }

    /** The redaction. */
    toString(): string {
        return this.redacted();
    }

    /** The redaction. */
    toJSON(): string {
        return this.redacted();
    }

    /** The secret it holds, for the class that extends it to read the bytes from, and nothing else. */
    protected exposeSecret(): SecretBytes {
        return this.#secret;
    }
}

inspectedAsRedacted(HoldsSecret);
