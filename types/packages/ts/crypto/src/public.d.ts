import { type Bytes } from '../../bytes/src/index.ts';
import { Limits } from '../../cbor/src/index.ts';
import { type Algorithm, type Curve, type KeyKind } from './algorithm.ts';
import { Reader } from './der.ts';
/** The bytes of an Ed25519 public key. */
export declare const ED25519_LENGTH = 32;
/** The bytes of an ML-DSA-44 public key (FIPS 204, section 4). */
export declare const ML_DSA_44_LENGTH = 1312;
/** The bytes of an ML-DSA-65 public key. */
export declare const ML_DSA_65_LENGTH = 1952;
/** The bytes of an ML-DSA-87 public key. */
export declare const ML_DSA_87_LENGTH = 2592;
/**
 * The most bytes an RSA modulus is read with: 16384 bits, twice what any library signs with. A
 * longer one is refused before any arithmetic is asked of it.
 */
export declare const MOST_RSA_BYTES = 2048;
/** The fewest bits of an RSA modulus a signature is made or checked with: RFC 7518 asks for 2048 at least, in section 3.3. */
export declare const FEWEST_RSA_BITS = 2048;
/**
 * The most bits of an RSA modulus a signature is made or checked with. Every bit more is work for
 * whoever checks a signature, and no library signs with more.
 */
export declare const MOST_RSA_BITS = 8192;
/** The most bytes of DER a key is read from. An RSA private key of the longest modulus fits several times over. */
export declare const MOST_KEY_BYTES: number;
/**
 * The most bytes of text a key is read from: a PEM block or a JWK. Twice {@link MOST_KEY_BYTES},
 * because base64 takes a third more room than the bytes it holds, and its lines more, so that every
 * key that is read as DER is read again from the PEM it is written as.
 */
export declare const MOST_TEXT_BYTES: number;
/**
 * The numbers a public key is, for the implementation that checks signatures with it: an Ed25519
 * key's 32 bytes; an RSA key's modulus and public exponent, each big-endian without leading zeros;
 * an elliptic curve key's point, `0x04` and then `x` and `y` at the full length of the curve; or an
 * ML-DSA key as FIPS 204 encodes it, of the parameter set its kind names.
 */
export type Material = {
    readonly kind: 'ed25519';
    readonly key: Bytes;
} | {
    readonly kind: 'rsa';
    readonly modulus: Bytes;
    readonly exponent: Bytes;
} | {
    readonly kind: 'ec';
    readonly curve: Curve;
    readonly point: Bytes;
} | {
    readonly kind: 'ml_dsa';
    readonly parameters: KeyKind;
    readonly key: Bytes;
};
/** The curve the content of an object identifier names. */
export declare function curveOfOid(content: Bytes): Curve;
/** The content of the object identifier of `curve`. */
export declare function oidOf(curve: Curve): Bytes;
/**
 * A public key: what checks a signature, and what is published so that others can.
 *
 * It is read from a `SubjectPublicKeyInfo`, an RSA key's PKCS#1, either of those in PEM, a JWK
 * ({@link Jwk}) or a COSE key ({@link PublicKey.fromCose}), and it is written back as each of them
 * but the last. Two keys are {@link PublicKey.equals} where they are the same key, however each was
 * written. An ML-DSA key has no JWK here, as JWS names no algorithm of it.
 */
