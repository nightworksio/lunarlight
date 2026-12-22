import { type Bytes } from '../../bytes/src/index.ts';
import { type Algorithm } from './algorithm.ts';
import type { Verify } from './jws.ts';
import { PublicKey } from './public.ts';
export { FIRST_SECOND, LAST_SECOND, MOST_COMMON_NAME, MadeError, type MadeReason, Named, type Purpose, type PublicOf, SelfSigned, } from './x509/made.ts';
/**
 * The most bytes a certificate is read from: room for one that carries the longest ML-DSA key and
 * is signed by another, near 7.5 KiB, twice.
 */
export declare const MOST_CERTIFICATE_BYTES: number;
/** The most certificates a chain holds, a root at its end included. */
export declare const MOST_CHAIN = 10;
/** The most extensions a certificate carries, and the most attributes a name holds. */
export declare const MOST_PARTS = 64;
/**
 * How a certificate is read: `lenient` by default, as RFC 5280 asks of a reader, so that a negative
 * serial number and ECDSA named with a `NULL` parameter, which some authenticators write and
 * neither of which changes what a certificate says, are read; `strict` refuses the first as
 * `negative_serial` and the second as `null_parameters`.
 */
export type Reading = 'lenient' | 'strict';
/** Why a certificate is not read, by its name in every language. */
export type X509Reason = 'too_large' | 'malformed' | 'unreadable_key' | 'negative_serial' | 'null_parameters';
/**
 * Why a certificate is not read: `too_large` past {@link MOST_CERTIFICATE_BYTES} or
 * {@link MOST_PARTS}; `unreadable_key` where its key is not one that is read here; `malformed`
 * where it is not one certificate as the module says; and, read strictly, `negative_serial` and
 * `null_parameters`.
 */
