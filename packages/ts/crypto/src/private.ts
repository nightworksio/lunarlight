// The keys that are credentials: a private key, and a secret both sides hold.

import { type Bytes, longerThan, same, utf8 } from '@nightworksio/lunarlight-bytes';
import { HoldsSecret, Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import { type Curve, type KeyKind, curveLength, kindOf } from './algorithm.ts';
import {
    BIT_STRING,
    CONTEXT_0,
    CONTEXT_1,
    EC_PRIVATE_KEY,
    EC_PUBLIC_KEY,
    ED25519,
    IMPLICIT_1,
    NULL,
    OCTET_STRING,
    OID,
    PRIVATE_KEY,
    RSA_ENCRYPTION,
    RSA_PRIVATE_KEY,
    Reader,
    SEQUENCE,
    armour,
    bits,
    integer,
    oid,
    unarmour,
    whole,
    write,
} from './der.ts';
import { KeyError, naming } from './error.ts';
import {
    MOST_KEY_BYTES,
    MOST_TEXT_BYTES,
    PublicKey,
    curveOfOid,
    encoding,
    ended,
    notArmoured,
    oidOf,
} from './public.ts';

/** The bytes of an Ed25519 private key, its seed. */
export const ED25519_SEED_LENGTH = 32;

/** The DER of a PKCS#8 version 0, which is every key's but one that carries its public key beside it. */
const VERSION_0 = Uint8Array.of(0x02, 0x01, 0x00);
/** The DER of version 1 of an EC private key, the only one there is. */
const EC_VERSION = Uint8Array.of(0x02, 0x01, 0x01);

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
export class PrivateKey extends HoldsSecret {
    readonly #kind: KeyKind;

    private constructor(kind: KeyKind, der: SecretBytes) {
        super(der);
        this.#kind = kind;
    }

    /**
     * The key the one PEM block in `text` holds: a `PRIVATE KEY`, which is PKCS#8, an `RSA PRIVATE
     * KEY`, which is PKCS#1, or an `EC PRIVATE KEY`, which is SEC1. It is named after the secret.
     * An encrypted key is refused: its block has headers, or is an `ENCRYPTED PRIVATE KEY`, and the
     * password is the caller's to apply.
     */
    static fromPem(text: Secret): PrivateKey {
        return naming(text.name, () => {
            if (longerThan(text.expose(), MOST_TEXT_BYTES)) {
                throw new KeyError('too_large');
            }
            const [label, der] = unarmour(text.expose()) ?? notArmoured();
            if (label === PRIVATE_KEY) {
                return PrivateKey.#pkcs8(der, text.name);
            }
            if (label === RSA_PRIVATE_KEY) {
                return PrivateKey.#pkcs1(der, text.name);
            }
            return label === EC_PRIVATE_KEY ? PrivateKey.#sec1(der, text.name) : notArmoured();
        });
    }

    /**
     * The key the DER PKCS#8 `PrivateKeyInfo` or `OneAsymmetricKey` in `der` holds (RFC 5958): an
     * RSA key, an EC key on P-256 or P-384, or an Ed25519 key (RFC 8410). It is named after the
     * secret.
     */
    static fromPkcs8(der: SecretBytes): PrivateKey {
        return naming(der.name, () => PrivateKey.#pkcs8(der.expose(), der.name));
    }

    /**
     * The RSA key the DER PKCS#1 `RSAPrivateKey` in `der` holds (RFC 8017, appendix A.1.2), which
     * is how some services hand out a key they made. It is named after the secret.
     */
    static fromPkcs1(der: SecretBytes): PrivateKey {
        return naming(der.name, () => PrivateKey.#pkcs1(der.expose(), der.name));
    }

    /**
     * The elliptic curve key the DER SEC1 `ECPrivateKey` in `der` holds (RFC 5915), on P-256 or
     * P-384, which is how OpenSSL writes a key it makes with `ecparam`. It is named after the
     * secret. The structure has to name its curve: outside PKCS#8 nothing else says which one the
     * key is on.
     */
    static fromSec1(der: SecretBytes): PrivateKey {
        return naming(der.name, () => PrivateKey.#sec1(der.expose(), der.name));
    }

    /**
     * The RSA key of the big-endian numbers of a PKCS#1 key, in its order: the modulus, the public
     * and private exponents, the two primes, the exponents modulo each prime less one, and the
     * inverse of the second prime modulo the first. For {@link Jwk}.
     */
    static rsaNumbers(numbers: readonly Bytes[], name: string | undefined): PrivateKey {
        const integers = numbers.map(integer);
        try {
            return PrivateKey.#pkcs1(write(SEQUENCE, VERSION_0, ...integers), name);
        } finally {
            for (const one of integers) {
                one.fill(0);
            }
        }
    }

    /**
     * The key on `curve` whose private value is `secret` and whose public point is `point`, written
     * as RFC 5915 writes it, in PKCS#8. For {@link Jwk}.
     */
    static ec(curve: Curve, secret: Bytes, point: Bytes, name: string | undefined): PrivateKey {
        const half = write(CONTEXT_1, write(BIT_STRING, Uint8Array.of(0), point));
        return wiping(write(OCTET_STRING, secret), (value) =>
            wiping(write(SEQUENCE, EC_VERSION, value, half), (key) =>
                PrivateKey.#pkcs8(wrap(ecAlgorithm(curve), key), name),
            ),
        );
    }

    /** The Ed25519 key whose seed is `seed`, written as RFC 8410 writes it. For {@link Jwk}. */
    static ed25519(seed: Bytes, name: string | undefined): PrivateKey {
        const algorithm = write(SEQUENCE, oid(ED25519));
        return wiping(write(OCTET_STRING, seed), (key) =>
            PrivateKey.#pkcs8(wrap(algorithm, key), name),
        );
    }

    // Each of these is handed a copy of a key's DER that is its own, and wipes it once the key
    // holds a copy of its own.

    static #pkcs8(der: Bytes, name: string | undefined): PrivateKey {
        return wiping(
            der,
            (owned) => new PrivateKey(kindOfPkcs8(owned), new SecretBytes(owned, name)),
        );
    }

    static #pkcs1(der: Bytes, name: string | undefined): PrivateKey {
        return wiping(der, (owned) => {
            rsa(owned);
            const algorithm = write(SEQUENCE, oid(RSA_ENCRYPTION), write(NULL));
            return PrivateKey.#pkcs8(wrap(algorithm, owned), name);
        });
    }

    static #sec1(der: Bytes, name: string | undefined): PrivateKey {
        return wiping(der, (owned) =>
            PrivateKey.#pkcs8(wrap(ecAlgorithm(namedCurve(owned)), owned), name),
        );
    }

    /** The kind of the key. */
    kind(): KeyKind {
        return this.#kind;
    }

    /**
     * The key as PKCS#8 DER, for the code that signs with it and nothing else: whatever reads the
     * bytes says so by calling this. It is a copy, which the caller may wipe once it has signed.
     */
    exposePkcs8(): Bytes {
        return this.exposeSecret().expose();
    }

    /**
     * The 32 bytes of seed an Ed25519 key is, for the code that signs with it, and nothing where it
     * is a key of another kind. It leaves the key through a method whose name starts with `expose`,
     * as the DER does, and is a copy, which the caller may wipe once it has signed.
     */
    exposeEd25519Seed(): Bytes | undefined {
        // The kind was read from this structure, so each part of it is where it was then; a key of
        // another kind holds a structure where an Ed25519 key holds its seed.
        const info = new Reader(whole(this.exposePkcs8(), SEQUENCE));
        info.version();
        info.element(SEQUENCE);
        return whole(info.element(OCTET_STRING), OCTET_STRING)?.slice();
    }

    /**
     * The public point an EC key carries beside its private value, as RFC 5915 tags it `[1]`, and
     * nothing where it carries none or is a key of another kind. It was read as a point on the
     * key's curve when the key was, so it is one. For a VAPID key.
     */
    ecPoint(): Bytes | undefined {
        // The kind was read from this structure, so each part of it is where it was then; a key of
        // another kind holds no `ECPrivateKey` where an EC key does.
        const info = new Reader(whole(this.exposePkcs8(), SEQUENCE));
        info.version();
        info.element(SEQUENCE);
        const key = new Reader(whole(info.element(OCTET_STRING), SEQUENCE));
        key.version();
        key.element(OCTET_STRING);
        key.optional(CONTEXT_0);
        return bits(whole(key.optional(CONTEXT_1), BIT_STRING))?.slice();
    }

    /** The key as a `PRIVATE KEY` PEM block, a secret named as the key is. */
    toPem(): Secret {
        return new Secret(armour(this.exposePkcs8(), PRIVATE_KEY), this.name());
    }
}

/**
 * A secret both sides hold: what an HMAC is keyed with and a value is sealed under. It is held in
 * a `SecretBytes`, and every showing of it is the redaction of the secret it was read from.
 */
export class SharedKey extends HoldsSecret {
    private constructor(secret: SecretBytes) {
        super(secret);
    }

    /**
     * The key whose bytes are `secret`'s, named after it; refused as `invalid` where there are
     * none: an HMAC under no key is one anybody can make.
     */
    static of(secret: SecretBytes): SharedKey {
        if (secret.expose().length === 0) {
            throw new KeyError('invalid', secret.name);
        }
        return new SharedKey(secret);
    }

    /** The key whose bytes are those of the text `secret` holds, as a webhook's signing secret is written. */
    static fromText(secret: Secret): SharedKey {
        return SharedKey.of(new SecretBytes(utf8(secret.expose()), secret.name));
    }

    /** The key's bytes, for the code that signs with them and nothing else. A copy. */
    exposeBytes(): Bytes {
        return this.exposeSecret().expose();
    }
}

/** The `AlgorithmIdentifier` of a key on `curve`. */
function ecAlgorithm(curve: Curve): Bytes {
    return write(SEQUENCE, oid(EC_PUBLIC_KEY), oid(oidOf(curve)));
}

/** What `use` makes of `bytes`, a copy of a secret, which is wiped once it is done. */
function wiping<T>(bytes: Bytes, use: (bytes: Bytes) => T): T {
    try {
        return use(bytes);
    } finally {
        bytes.fill(0);
    }
}

/** The PKCS#8 key of `algorithm` whose own structure is `key`. */
function wrap(algorithm: Bytes, key: Bytes): Bytes {
    return wiping(write(OCTET_STRING, key), (octets) =>
        write(SEQUENCE, VERSION_0, algorithm, octets),
    );
}

/**
 * The kind of the key the PKCS#8 `der` holds, once its structure, and that of the key inside it,
 * are read through.
 */
function kindOfPkcs8(der: Bytes): KeyKind {
    if (der.length > MOST_KEY_BYTES) {
        throw new KeyError('too_large');
    }
    const info = new Reader(whole(der, SEQUENCE) ?? encoding());
    const version = info.version() ?? encoding();
    const algorithm = new Reader(info.element(SEQUENCE) ?? encoding());
    const key = info.element(OCTET_STRING) ?? encoding();
    // The attributes say nothing a signature needs, and are passed over.
    info.optional(CONTEXT_0);
    // Version 1 may carry the public key, which RFC 5958 tags `[1]` in place of a `BIT STRING`,
    // and some writers wrap in `[1]` instead. The implementation that signs is the one to check
    // it against the private key, so here it is passed over too.
    if (version === 1 && info.optional(CONTEXT_1) === undefined) {
        info.optional(IMPLICIT_1);
    } else if (version > 1) {
        encoding();
    }
    ended(info);
    const identifier = algorithm.element(OID) ?? encoding();
    if (same(identifier, RSA_ENCRYPTION)) {
        const parameters = algorithm.optional(NULL);
        ended(algorithm);
        if (parameters !== undefined && parameters.length > 0) {
            encoding();
        }
        rsa(key);
        return 'rsa';
    }
    if (same(identifier, EC_PUBLIC_KEY)) {
        const curve = curveOfOid(algorithm.element(OID) ?? encoding());
        ended(algorithm);
        ecKey(key, curve);
        return kindOf(curve);
    }
    if (same(identifier, ED25519)) {
        ended(algorithm);
        const seed = whole(key, OCTET_STRING) ?? encoding();
        if (seed.length !== ED25519_SEED_LENGTH) {
            throw new KeyError('invalid');
        }
        return 'ed25519';
    }
    throw new KeyError('unsupported');
}

/**
 * Reads PKCS#1 `der` through: a version 0 key of two primes and its eight numbers. A key of more
 * primes, version 1, is refused as one that is not read here.
 */
function rsa(der: Bytes): void {
    if (der.length > MOST_KEY_BYTES) {
        throw new KeyError('too_large');
    }
    const numbers = new Reader(whole(der, SEQUENCE) ?? encoding());
    const version = numbers.version() ?? encoding();
    if (version === 1) {
        throw new KeyError('unsupported');
    }
    if (version !== 0) {
        encoding();
    }
    const modulus = numbers.unsigned() ?? encoding();
    const exponent = numbers.unsigned() ?? encoding();
    for (let number = 0; number < 6; number++) {
        if (numbers.unsigned() === undefined) {
            encoding();
        }
    }
    ended(numbers);
    // A modulus past `MOST_RSA_BYTES` is refused as `too_large` here.
    PublicKey.rsa(modulus, exponent);
}

/**
 * The curve the RFC 5915 `ECPrivateKey` `der` names in its parameters, which follow its version
 * and its private value. One that names none cannot be placed on a curve, and is refused as not
 * written the way the RFC has it written.
 */
function namedCurve(der: Bytes): Curve {
    // The version and the private value are passed over to the curve here, and read where the key
    // is read through on it.
    const key = new Reader(whole(der, SEQUENCE) ?? encoding());
    key.version();
    key.element(OCTET_STRING);
    const named = key.optional(CONTEXT_0) ?? encoding();
    return curveOfOid(whole(named, OID) ?? encoding());
}

/**
 * Reads the RFC 5915 `ECPrivateKey` `der` on `curve` through: version 1, a private value at the
 * curve's length, the curve again where it is named, and the public point where it is given.
 */
function ecKey(der: Bytes, curve: Curve): void {
    const key = new Reader(whole(der, SEQUENCE) ?? encoding());
    if ((key.version() ?? encoding()) !== 1) {
        encoding();
    }
    const secret = key.element(OCTET_STRING) ?? encoding();
    const named = key.optional(CONTEXT_0);
    if (named !== undefined && curveOfOid(whole(named, OID) ?? encoding()) !== curve) {
        throw new KeyError('invalid');
    }
    const point = key.optional(CONTEXT_1);
    if (point !== undefined) {
        PublicKey.ec(curve, bits(whole(point, BIT_STRING)) ?? encoding());
    }
    ended(key);
    if (secret.length !== curveLength(curve)) {
        throw new KeyError('invalid');
    }
}
