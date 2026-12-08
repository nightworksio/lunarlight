// The signature algorithms, by the names the Rust crate, JWS and HTTP Message Signatures give them,
// and the kinds of key each one takes.

/**
 * A signature algorithm, named as the Rust crate names it, with the names JWS (RFC 7518, section
 * 3.1; RFC 8037, section 3.1) and HTTP Message Signatures (RFC 9421) give it read and written by
 * {@link jwsNameOf}, {@link fromJws}, {@link httpNameOf} and {@link fromHttp}.
 *
 * The set is what JWS and HTTP Message Signatures sign with, so a token and a signed request name
 * their algorithm in it. An ECDSA signature is `r` and `s` at the full length of the curve, one
 * after the other, as both of those write it. An RSA-PSS signature is salted with as many bytes as
 * its hash has, and masked with MGF1 over the same hash.
 */
export type Algorithm =
    | 'HmacSha256'
    | 'HmacSha384'
    | 'HmacSha512'
    | 'RsaPkcs1Sha256'
    | 'RsaPkcs1Sha384'
    | 'RsaPkcs1Sha512'
    | 'RsaPssSha256'
    | 'RsaPssSha384'
    | 'RsaPssSha512'
    | 'EcdsaP256Sha256'
    | 'EcdsaP384Sha384'
    | 'Ed25519';

/** An elliptic curve a key is on, by the name a JWK's `crv` gives it. */
export type Curve = 'P-256' | 'P-384';

/** The kind of key a signature is made or checked with, by its name in every language. */
export type KeyKind = 'shared' | 'rsa' | 'ec_p256' | 'ec_p384' | 'ed25519';

/** A hash an algorithm signs over, as WebCrypto names it. */
export type Hash = 'SHA-256' | 'SHA-384' | 'SHA-512';

/** What each algorithm is: its key, its names in JWS and in HTTP Message Signatures, and its hash. */
const TABLE: Readonly<Record<Algorithm, readonly [KeyKind, string, string | undefined, Hash]>> = {
    HmacSha256: ['shared', 'HS256', 'hmac-sha256', 'SHA-256'],
    HmacSha384: ['shared', 'HS384', undefined, 'SHA-384'],
    HmacSha512: ['shared', 'HS512', undefined, 'SHA-512'],
    RsaPkcs1Sha256: ['rsa', 'RS256', 'rsa-v1_5-sha256', 'SHA-256'],
    RsaPkcs1Sha384: ['rsa', 'RS384', undefined, 'SHA-384'],
    RsaPkcs1Sha512: ['rsa', 'RS512', undefined, 'SHA-512'],
    RsaPssSha256: ['rsa', 'PS256', undefined, 'SHA-256'],
    RsaPssSha384: ['rsa', 'PS384', undefined, 'SHA-384'],
    RsaPssSha512: ['rsa', 'PS512', 'rsa-pss-sha512', 'SHA-512'],
    EcdsaP256Sha256: ['ec_p256', 'ES256', 'ecdsa-p256-sha256', 'SHA-256'],
    EcdsaP384Sha384: ['ec_p384', 'ES384', 'ecdsa-p384-sha384', 'SHA-384'],
    Ed25519: ['ed25519', 'EdDSA', 'ed25519', 'SHA-512'],
};

/** Every algorithm, in the order the Rust crate declares them. */
export const ALGORITHMS: readonly Algorithm[] = Object.keys(TABLE) as Algorithm[];

/** The kind of key `algorithm` signs and verifies with. */
export function keyOf(algorithm: Algorithm): KeyKind {
    return TABLE[algorithm][0];
}

/**
 * The algorithm JWS names `name`. The names are compared as they are written, as RFC 7515 compares
 * them. `Ed25519` is read as well as `EdDSA`: RFC 9864 names the algorithm by its curve, where
 * `EdDSA` leaves the curve to the key.
 */
export function fromJws(name: string): Algorithm | undefined {
    return name === 'Ed25519'
        ? 'Ed25519'
        : ALGORITHMS.find((algorithm) => jwsNameOf(algorithm) === name);
}

/**
 * The name JWS gives `algorithm` in a header's `alg` and a JWK's `alg` (RFC 7518, section 3.1;
 * RFC 8037, section 3.1).
 */
export function jwsNameOf(algorithm: Algorithm): string {
    return TABLE[algorithm][1];
}

/**
 * The name HTTP Message Signatures give `algorithm` in a signature's `alg` parameter (RFC 9421,
 * section 6.2.2), where its registry has one.
 */
export function httpNameOf(algorithm: Algorithm): string | undefined {
    return TABLE[algorithm][2];
}

/** The algorithm HTTP Message Signatures name `name`. */
export function fromHttp(name: string): Algorithm | undefined {
    return ALGORITHMS.find((algorithm) => httpNameOf(algorithm) === name);
}

/** Whether a key of the kind `kind` is one `algorithm` takes. */
export function fits(algorithm: Algorithm, kind: KeyKind): boolean {
    return keyOf(algorithm) === kind;
}

/** The hash `algorithm` signs over; SHA-512 for Ed25519, which hashes the message on its own. */
export function hashOf(algorithm: Algorithm): Hash {
    return TABLE[algorithm][3];
}

/** The bytes of one coordinate of a point, and of a private key, on `curve`. */
export function curveLength(curve: Curve): number {
    return curve === 'P-256' ? 32 : 48;
}

/** The kind of a key on `curve`. */
export function kindOf(curve: Curve): KeyKind {
    return curve === 'P-256' ? 'ec_p256' : 'ec_p384';
}

/** The curve of an elliptic curve key of the kind `kind`, and nothing for a key of another kind. */
export function curveOf(kind: KeyKind): Curve | undefined {
    switch (kind) {
        case 'ec_p256':
            return 'P-256';
        case 'ec_p384':
            return 'P-384';
        default:
            return undefined;
    }
}
