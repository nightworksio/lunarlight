/**
 * A signature algorithm, named as the Rust crate names it, with the names JWS (RFC 7518, section
 * 3.1; RFC 8037, section 3.1) and HTTP Message Signatures (RFC 9421) give it read and written by
 * {@link jwsNameOf}, {@link fromJws}, {@link httpNameOf} and {@link fromHttp}.
 *
 * The set is what JWS, HTTP Message Signatures, COSE and X.509 certificates sign with, so a token,
 * a signed request, a passkey and a certificate name their algorithm in it. An ECDSA signature is
 * `r` and `s` at the full length of the curve, one after the other, as JWS and HTTP Message
 * Signatures write it. An RSA-PSS signature is salted with as many bytes as its hash has, and
 * masked with MGF1 over the same hash. An ML-DSA signature (FIPS 204) is of the message itself,
 * with an empty context.
 *
 * Two are checked and never made, as {@link signs} says: RSA over SHA-1, which a TPM still attests
 * with, and ML-DSA, whose private keys are not read here. Neither has a JWS name, so no token can
 * ask for one; a caller that reads a COSE algorithm opts in to SHA-1 by accepting it.
 */
export type Algorithm = 'HmacSha256' | 'HmacSha384' | 'HmacSha512' | 'RsaPkcs1Sha256' | 'RsaPkcs1Sha384' | 'RsaPkcs1Sha512' | 'RsaPkcs1Sha1' | 'RsaPssSha256' | 'RsaPssSha384' | 'RsaPssSha512' | 'EcdsaP256Sha256' | 'EcdsaP256Sha384' | 'EcdsaP384Sha256' | 'EcdsaP384Sha384' | 'Ed25519' | 'MlDsa44' | 'MlDsa65' | 'MlDsa87';
/** An elliptic curve a key is on, by the name a JWK's `crv` gives it. */
export type Curve = 'P-256' | 'P-384';
/** The kind of key a signature is made or checked with, by its name in every language. */
export type KeyKind = 'shared' | 'rsa' | 'ec_p256' | 'ec_p384' | 'ed25519' | 'ml_dsa_44' | 'ml_dsa_65' | 'ml_dsa_87';
/**
 * A hash an algorithm signs over, as WebCrypto names it: SHA-1 for RSA over SHA-1, which is checked
 * and never made, and SHAKE256 for ML-DSA, which hashes the message itself with it.
 */
export type Hash = 'SHA-1' | 'SHA-256' | 'SHA-384' | 'SHA-512' | 'SHAKE256';
/** Every algorithm, in the order the Rust crate declares them. */
export declare const ALGORITHMS: readonly Algorithm[];
/** The kind of key `algorithm` signs and verifies with. */
export declare function keyOf(algorithm: Algorithm): KeyKind;
/**
 * The algorithm JWS names `name`. The names are compared as they are written, as RFC 7515 compares
 * them. `Ed25519` is read as well as `EdDSA`: RFC 9864 names the algorithm by its curve, where
 * `EdDSA` leaves the curve to the key.
 */
export declare function fromJws(name: string): Algorithm | undefined;
/**
 * The name JWS gives `algorithm` in a header's `alg` and a JWK's `alg` (RFC 7518, section 3.1;
 * RFC 8037, section 3.1), where it has one. ECDSA with the hash of the other curve, RSA over SHA-1
 * and ML-DSA have none, so no token is signed or checked with them.
 */
export declare function jwsNameOf(algorithm: Algorithm): string | undefined;
/**
 * The name `algorithm` is shown by: its JWS name, which every reader of a token knows, and one
 * without by the name COSE gives it, or as the ECDSA it is.
 */
export declare function nameOf(algorithm: Algorithm): string;
/**
 * The number COSE gives `algorithm` in a key's `alg` and a signature's header (RFC 9053, RFC 8812,
 * and RFC 9964 for ML-DSA), where it has one. ECDSA is named as a passkey names it, by
 * the hash: `-7` on P-256 and `-35` on P-384, each of which a key on the other curve does not fit.
 */
export declare function coseOf(algorithm: Algorithm): number | undefined;
/**
 * The algorithm COSE numbers `number`. The numbers RFC 9864 gives an algorithm by its curve are
 * read as well: `-9` for ECDSA on P-256 over SHA-256, `-51` on P-384 over SHA-384, and `-19` for
 * Ed25519.
 */
export declare function fromCose(number: number): Algorithm | undefined;
/**
 * Whether a signature is made under `algorithm` here, and not only checked: neither RSA over SHA-1,
 * which nothing new is signed with, nor ML-DSA, whose private keys are not read here, is made.
 */
export declare function signs(algorithm: Algorithm): boolean;
/**
 * The name HTTP Message Signatures give `algorithm` in a signature's `alg` parameter (RFC 9421,
 * section 6.2.2), where its registry has one.
 */
export declare function httpNameOf(algorithm: Algorithm): string | undefined;
/** The algorithm HTTP Message Signatures name `name`. */
export declare function fromHttp(name: string): Algorithm | undefined;
/** Whether a key of the kind `kind` is one `algorithm` takes. */
export declare function fits(algorithm: Algorithm, kind: KeyKind): boolean;
/**
 * The hash `algorithm` signs over; SHA-512 for Ed25519 and SHAKE256 for ML-DSA, which hash the
 * message on their own.
 */
export declare function hashOf(algorithm: Algorithm): Hash;
/** The bytes of one coordinate of a point, and of a private key, on `curve`. */
export declare function curveLength(curve: Curve): number;
/** The kind of a key on `curve`. */
export declare function kindOf(curve: Curve): KeyKind;
/** The curve of an elliptic curve key of the kind `kind`, and nothing for a key of another kind. */
export declare function curveOf(kind: KeyKind): Curve | undefined;