export declare class PublicKey {
    #private;
    private constructor();
    /**
     * The ML-DSA key of the kind `kind` that FIPS 204 encodes as `key`; refused as `unsupported`
     * where `kind` is not one of ML-DSA's, and as `invalid` where `key` is not as long as a key of
     * it.
     */
    static mlDsa(kind: KeyKind, key: Bytes): PublicKey;
    /**
     * The key of the `COSE_Key` (RFC 9052, section 7) that `bytes` start with, in CTAP2's canonical
     * CBOR, with the algorithm its `alg` names and how many bytes it takes: what follows it, such
     * as an authenticator's extensions, is the caller's.
     *
     * The keys read are `EC2` on P-256 and P-384, `OKP` on Ed25519, `RSA` and `AKP` for ML-DSA,
     * each with an `alg` that fits it, required here: a signature is checked under the algorithm
     * the key names. Every coordinate is as long as its curve's, a point with one coordinate is
     * `unsupported`, and a key with a private part is `invalid`; a label not read here is passed
     * over. The bytes are read within {@link COSE_KEY_LIMITS}: the CBOR reader's own bounds, the key
     * nested at most two deep and in at most 64 items.
     *
     * It throws a `KeyError` of `too_large` past those bounds; `encoding` where the bytes are not
     * canonical CBOR, or not a map with a `kty`, an `alg` and each member its type needs, each of
     * its type; `unsupported` for a type, a curve or an algorithm not read here; and `invalid` where
     * the algorithm does not fit the key or a value is not as long as the key's are.
     */
    static fromCose(bytes: Bytes): CoseKey;
    /** The Ed25519 key whose 32 bytes are `key`; refused as `invalid` where it is not 32 bytes long. */
    static ed25519(key: Bytes): PublicKey;
    /**
     * The RSA key of the big-endian `modulus` and public `exponent`. Leading zero bytes add nothing
     * to either and are taken off, so a key padded with zeros is the same key and no longer than it
     * is. It is refused as `too_large` where the modulus is longer than {@link MOST_RSA_BYTES}, and
     * as `invalid` where either is zero or the exponent is longer than the modulus.
     */
    static rsa(modulus: Bytes, exponent: Bytes): PublicKey;
    /**
     * The key on `curve` whose point is `point`, with both of its coordinates. Whether the point is
     * on the curve is for the implementation that checks a signature with it to judge. It is
     * refused as `unsupported` where the point is written with one coordinate, and as `invalid`
     * where it is not as long as a point on the curve.
     */
    static ec(curve: Curve, point: Bytes): PublicKey;
    /**
     * The key a DER `SubjectPublicKeyInfo` holds (RFC 5280, section 4.1.2.7): what `openssl pkey
     * -pubout` writes, and what an ActivityPub actor publishes.
     */
    static fromSpki(der: Bytes): PublicKey;
    /**
     * The key of the kind `kind` whose bytes are `raw`, in the form a key of the kind is carried in
     * where nothing around it names its type, as a peer hands one over beside the kind it says, and
     * as a JWK's or a COSE key's members hold it: an Ed25519 key's 32 bytes, an EC key's point with
     * both of its coordinates, an RSA key's PKCS#1 `RSAPublicKey`, and an ML-DSA key as FIPS 204
     * encodes it. Each is read as {@link PublicKey.ed25519}, {@link PublicKey.ec},
     * {@link PublicKey.fromPkcs1} and {@link PublicKey.mlDsa} read it, and a shared secret, which is
     * no public key, is refused as `unsupported`: a `SharedKey` holds one.
     */
    static raw(kind: KeyKind, raw: Bytes): PublicKey;
    /** The RSA key a DER PKCS#1 `RSAPublicKey` holds (RFC 8017, appendix A.1.1). */
    static fromPkcs1(der: Bytes): PublicKey;
    /**
     * The key the one PEM block `text` holds: a `PUBLIC KEY`, which is a `SubjectPublicKeyInfo`, or
     * an `RSA PUBLIC KEY`, which is PKCS#1.
     */
    static fromPem(text: string): PublicKey;
    /** The kind of the key. */
    kind(): KeyKind;
    /** How many bits the key has: an RSA key's modulus, counted from its first bit that is set, or its curve's. */
    bits(): number;
    /**
     * Whether a signature is made or checked with the key at all: an RSA key is taken where its
     * modulus is odd and of {@link FEWEST_RSA_BITS} to {@link MOST_RSA_BITS} bits, and its exponent
     * odd, above 1 and at most 2^33 - 1. A key of another kind holds to no bound here.
     *
     * A key that is read is not therefore one to check with: an even modulus is no RSA key, an
     * exponent of 1 makes everything its own signature, and a short key is forged. A caller tells
     * such a key from a signature that does not hold by asking this before there is one.
     */
    takes(): boolean;
    /**
     * Whether a signature is made or checked with the key, as {@link PublicKey.takes} says, with
     * RSA keys of `fewestBits` bits and more: a rule about key sizes is the caller's, one that has
     * promised to take what another verifier takes.
     */
    takesFrom(fewestBits: number): boolean;
    /** The numbers the key is, each a copy. */
    material(): Material;
    /** Whether `other` is the same key, however each was written. */
    equals(other: PublicKey): boolean;
    /** The key as a DER `SubjectPublicKeyInfo`. */
    toSpki(): Bytes;
    /** An RSA key as a DER PKCS#1 `RSAPublicKey`, and nothing for a key of another kind, which has no such form. */
    toPkcs1(): Bytes | undefined;
    /** The key as a `PUBLIC KEY` PEM block, its `SubjectPublicKeyInfo` in lines of 64 characters. */
    toPem(): string;
    /**
     * The key as a JWK with the members its type requires and no other, in the order of their names
     * and with no white space. That is the text RFC 7638 hashes for the key's thumbprint, so the
     * SHA-256 of this text, in base64url, is the key's JWK thumbprint, however the key was written.
     * An ML-DSA key has none, which JWS gives no form.
     */
    toJwk(): string | undefined;
    /** The kind of the key and its size, which is what tells two keys apart in a log. */
    toString(): string;
}
/** Refuses a key whose bytes are not written as its structure is. */
export declare function encoding(): never;
/** Refuses a text that is not one PEM block of a key. */
export declare function notArmoured(): never;
/** Refuses a structure that `reader` has not read to its end. */
export declare function ended(reader: Reader): void;
/** Whether a key of the kind `kind` is an ML-DSA key. */
export declare function isMlDsa(kind: KeyKind): boolean;
/** A public key read from a `COSE_Key`, with the algorithm it is for and the bytes it was read from. */
export declare class CoseKey {
    #private;
    constructor(key: PublicKey, algorithm: Algorithm, length: number);
    /** The key. */
    key(): PublicKey;
    /** The algorithm the key is for, which fits it. */
    algorithm(): Algorithm;
    /** The bytes the key was read from, from the start of what was handed over: where what follows it begins. */
    length(): number;
}
/**
 * The bounds a `COSE_Key` is read within, {@link PublicKey.fromCose}'s: a reader that finds where a
 * key ends, or reads one member of it before the key itself, such as an authenticator's data, holds
 * it to the same ones, so that no key is read whole by one and refused by the other.
 */
export declare const COSE_KEY_LIMITS: Limits;
