// The keys that are credentials: a private key, and a secret both sides hold.

import { type Bytes, same, utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';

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
    MOST_RSA_BYTES,
    MOST_TEXT_BYTES,
    PublicKey,
    curveOfOid,
    encoding,
    ended,
    oidOf,
} from './public.ts';

/** The bytes of an Ed25519 private key, its seed. */
export const ED25519_SEED_LENGTH = 32;

/** The DER of a PKCS#8 version 0, which is every key's but one that carries its public key beside it. */
const VERSION_0 = Uint8Array.of(0x02, 0x01, 0x00);
/** The DER of version 1 of an EC private key, the only one there is. */
const EC_VERSION = Uint8Array.of(0x02, 0x01, 0x01);

/** What Node's inspector prints an object as, where the object says. */
const INSPECTED = Symbol.for('nodejs.util.inspect.custom');

/** The redaction of a secret named `name`, as the secret's own writes it. */
function redaction(name: string | undefined): string {
    return new Secret('', name).redacted();
}

/**
 * A private key, which signs.
 *
 * It is held as PKCS#8 DER (RFC 5958), the one form every library reads a key of each kind from,
 * in a private field: its string, its JSON and what Node's inspector prints show the secret's name
 * and never its bytes, and nothing that walks its properties reaches them. An RSA key written as
 * PKCS#1, an EC key written as SEC1, and a key read from a JWK, are written into PKCS#8 as they are
 * read, so whatever signs with it reads one form. A key that cannot be read is refused when it is
 * made, so one that is held can be signed with.
 */
export class PrivateKey {
    readonly #kind: KeyKind;
    readonly #der: Bytes;
    readonly #name: string | undefined;

    private constructor(kind: KeyKind, der: Bytes, name: string | undefined) {
        this.#kind = kind;
        this.#der = der;
        this.#name = name;
    }

    /**
     * The key the one PEM block in `text` holds: a `PRIVATE KEY`, which is PKCS#8, an `RSA PRIVATE
     * KEY`, which is PKCS#1, or an `EC PRIVATE KEY`, which is SEC1. It is named after the secret.
     * An encrypted key is refused: its block has headers, or is an `ENCRYPTED PRIVATE KEY`, and the
     * password is the caller's to apply.
     */
    static fromPem(text: Secret): PrivateKey {
        return naming(text.name, () => {
            if (utf8(text.expose()).length > MOST_TEXT_BYTES) {
                throw new KeyError('too_large');
            }
            const [label, der] = unarmour(text.expose()) ?? [];
            if (der !== undefined && label === PRIVATE_KEY) {
                return PrivateKey.#pkcs8(der, text.name);
            }
            if (der !== undefined && label === RSA_PRIVATE_KEY) {
                return PrivateKey.#pkcs1(der, text.name);
            }
            if (der !== undefined && label === EC_PRIVATE_KEY) {
                return PrivateKey.#sec1(der, text.name);
            }
            throw new KeyError('armour');
        });
    }

    /**
     * The key a DER PKCS#8 `PrivateKeyInfo` or `OneAsymmetricKey` holds (RFC 5958): an RSA key, an
     * EC key on P-256 or P-384, or an Ed25519 key (RFC 8410), named `name`.
     */
    static fromPkcs8(der: Bytes, name?: string): PrivateKey {
        return naming(name, () => PrivateKey.#pkcs8(der.slice(), name));
    }

    /**
     * The RSA key a DER PKCS#1 `RSAPrivateKey` holds (RFC 8017, appendix A.1.2), which is how some
     * services hand out a key they made, named `name`.
     */
    static fromPkcs1(der: Bytes, name?: string): PrivateKey {
        return naming(name, () => PrivateKey.#pkcs1(der, name));
    }

    /**
     * The elliptic curve key a DER SEC1 `ECPrivateKey` holds (RFC 5915), on P-256 or P-384, which
     * is how OpenSSL writes a key it makes with `ecparam`, named `name`. The structure has to name
     * its curve: outside PKCS#8 nothing else says which one the key is on.
     */
    static fromSec1(der: Bytes, name?: string): PrivateKey {
        return naming(name, () => PrivateKey.#sec1(der, name));
    }

    /**
     * The RSA key of the big-endian numbers of a PKCS#1 key, in its order: the modulus, the public
     * and private exponents, the two primes, the exponents modulo each prime less one, and the
     * inverse of the second prime modulo the first. For {@link Jwk}.
     */
    static rsaNumbers(numbers: readonly Bytes[], name: string | undefined): PrivateKey {
        return PrivateKey.#pkcs1(write(SEQUENCE, VERSION_0, ...numbers.map(integer)), name);
    }

    /**
     * The key on `curve` whose private value is `secret` and whose public point is `point`, written
     * as RFC 5915 writes it, in PKCS#8. For {@link Jwk}.
     */
    static ec(curve: Curve, secret: Bytes, point: Bytes, name: string | undefined): PrivateKey {
        const key = write(
            SEQUENCE,
            EC_VERSION,
            write(OCTET_STRING, secret),
            write(CONTEXT_1, write(BIT_STRING, Uint8Array.of(0), point)),
        );
        return PrivateKey.#pkcs8(wrap(ecAlgorithm(curve), key), name);
    }

    /** The Ed25519 key whose seed is `seed`, written as RFC 8410 writes it. For {@link Jwk}. */
    static ed25519(seed: Bytes, name: string | undefined): PrivateKey {
        const algorithm = write(SEQUENCE, oid(ED25519));
        return PrivateKey.#pkcs8(wrap(algorithm, write(OCTET_STRING, seed)), name);
    }

    static #pkcs8(der: Bytes, name: string | undefined): PrivateKey {
        return new PrivateKey(kindOfPkcs8(der), der, name);
    }

    static #pkcs1(der: Bytes, name: string | undefined): PrivateKey {
        rsa(der);
        const algorithm = write(SEQUENCE, oid(RSA_ENCRYPTION), write(NULL));
        return PrivateKey.#pkcs8(wrap(algorithm, der), name);
    }

    static #sec1(der: Bytes, name: string | undefined): PrivateKey {
        return PrivateKey.#pkcs8(wrap(ecAlgorithm(namedCurve(der)), der), name);
    }