export declare class X509Error extends Error {
    readonly name = "X509Error";
    /** Why, by the name a vector expects. */
    readonly kind: X509Reason;
    constructor(kind: X509Reason);
}
/** Why a chain does not vouch for its key, by its name in every language. */
export type ChainReason = 'empty' | 'too_long' | 'critical_extension' | 'out_of_date' | 'unlinked' | 'not_an_authority' | 'path_too_long' | 'unaccepted_algorithm' | 'unsigned' | 'no_root';
/** Why a chain does not vouch for its key, by the first rule it breaks. */
export declare class ChainError extends Error {
    readonly name = "ChainError";
    /** Why, by the name a vector expects. */
    readonly kind: ChainReason;
    constructor(kind: ChainReason);
}
/** One attribute of a name: its type and its value. */
export declare class Attribute {
    #private;
    constructor(oid: string, tag: number, value: Bytes);
    /** The attribute's type, as dotted decimal, `2.5.4.3` for a common name. */
    oid(): string;
    /** The tag the value is written under. */
    tag(): number;
    /** The value's content, as it is written, a copy. */
    value(): Bytes;
    /** The value as text, where it is a `UTF8String`, a `PrintableString` or an `IA5String` that holds text. */
    text(): string | undefined;
}
/** A name, an issuer's or a subject's: the bytes it is written as, which one name is matched to another by, and the attributes it holds. */
export declare class Name {
    #private;
    private constructor();
    /** The name whose `SEQUENCE` is `der`, and has the content `content`. */
    static read(der: Bytes, content: Bytes): Name | undefined;
    /** The name as it is written, a `SEQUENCE` of sets of attributes, a copy. */
    der(): Bytes;
    /** Every attribute of the name, in the order it is written. */
    attributes(): readonly Attribute[];
    /** The text of the first attribute of the type `oid`, where it is text. */
    text(oid: string): string | undefined;
    /** Whether the name holds no attribute. */
    isEmpty(): boolean;
    /** Whether `other` is written as the same bytes. */
    is(other: Name): boolean;
}
/** One extension of a certificate: its type, whether it is critical, and the bytes of its value. */
export declare class Extension {
    #private;
    constructor(oid: string, critical: boolean, value: Bytes);
    /** The extension's type, as dotted decimal. */
    oid(): string;
    /** Whether a reader that does not understand it must refuse the certificate. */
    critical(): boolean;
    /** The DER the extension's `OCTET STRING` holds, a copy. */
    value(): Bytes;
}
/** What a certificate's basic constraints say: whether it is an authority, and how many authorities it may sign below it. */
export declare class BasicConstraints {
    #private;
    constructor(authority: boolean, longest: number | undefined);
    /** Whether the certificate is an authority's. */
    authority(): boolean;
    /** The most authorities that may stand between it and a key's own certificate, where it limits them. */
    longestPath(): number | undefined;
}
/** A certificate, read. */
export declare class Certificate {
    #private;
    private constructor();
    /**
     * The certificate `der` is, alone, read as `reading` says, leniently unless it says otherwise.
     * It throws an {@link X509Error} of `too_large` past {@link MOST_CERTIFICATE_BYTES} or
     * {@link MOST_PARTS}; of `unreadable_key` where its key is not one that is read here; of
     * `malformed` where it is not one certificate as the module says; and, read strictly, of
     * `negative_serial` and `null_parameters`, each asked where the part it is about is read, once
     * that part is otherwise well written.
     */
    static read(der: Bytes, reading?: Reading): Certificate;
    /** The certificate as it was read, a copy. */
    der(): Bytes;
    /** Its version: 1 or 3. */
    version(): number;
    /**
     * Its serial number's magnitude, unsigned and big-endian, in the fewest bytes, a copy: the number
     * itself unless it is negative.
     */
    serial(): Bytes;
    /** Whether its serial number is negative, which a lenient reading takes. */
    negativeSerial(): boolean;
    /** The name of the authority that issued it. */
    issuer(): Name;
    /** The name of whom it is for. */
    subject(): Name;
    /** The first second it holds, in seconds since the Unix epoch. */
    notBefore(): number;
    /**
     * The last second it holds, in seconds since the Unix epoch: the last second of the year 9999
     * for a certificate that RFC 5280 gives no end.
     */
    notAfter(): number;
    /**
     * Whether it holds within the second `now` is in, both of its dates included: at no moment a
     * timestamp does not hold, such as an Invalid Date's.
     */
    holdsAt(now: Date): boolean;
    /** The key it is for. */
    key(): PublicKey;
    /** Every extension it carries, in the order it writes them. */
    extensions(): readonly Extension[];
    /** The extension of the type `oid`, where it carries one. */
    extension(oid: string): Extension | undefined;
    /** Its basic constraints, where it carries them. */
    basicConstraints(): BasicConstraints | undefined;
    /** Whether its key may sign certificates: where it says what its key may do, it says this. */
    maySignCertificates(): boolean;
    /** The purposes its extended key usage names, as dotted decimal, where it carries one. */
    purposes(): readonly string[] | undefined;
    /** The algorithm a certificate signed by `key` is signed under, where its name and that key make one. */
    signedWith(key: PublicKey): Algorithm | undefined;
    /** Whether every extension it marks critical is one understood here. */
    understood(): boolean;
    /** What a certificate shows of itself: whom it is for and who issued it. */
    toString(): string;
}
/**
 * The algorithms a chain is checked under unless the caller says otherwise: every one a certificate
 * is signed under, but RSA over SHA-1, whose collisions are made to order.
 */
export declare const ACCEPTED: readonly Algorithm[];
/** How a chain is checked: to which roots, at what moment, under which algorithms, and whether the key's own certificate is held to its dates. */
export declare class Check {
    #private;
    /** A check to `roots` at `now`, under {@link ACCEPTED}, with every certificate held to its dates. */
    constructor(roots: readonly Certificate[], now: Date, accepted?: readonly Algorithm[], keysDates?: boolean);
    /** The same check under the algorithms `accepted` alone: RSA over SHA-1 among them, for a chain an old authenticator carries. */
    accepting(accepted: readonly Algorithm[]): Check;
    /** The same check, with the dates of the key's own certificate set aside, which the device that made the key wrote. */
    ignoringTheKeysDates(): Check;
    /**
     * That `chain`, the key's own certificate first, vouches for its key, as `verify` checks its
     * signatures. It throws the {@link ChainError} of the first rule of the module it breaks.
     */
    verify(verify: Verify, chain: readonly Certificate[]): Promise<void>;
}
