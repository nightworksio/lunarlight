import { type Bytes } from '../../../bytes/src/index.ts';
import { type Algorithm } from '../algorithm.ts';
import type { Sign } from '../jws.ts';
import type { PrivateKey } from '../private.ts';
import type { PublicKey } from '../public.ts';
import { Certificate } from '../x509.ts';
/** The first second a certificate's date is written for: `00000101000000Z`. */
export declare const FIRST_SECOND = -62167219200;
/** The last second a certificate's date is written for: `99991231235959Z`, which RFC 5280 gives a certificate with no end. */
export declare const LAST_SECOND = 253402300799;
/** The most characters of a common name (RFC 5280's `ub-common-name`). */
export declare const MOST_COMMON_NAME = 64;
/** Why a certificate is not made, by its name in every language. */
export type MadeReason = 'no_name' | 'name' | 'common_name' | 'dates' | 'algorithm';
/**
 * Why a certificate is not made: `no_name`, `name`, `common_name`, `dates` or `algorithm`. A
 * certificate too large to be read is refused with the {@link X509Error} `too_large`, and a key
 * the implementation of the ports refuses with its `CryptoError`.
 */
export declare class MadeError extends Error {
    readonly name = "MadeError";
    /** Why, by the name a vector expects. */
    readonly kind: MadeReason;
    constructor(kind: MadeReason);
}
/** A purpose a certificate's key is for, which its extended key usage names. */
export type Purpose = 'server' | 'client';
/**
 * The public half of a private key, as an implementation of the ports works it out, such as
 * `publicOf` of `@nightworksio/lunarlight-crypto-rustcrypto`.
 */
export type PublicOf = (key: PrivateKey) => Promise<PublicKey>;
/** A name a certificate is made out to: a host's name in DNS, or an address. */
export declare class Named {
    #private;
    private constructor();
    /**
     * The host's name `name`: at most 253 bytes of labels joined by dots, each of one to 63
     * letters, digits and hyphens that neither starts nor ends with a hyphen, the first of them `*`
     * alone where at least one label follows it, and the last of them no number. It is kept as it
     * is written. It throws the {@link MadeError} `name` where it is not one: a name in another
     * script is written as its A-labels, a name ends without a dot, and an address is
     * {@link Named.address}, since a client matches an address only against an address.
     */
    static dns(name: string): Named;
    /**
     * The address whose bytes are `octets`, four of IPv4 or sixteen of IPv6, written as an
     * `iPAddress`. It throws the {@link MadeError} `name` for bytes of another length, which are no
     * address.
     */
    static address(octets: Bytes): Named;
}
/**
 * A certificate to be made, signed by its own key: the names and addresses it is made out to, its
 * common name, the dates it holds between, the purposes of its key and the algorithm it is signed
 * under. What is written is fixed by what is asked, so every implementation writes the same bytes
 * for the same key, names and dates, as the Rust crate's `SelfSigned` says byte by byte: version
 * 3; a serial number of 20 bytes from the SHA-256 of the key, the subject, the validity and the
 * extensions, its first bit cleared and its second set; the issuer and the subject the common name
 * given, or the first name in DNS that fits in 64 characters, or empty with the names marked
 * critical; the dates as `UTCTime` from 1950 to 2049 and `GeneralizedTime` otherwise, from the
 * Unix epoch to `99991231235959Z` by default, since nothing renews a certificate that is pinned;
 * and the extensions: no authority, critical; a digital signature and, for RSA, a key's
 * encipherment, critical; the purposes, a server's by default; the names in their order; and the
 * key's identifier, the first 20 bytes of the SHA-256 of its `BIT STRING`'s bytes, as RFC 7093's
 * first method derives one.
 */
export declare class SelfSigned {
    #private;
    private constructor();
    /**
     * A certificate made out to `names`, in their order, for a server, holding from the Unix epoch
     * to {@link LAST_SECOND}. It throws the {@link MadeError} `no_name` where `names` is empty.
     */
    static of(names: readonly Named[]): SelfSigned;
    /**
     * The same certificate, of the common name `name`. It throws the {@link MadeError}
     * `common_name` where it is empty, longer than {@link MOST_COMMON_NAME} characters, or holds a
     * control character.
     */
    withCommonName(name: string): SelfSigned;
    /**
     * The same certificate, holding from the second `notBefore` to the second `notAfter`, both
     * included, each in whole seconds since the Unix epoch. It throws the {@link MadeError} `dates`
     * where either is not a whole second from {@link FIRST_SECOND} to {@link LAST_SECOND}, or the
     * first is after the last.
     */
    holding(notBefore: number, notAfter: number): SelfSigned;
    /** The same certificate, its key for `purposes`, and for no purpose named where they are none. */
    forPurposes(purposes: readonly Purpose[]): SelfSigned;
    /**
     * The same certificate, signed under `algorithm`, which must fit the key it is signed with and
     * be one a certificate is signed under here: RSASSA-PKCS1-v1_5 over SHA-256, SHA-384 or
     * SHA-512, ECDSA over either hash, or Ed25519.
     */
    signedUnder(algorithm: Algorithm): SelfSigned;
    /**
     * The certificate, signed by `sign` with `key`, which it is made for: its public half is the
     * one `publicOf` works out. It throws the {@link MadeError} `algorithm` where the algorithm
     * does not fit the key or is not one a certificate is signed under here, the `CryptoError` of
     * `publicOf` or `sign` where either refuses the key, and the {@link X509Error} `too_large`
     * where the certificate would be larger than one is read. The signed part alone is held to that
     * size before `sign` is asked to sign it, so a signed part that fits can still make a
     * certificate the signature and its algorithm take past the size, which is then refused as it
     * is read.
     */
    sign(sign: Sign, publicOf: PublicOf, key: PrivateKey): Promise<Certificate>;
}