    /** The kind of the key. */
    kind(): KeyKind {
        return this.#kind;
    }

    /** The name of the secret the key was read from, where it has one. */
    name(): string | undefined {
        return this.#name;
    }

    /**
     * The key as PKCS#8 DER, for the code that signs with it and nothing else: whatever reads the
     * bytes says so by calling this. It is a copy, which the caller may wipe once it has signed.
     */
    exposePkcs8(): Bytes {
        return this.#der.slice();
    }

    /**
     * The 32 bytes of seed an Ed25519 key is, for the code that signs with it, and nothing where it
     * is a key of another kind. It leaves the key through a method whose name starts with `expose`,
     * as the DER does, and is a copy, which the caller may wipe once it has signed.
     */
    exposeEd25519Seed(): Bytes | undefined {
        if (this.#kind !== 'ed25519') {
            return undefined;
        }
        // The kind was read from this structure, so each part of it is where it was then.
        const info = new Reader(whole(this.#der, SEQUENCE));
        info.version();
        info.element(SEQUENCE);
        return whole(info.element(OCTET_STRING), OCTET_STRING)?.slice();
    }

    /** The key as a `PRIVATE KEY` PEM block, a secret named as the key is. */
    toPem(): Secret {
        return new Secret(armour(this.#der, PRIVATE_KEY), this.#name);
    }

    /** How it is shown wherever its bytes would be: the redaction of the secret it was read from. */
    redacted(): string {
        return redaction(this.#name);
    }

    /** The redaction. */
    toString(): string {
        return this.redacted();
    }

    /** The redaction. */
    toJSON(): string {
        return this.redacted();
    }
}

/**
 * A secret both sides hold: what an HMAC is keyed with. Its bytes are held in a private field, and
 * every showing of it is the redaction of the secret it was read from.
 */
export class SharedKey {
    readonly #bytes: Bytes;
    readonly #name: string | undefined;

    private constructor(bytes: Bytes, name: string | undefined) {
        this.#bytes = bytes;
        this.#name = name;
    }

    /**
     * The key whose bytes are `bytes`, named `name`; refused as `invalid` where there are none: an
     * HMAC under no key is one anybody can make.
     */
    static of(bytes: Bytes, name?: string): SharedKey {
        if (bytes.length === 0) {
            throw new KeyError('invalid', name);
        }
        return new SharedKey(bytes.slice(), name);
    }

    /** The key whose bytes are those of the text `secret` holds, as a webhook's signing secret is written. */
    static fromText(secret: Secret): SharedKey {
        return SharedKey.of(utf8(secret.expose()), secret.name);
    }

    /** The name of the secret the key was read from, where it has one. */
    name(): string | undefined {
        return this.#name;
    }

    /** The key's bytes, for the code that signs with them and nothing else. A copy. */
    exposeBytes(): Bytes {
        return this.#bytes.slice();
    }

    /** How it is shown wherever its bytes would be: the redaction of the secret it was read from. */
    redacted(): string {
        return redaction(this.#name);
    }

    /** The redaction. */
    toString(): string {
        return this.redacted();
    }

    /** The redaction. */
    toJSON(): string {
        return this.redacted();
    }
}

for (const type of [PrivateKey, SharedKey]) {
    Object.defineProperty(type.prototype, INSPECTED, {
        value(this: { redacted(): string }): string {
            return this.redacted();
        },
    });
}

/** The `AlgorithmIdentifier` of a key on `curve`. */
function ecAlgorithm(curve: Curve): Bytes {
    return write(SEQUENCE, oid(EC_PUBLIC_KEY), oid(oidOf(curve)));
}

/** The PKCS#8 key of `algorithm` whose own structure is `key`. */
function wrap(algorithm: Bytes, key: Bytes): Bytes {
    return write(SEQUENCE, VERSION_0, algorithm, write(OCTET_STRING, key));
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
    if (modulus.length > MOST_RSA_BYTES) {
        throw new KeyError('too_large');
    }
    PublicKey.rsa(modulus, exponent);
}

/**
 * The curve the RFC 5915 `ECPrivateKey` `der` names in its parameters, which follow its version
 * and its private value. One that names none cannot be placed on a curve, and is refused as not
 * written the way the RFC has it written.
 */
function namedCurve(der: Bytes): Curve {
    const key = new Reader(whole(der, SEQUENCE) ?? encoding());
    if (key.version() === undefined || key.element(OCTET_STRING) === undefined) {
        encoding();
    }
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
