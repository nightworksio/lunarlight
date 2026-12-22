/**
 * What is shown in place of a secret's value.
 *
 * One spelling for the whole of Lunarlight, so a reader of a log, a recorded exchange or an error's
 * detail learns one marker, and a scan for it finds every place a value was taken out.
 */
export declare const REDACTED = "[REDACTED]";
/**
 * What every redaction opens with, named or not: {@link REDACTED} without its closing bracket. It is
 * what a scan for a place a value was taken out looks for, and what a text already redacted is told
 * by, so a redactor outside this package recognises one without writing the marker out itself.
 */
export declare const REDACTED_PREFIX = "[REDACTED";
/**
 * The value of a stand-in ({@link Secret.standIn}): plain enough for every rule a credential is held
 * to (printable ASCII, no white space, a token of RFC 6750's `Bearer` and a field-value of RFC
 * 9110), and plainly no credential, so a request written with it is written as a real one is and
 * could reach nothing.
 */
export declare const STAND_IN = "stand-in";
/**
 * A secret's value, with the name its configuration gives it where it has one, and when it stops
 * being good where it is issued for a time.
 *
 * Its string, its JSON and what Node's inspector prints are its redaction, `[REDACTED]`, or
 * `[REDACTED:NAME]` where it has a name. The value is held in a private field, so nothing that
 * walks an object's properties reaches it: not `Object.entries`, not `structuredClone`, and not the
 * inspector told to show what is hidden or to pass over what a class says of itself. The value
 * leaves through {@link Secret.expose} and nothing else.
 */
export declare class Secret {
    #private;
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
    constructor(value: string, name?: string);
    /** A secret with no name: a key made in this process, or one whose name would say nothing. */
    static of(value: string): Secret;
    /** The secret `name`, whose value is `value`. */
    static named(name: string, value: string): Secret;
    /**
     * A stand-in for the secret `name`, for what writes a request it never sends, such as a dry run
     * or a preview: its value is {@link STAND_IN}, so a header written from it is held and sent as
     * one written from the real secret would be, where an empty value would leave a header that
     * cannot be written (`Bearer ` and nothing). It is shown by its name, as the real secret is.
     */
    static standIn(name: string): Secret;
    /**
     * The same secret, good until `at` and not from then on: a credential issued for a time, such as
     * a token minted for an hour. The instant is no secret, and {@link Secret.expires} answers it,
     * but the secret is shown by its name alone, as every secret is. A redactor holds the value until
     * a while after it, and the caller that sends the value asks {@link Secret.expiredAt} whether to
     * renew it first, at the instant its clock tells.
     *
     * @throws {RangeError} where `at` is an Invalid Date, which is no instant
     */
    withExpires(at: Date): Secret;
    /** When it stops being good, where it was issued for a time: a copy, which the caller may change. */
    get expires(): Date | undefined;
    /**
     * Whether it is no longer good at `now`: from the instant it expires on, that instant included,
     * as a token valid until a time is refused at it. A secret issued for no time never expires.
     *
     * @throws {RangeError} where `now` is an Invalid Date, which is no instant
     */
    expiredAt(now: Date): boolean;
    /**
     * The value, for the code that sends it and nothing else.
     *
     * This is the only way out. Whatever is done with what it answers, writing it to a log
     * included, is done by a caller that wrote `expose`.
     */
    expose(): string;
    /** How it is shown wherever a value would be: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
    redacted(): string;
    /**
     * Whether `other` has the same name, the same expiry and the same value. Every byte of the values
     * is compared whatever the first difference, so the time taken says nothing of where they differ.
     */
    sameAs(other: Secret): boolean;
    /**
     * Whether `presented`, such as a token that came with a request, is the value as UTF-8, compared
     * as {@link same} compares them: in time that tells neither where the two differ nor how long
     * the value is. The name and the expiry are not asked, since what was presented has neither.
     */
    matches(presented: Uint8Array): boolean;
    /** The redaction. */
    toString(): string;
    /** The redaction. */
    toJSON(): string;
}
/**
 * How a secret named `name` is shown: `[REDACTED:NAME]`, with the name as it is, or `[REDACTED]`
 * where it has no name. It is what {@link Secret.redacted} answers, for a caller that writes a
 * redaction by a name it holds no secret of.
 */
export declare function redaction(name: string | undefined): string;
/**
 * Whether a secret that expires at `expires`, in milliseconds since 1970, is no longer good at
 * `now`, that instant included. One issued for no time never expires.
 *
 * @throws {RangeError} where `now` is an Invalid Date, which is no instant
 */
export declare function expired(expires: number | undefined, now: Date): boolean;
/**
 * The milliseconds since 1970 of `at`.
 *
 * @throws {RangeError} where `at` is an Invalid Date, which is no instant
 */
export declare function instant(at: Date): number;
/**
 * Whether `presented` is `held`, in time that says nothing of either but the length presented: a
 * credential that came with a request, compared with the one kept, as the Rust crate's `same`
 * compares them.
 *
 * Every byte presented is compared with a byte held, the held ones taken in turn and from the first
 * again once they run out, whatever the first difference. So the time taken follows the length
 * presented, which its sender knows already, and tells neither where the two differ nor how long
 * the held one is.
 */
export declare function same(held: Uint8Array, presented: Uint8Array): boolean;
/**
 * Makes what Node's inspector prints for an instance of `type` its redaction. It is set on the
 * prototype rather than written in the class, since a declaration file cannot name a member whose
 * name is a symbol made at run time. A package's own type that shows itself as `redacted()` is
 * inspected through it too.
 */
export declare function inspectedAsRedacted(type: {
    readonly prototype: {
        redacted(): string;
    };
}): void;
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
export declare function inspectedAs<T>(type: {
    readonly prototype: T;
}, name: string, view: (value: T) => object): void;
