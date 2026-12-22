import { type Bytes } from '../../bytes/src/index.ts';
import { HoldsSecret, Secret, SecretBytes } from '../../secret/src/index.ts';
import { type Curve, type KeyKind } from './algorithm.ts';
/** The bytes of an Ed25519 private key, its seed. */
export declare const ED25519_SEED_LENGTH = 32;
/**
 * A private key, which signs.
 *
 * It is held as PKCS#8 DER (RFC 5958), the one form every library reads a key of each kind from,
 * in a `SecretBytes`: its string, its JSON and what Node's inspector prints show the secret's name
 * and never its bytes, and nothing that walks its properties reaches them. An RSA key written as
 * PKCS#1, an EC key written as SEC1, and a key read from a JWK, are written into PKCS#8 as they are
 * read, so whatever signs with it reads one form. A key that cannot be read is refused when it is
 * made, so one that is held can be signed with.
 */
export declare class PrivateKey extends HoldsSecret {
    #private;
    private constructor();
    /**
     * The key the one PEM block in `text` holds: a `PRIVATE KEY`, which is PKCS#8, an `RSA PRIVATE
     * KEY`, which is PKCS#1, or an `EC PRIVATE KEY`, which is SEC1. It is named after the secret.
     * An encrypted key is refused: its block has headers, or is an `ENCRYPTED PRIVATE KEY`, and the
     * password is the caller's to apply.
     */
    static fromPem(text: Secret): PrivateKey;
    /**
     * The key the DER PKCS#8 `PrivateKeyInfo` or `OneAsymmetricKey` in `der` holds (RFC 5958): an
     * RSA key, an EC key on P-256 or P-384, or an Ed25519 key (RFC 8410). It is named after the
     * secret.
     */
    static fromPkcs8(der: SecretBytes): PrivateKey;
    /**
     * The RSA key the DER PKCS#1 `RSAPrivateKey` in `der` holds (RFC 8017, appendix A.1.2), which
     * is how some services hand out a key they made. It is named after the secret.
     */
    static fromPkcs1(der: SecretBytes): PrivateKey;
    /**
     * The elliptic curve key the DER SEC1 `ECPrivateKey` in `der` holds (RFC 5915), on P-256 or
     * P-384, which is how OpenSSL writes a key it makes with `ecparam`. It is named after the
     * secret. The structure has to name its curve: outside PKCS#8 nothing else says which one the
     * key is on.
     */
    static fromSec1(der: SecretBytes): PrivateKey;
    /**
     * The RSA key of the big-endian numbers of a PKCS#1 key, in its order: the modulus, the public
     * and private exponents, the two primes, the exponents modulo each prime less one, and the
     * inverse of the second prime modulo the first. For {@link Jwk}.
     */
    static rsaNumbers(numbers: readonly Bytes[], name: string | undefined): PrivateKey;
    /**
     * The key on `curve` whose private value is `secret` and whose public point is `point`, written
     * as RFC 5915 writes it, in PKCS#8. For {@link Jwk}.
     */
    static ec(curve: Curve, secret: Bytes, point: Bytes, name: string | undefined): PrivateKey;
    /** The Ed25519 key whose seed is `seed`, written as RFC 8410 writes it. For {@link Jwk}. */
    static ed25519(seed: Bytes, name: string | undefined): PrivateKey;
    /** The kind of the key. */
    kind(): KeyKind;
    /**
     * The key as PKCS#8 DER, for the code that signs with it and nothing else: whatever reads the
     * bytes says so by calling this. It is a copy, which the caller may wipe once it has signed.
     */
    exposePkcs8(): Bytes;
    /**
     * The public point an EC key carries beside its private value, as RFC 5915 tags it `[1]`, and
     * nothing where it carries none or is a key of another kind. It was read as a point on the
     * key's curve when the key was, so it is one. For a VAPID key.
     */
    ecPoint(): Bytes | undefined;
    /** The key as a `PRIVATE KEY` PEM block, a secret named as the key is. */
    toPem(): Secret;
}
/**
 * A secret both sides hold: what an HMAC is keyed with and a value is sealed under. It is held in
 * a `SecretBytes`, and every showing of it is the redaction of the secret it was read from.
 */
export declare class SharedKey extends HoldsSecret {
    private constructor();
    /**
     * The key whose bytes are `secret`'s, named after it; refused as `invalid` where there are
     * none: an HMAC under no key is one anybody can make.
     */
    static of(secret: SecretBytes): SharedKey;
    /** The key whose bytes are those of the text `secret` holds, as a webhook's signing secret is written. */
    static fromText(secret: Secret): SharedKey;
    /** The key's bytes, for the code that signs with them and nothing else. A copy. */
    exposeBytes(): Bytes;
}
