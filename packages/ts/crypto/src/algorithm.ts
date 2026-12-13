// The signature algorithms, by the names the Rust crate, JWS, HTTP Message Signatures and COSE give
// them, and the kinds of key each one takes.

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
export type Algorithm =
    | 'HmacSha256'
    | 'HmacSha384'
    | 'HmacSha512'
    | 'RsaPkcs1Sha256'
    | 'RsaPkcs1Sha384'
    | 'RsaPkcs1Sha512'
    | 'RsaPkcs1Sha1'
    | 'RsaPssSha256'
    | 'RsaPssSha384'
    | 'RsaPssSha512'
    | 'EcdsaP256Sha256'
    | 'EcdsaP256Sha384'
    | 'EcdsaP384Sha256'
    | 'EcdsaP384Sha384'
    | 'Ed25519'
    | 'MlDsa44'
    | 'MlDsa65'
    | 'MlDsa87';

/** An elliptic curve a key is on, by the name a JWK's `crv` gives it. */
export type Curve = 'P-256' | 'P-384';

/** The kind of key a signature is made or checked with, by its name in every language. */
export type KeyKind =
    'shared' | 'rsa' | 'ec_p256' | 'ec_p384' | 'ed25519' | 'ml_dsa_44' | 'ml_dsa_65' | 'ml_dsa_87';

/**
 * A hash an algorithm signs over, as WebCrypto names it: SHA-1 for RSA over SHA-1, which is checked
 * and never made, and SHAKE256 for ML-DSA, which hashes the message itself with it.
 */
export type Hash = 'SHA-1' | 'SHA-256' | 'SHA-384' | 'SHA-512' | 'SHAKE256';

/**
 * What each algorithm is: its key, its names in JWS and in HTTP Message Signatures, its hash, its
 * number in COSE, and the name it is shown by where JWS gives it none.
 */
const TABLE: Readonly<
    Record<
        Algorithm,
        readonly [
            KeyKind,
            string | undefined,
            string | undefined,
            Hash,
            number | undefined,
            string?,
        ]
    >
> = {
    HmacSha256: ['shared', 'HS256', 'hmac-sha256', 'SHA-256', 5],
    HmacSha384: ['shared', 'HS384', undefined, 'SHA-384', 6],
    HmacSha512: ['shared', 'HS512', undefined, 'SHA-512', 7],
    RsaPkcs1Sha256: ['rsa', 'RS256', 'rsa-v1_5-sha256', 'SHA-256', -257],
    RsaPkcs1Sha384: ['rsa', 'RS384', undefined, 'SHA-384', -258],
    RsaPkcs1Sha512: ['rsa', 'RS512', undefined, 'SHA-512', -259],
    RsaPkcs1Sha1: ['rsa', undefined, undefined, 'SHA-1', -65535, 'RS1'],
    RsaPssSha256: ['rsa', 'PS256', undefined, 'SHA-256', -37],
    RsaPssSha384: ['rsa', 'PS384', undefined, 'SHA-384', -38],
    RsaPssSha512: ['rsa', 'PS512', 'rsa-pss-sha512', 'SHA-512', -39],
    EcdsaP256Sha256: ['ec_p256', 'ES256', 'ecdsa-p256-sha256', 'SHA-256', -7],
    EcdsaP256Sha384: ['ec_p256', undefined, undefined, 'SHA-384', undefined, 'ES384 on P-256'],
    EcdsaP384Sha256: ['ec_p384', undefined, undefined, 'SHA-256', undefined, 'ES256 on P-384'],
    EcdsaP384Sha384: ['ec_p384', 'ES384', 'ecdsa-p384-sha384', 'SHA-384', -35],
    Ed25519: ['ed25519', 'EdDSA', 'ed25519', 'SHA-512', -8],
    MlDsa44: ['ml_dsa_44', undefined, undefined, 'SHAKE256', -48, 'ML-DSA-44'],
    MlDsa65: ['ml_dsa_65', undefined, undefined, 'SHAKE256', -49, 'ML-DSA-65'],
    MlDsa87: ['ml_dsa_87', undefined, undefined, 'SHAKE256', -50, 'ML-DSA-87'],
};

/** The algorithms that are checked and never made. */
const CHECKED_ONLY: ReadonlySet<Algorithm> = new Set([
    'RsaPkcs1Sha1',
    'MlDsa44',
    'MlDsa65',
    'MlDsa87',
]);

/** The numbers RFC 9864 gives an algorithm by its curve, read beside those of the table. */
const BY_CURVE: Readonly<Record<number, Algorithm>> = {
    [-9]: 'EcdsaP256Sha256',
    [-51]: 'EcdsaP384Sha384',
    [-19]: 'Ed25519',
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
 * RFC 8037, section 3.1), where it has one. ECDSA with the hash of the other curve, RSA over SHA-1
 * and ML-DSA have none, so no token is signed or checked with them.
 */
export function jwsNameOf(algorithm: Algorithm): string | undefined {
    return TABLE[algorithm][1];
}

/**
 * The name `algorithm` is shown by: its JWS name, which every reader of a token knows, and one
 * without by the name COSE gives it, or as the ECDSA it is.
 */
export function nameOf(algorithm: Algorithm): string {
    return String(TABLE[algorithm][1] ?? TABLE[algorithm][5]);
}

/**
 * The number COSE gives `algorithm` in a key's `alg` and a signature's header (RFC 9053, RFC 8812,
 * and RFC 9964 for ML-DSA), where it has one. ECDSA is named as a passkey names it, by
 * the hash: `-7` on P-256 and `-35` on P-384, each of which a key on the other curve does not fit.
 */
export function coseOf(algorithm: Algorithm): number | undefined {
    return TABLE[algorithm][4];
}

/**
 * The algorithm COSE numbers `number`. The numbers RFC 9864 gives an algorithm by its curve are
 * read as well: `-9` for ECDSA on P-256 over SHA-256, `-51` on P-384 over SHA-384, and `-19` for
 * Ed25519.
 */
export function fromCose(number: number): Algorithm | undefined {
    return BY_CURVE[number] ?? ALGORITHMS.find((algorithm) => coseOf(algorithm) === number);
}

/**
 * Whether a signature is made under `algorithm` here, and not only checked: neither RSA over SHA-1,
 * which nothing new is signed with, nor ML-DSA, whose private keys are not read here, is made.
 */
export function signs(algorithm: Algorithm): boolean {
    return !CHECKED_ONLY.has(algorithm);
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

/**
 * The hash `algorithm` signs over; SHA-512 for Ed25519 and SHAKE256 for ML-DSA, which hash the
 * message on their own.
 */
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
