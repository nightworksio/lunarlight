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
export declare class SecretBytes {
    #private;
    /**
     * The name the configuration gives it, where it has one. It is shown wherever the bytes would
     * be, so it is never a part of the secret itself.
     */
    readonly name: string | undefined;
    /**
     * The secret `name` where there is a name, and one with no name where there is none, whose
     * bytes are a copy of `value`, as the Rust crate's `Secret::named_if` makes one.
     */
    constructor(value: Uint8Array, name?: string);
    /** A secret with no name: a key made in this process, or one whose name would say nothing. */
    static of(value: Uint8Array): SecretBytes;
    /** The secret `name`, whose bytes are `value`. */
    static named(name: string, value: Uint8Array): SecretBytes;
    /**
     * The same secret, good until `at` and not from then on, as {@link Secret.withExpires} makes
     * one: when it expires is no secret, and the bytes are shown by its name alone.
     *
     * @throws {RangeError} where `at` is an Invalid Date, which is no instant
     */
    withExpires(at: Date): SecretBytes;
    /** When it stops being good, where it is issued for a time. */
    get expires(): Date | undefined;
    /**
     * Whether it is no longer good at `now`, that instant included. A secret issued for no time
     * never expires.
     *
     * @throws {RangeError} where `now` is an Invalid Date, which is no instant
     */
    expiredAt(now: Date): boolean;
    /**
     * The bytes, for the code that uses them and nothing else. A copy, which the caller may wipe
     * once it is done with them.
     *
     * This is the only way out. Whatever is done with what it answers, writing it to a log
     * included, is done by a caller that wrote `expose`.
     */
    expose(): Uint8Array<ArrayBuffer>;
    /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
    redacted(): string;
    /**
     * Whether `other` has the same name, the same expiry and the same bytes. Every byte is compared
     * whatever the first difference, so the time taken says nothing of where they differ.
     */
    sameAs(other: SecretBytes): boolean;
    /**
     * Whether `presented` is its bytes, compared as {@link same} compares them: in time that tells
     * neither where the two differ nor how long the bytes are. The name and the expiry are not
     * asked, since what was presented has neither.
     */
    matches(presented: Uint8Array): boolean;
    /** The redaction. */
    toString(): string;
    /** The redaction. */
    toJSON(): string;
}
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
export declare abstract class HoldsSecret {
    #private;
    protected constructor(secret: SecretBytes);
    /** The name of the secret it was read from, where it has one. */
    name(): string | undefined;
    /** How it is shown wherever its bytes would be: the redaction of the secret it was read from. */
    redacted(): string;
    /** The redaction. */
    toString(): string;
    /** The redaction. */
    toJSON(): string;
    /** The secret it holds, for the class that extends it to read the bytes from, and nothing else. */
    protected exposeSecret(): SecretBytes;
}
