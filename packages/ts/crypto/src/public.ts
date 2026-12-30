// A public key, read from the forms it is published in and written back.

import { type Bytes, longerThan, same } from '@nightworksio/lunarlight-shared';
import { CborError, Document, type Entries, Limits } from '@nightworksio/lunarlight-cbor';
import { base64url } from '@nightworksio/lunarlight-encoding';

import {
    type Algorithm,
    type Curve,
    type KeyKind,
    curveLength,
    curveOf,
    fits,
    fromCose,
    keyOf,
    kindOf,
} from './algorithm.ts';
import {
    BIT_STRING,
    EC_PUBLIC_KEY,
    ED25519,
    ML_DSA_44,
    ML_DSA_65,
    ML_DSA_87,
    NULL,
    OID,
    P256,
    P384,
    PUBLIC_KEY,
    RSA_ENCRYPTION,
    RSA_PUBLIC_KEY,
    Reader,
    SEQUENCE,
    armour,
    bits,
    integer,
    oid,
    significant,
    unarmour,
    whole,
    write,
} from './der.ts';
import { KeyError } from './error.ts';

/** The bytes of an Ed25519 public key. */
export const ED25519_LENGTH = 32;

/** The bytes of an ML-DSA-44 public key (FIPS 204, section 4). */
export const ML_DSA_44_LENGTH = 1312;

/** The bytes of an ML-DSA-65 public key. */
export const ML_DSA_65_LENGTH = 1952;

/** The bytes of an ML-DSA-87 public key. */
export const ML_DSA_87_LENGTH = 2592;

/** The kinds of ML-DSA key, each with its length and the content of its object identifier. */
const ML_DSA: readonly (readonly [KeyKind, number, Bytes])[] = [
    ['ml_dsa_44', ML_DSA_44_LENGTH, ML_DSA_44],
    ['ml_dsa_65', ML_DSA_65_LENGTH, ML_DSA_65],
    ['ml_dsa_87', ML_DSA_87_LENGTH, ML_DSA_87],
];

/**
 * The most bytes an RSA modulus is read with: 16384 bits, twice what any library signs with. A
 * longer one is refused before any arithmetic is asked of it.
 */
export const MOST_RSA_BYTES = 2048;

/** The fewest bits of an RSA modulus a signature is made or checked with: RFC 7518 asks for 2048 at least, in section 3.3. */
export const FEWEST_RSA_BITS = 2048;

/**
 * The most bits of an RSA modulus a signature is made or checked with. Every bit more is work for
 * whoever checks a signature, and no library signs with more.
 */
export const MOST_RSA_BITS = 8192;

/** The largest public exponent of an RSA key a signature is checked with: 2^33 - 1, as the libraries take it. */
const LARGEST_EXPONENT = 2 ** 33 - 1;

/** The most bytes of DER a key is read from. An RSA private key of the longest modulus fits several times over. */
export const MOST_KEY_BYTES: number = 32 * 1024;

/**
 * The most bytes of text a key is read from: a PEM block or a JWK. Twice {@link MOST_KEY_BYTES},
 * because base64 takes a third more room than the bytes it holds, and its lines more, so that every
 * key that is read as DER is read again from the PEM it is written as.
 */
export const MOST_TEXT_BYTES: number = 2 * MOST_KEY_BYTES;

/** The first byte of a point written with both of its coordinates, as a JWK and every library write one. */
const UNCOMPRESSED = 0x04;

/**
 * The numbers a public key is, for the implementation that checks signatures with it: an Ed25519
 * key's 32 bytes; an RSA key's modulus and public exponent, each big-endian without leading zeros;
 * an elliptic curve key's point, `0x04` and then `x` and `y` at the full length of the curve; or an
 * ML-DSA key as FIPS 204 encodes it, of the parameter set its kind names.
 */
export type Material =
    | { readonly kind: 'ed25519'; readonly key: Bytes }
    | { readonly kind: 'rsa'; readonly modulus: Bytes; readonly exponent: Bytes }
    | { readonly kind: 'ec'; readonly curve: Curve; readonly point: Bytes }
    | { readonly kind: 'ml_dsa'; readonly parameters: KeyKind; readonly key: Bytes };

/** The curve the content of an object identifier names. */
export function curveOfOid(content: Bytes): Curve {
    if (same(content, P256)) {
        return 'P-256';
    }
    if (same(content, P384)) {
        return 'P-384';
    }
    throw new KeyError('unsupported');
}

/** The content of the object identifier of `curve`. */
export function oidOf(curve: Curve): Bytes {
    return curve === 'P-256' ? P256 : P384;
}

/**
 * A public key: what checks a signature, and what is published so that others can.
 *
 * It is read from a `SubjectPublicKeyInfo`, an RSA key's PKCS#1, either of those in PEM, a JWK
 * ({@link Jwk}) or a COSE key ({@link PublicKey.fromCose}), and it is written back as each of them
 * but the last. Two keys are {@link PublicKey.equals} where they are the same key, however each was
 * written. An ML-DSA key has no JWK here, as JWS names no algorithm of it.
 */
export class PublicKey {
    readonly #kind: KeyKind;
    readonly #numbers: readonly Bytes[];

    private constructor(kind: KeyKind, numbers: readonly Bytes[]) {
        this.#kind = kind;
        // Copies: `slice` of a Node `Buffer` is a view of the caller's memory.
        this.#numbers = numbers.map((number) => new Uint8Array(number));
    }

    /**
     * The ML-DSA key of the kind `kind` that FIPS 204 encodes as `key`; refused as `unsupported`
     * where `kind` is not one of ML-DSA's, and as `invalid` where `key` is not as long as a key of
     * it.
     */
    static mlDsa(kind: KeyKind, key: Bytes): PublicKey {
        const length = ML_DSA.find(([named]) => named === kind)?.[1];
        if (length === undefined) {
            throw new KeyError('unsupported');
        }
        if (key.length !== length) {
            throw new KeyError('invalid');
        }
        return new PublicKey(kind, [key]);
    }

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
    static fromCose(bytes: Bytes): CoseKey {
        let document: Document;
        try {
            document = Document.readPrefix(bytes, COSE_KEY_LIMITS);
        } catch (error) {
            // What is no refusal of the bytes is no one's to name here.
            if (!(error instanceof CborError)) {
                throw error;
            }
            const kind = error.kind;
            throw new KeyError(
                kind === 'too_long' || kind === 'depth' || kind === 'items'
                    ? 'too_large'
                    : 'encoding',
            );
        }
        const members = document.root().map() ?? encoding();
        const kty = coseNumber(members, 1);
        const algorithm = fromCose(coseNumber(members, 3)) ?? unsupported();
        let key: PublicKey;
        switch (kty) {
            case 2:
                key = coseEc2(members);
                break;
            case 1:
                key = coseOkp(members);
                break;
            case 3:
                key = coseRsa(members);
                break;
            case 7:
                key = coseAkp(members, algorithm);
                break;
            default:
                return unsupported();
        }
        if (!fits(algorithm, key.kind())) {
            throw new KeyError('invalid');
        }
        return new CoseKey(key, algorithm, document.length());
    }

    /** The Ed25519 key whose 32 bytes are `key`; refused as `invalid` where it is not 32 bytes long. */
    static ed25519(key: Bytes): PublicKey {
        if (key.length !== ED25519_LENGTH) {
            throw new KeyError('invalid');
        }
        return new PublicKey('ed25519', [key]);
    }

    /**
     * The RSA key of the big-endian `modulus` and public `exponent`. Leading zero bytes add nothing
     * to either and are taken off, so a key padded with zeros is the same key and no longer than it
     * is. It is refused as `too_large` where the modulus is longer than {@link MOST_RSA_BYTES}, and
     * as `invalid` where either is zero or the exponent is longer than the modulus.
     */
    static rsa(modulus: Bytes, exponent: Bytes): PublicKey {
        const [n, e] = [significant(modulus), significant(exponent)];
        if (n.length > MOST_RSA_BYTES) {
            throw new KeyError('too_large');
        }
        // A modulus of no bytes is shorter than any exponent.
        if (e.length === 0 || e.length > n.length) {
            throw new KeyError('invalid');
        }
        return new PublicKey('rsa', [n, e]);
    }

    /**
     * The key on `curve` whose point is `point`, with both of its coordinates. Whether the point is
     * on the curve is for the implementation that checks a signature with it to judge. It is
     * refused as `unsupported` where the point is written with one coordinate, and as `invalid`
     * where it is not as long as a point on the curve.
     */
    static ec(curve: Curve, point: Bytes): PublicKey {
        const length = curveLength(curve);
        if (point[0] === UNCOMPRESSED && point.length === 1 + 2 * length) {
            return new PublicKey(kindOf(curve), [point]);
        }
        const compressed = (point[0] === 0x02 || point[0] === 0x03) && point.length === 1 + length;
        throw new KeyError(compressed ? 'unsupported' : 'invalid');
    }

    /**
     * The key a DER `SubjectPublicKeyInfo` holds (RFC 5280, section 4.1.2.7): what `openssl pkey
     * -pubout` writes, and what an ActivityPub actor publishes.
     */
    static fromSpki(der: Bytes): PublicKey {
        if (der.length > MOST_KEY_BYTES) {
            throw new KeyError('too_large');
        }
        const info = new Reader(whole(der, SEQUENCE) ?? encoding());
        const algorithm = new Reader(info.element(SEQUENCE) ?? encoding());
        const key = bits(info.element(BIT_STRING)) ?? encoding();
        ended(info);
        const identifier = algorithm.element(OID) ?? encoding();
        if (same(identifier, RSA_ENCRYPTION)) {
            // RFC 3279 writes the parameters as NULL; some writers leave them out, and either is
            // the same key.
            const parameters = algorithm.optional(NULL);
            ended(algorithm);
            if (parameters !== undefined && parameters.length > 0) {
                encoding();
            }
            return PublicKey.fromPkcs1(key);
        }
        if (same(identifier, EC_PUBLIC_KEY)) {
            const curve = algorithm.element(OID) ?? encoding();
            ended(algorithm);
            return PublicKey.ec(curveOfOid(curve), key);
        }
        if (same(identifier, ED25519)) {
            ended(algorithm);
            return PublicKey.ed25519(key);
        }
        const kind = ML_DSA.find(([, , content]) => same(identifier, content))?.[0];
        if (kind === undefined) {
            throw new KeyError('unsupported');
        }
        // RFC 9881 writes no parameters.
        ended(algorithm);
        return PublicKey.mlDsa(kind, key);
    }

    /**
     * The key of the kind `kind` whose bytes are `raw`, in the form a key of the kind is carried in
     * where nothing around it names its type, as a peer hands one over beside the kind it says, and
     * as a JWK's or a COSE key's members hold it: an Ed25519 key's 32 bytes, an EC key's point with
     * both of its coordinates, an RSA key's PKCS#1 `RSAPublicKey`, and an ML-DSA key as FIPS 204
     * encodes it. Each is read as {@link PublicKey.ed25519}, {@link PublicKey.ec},
     * {@link PublicKey.fromPkcs1} and {@link PublicKey.mlDsa} read it, and a shared secret, which is
     * no public key, is refused as `unsupported`: a `SharedKey` holds one.
     */
    static raw(kind: KeyKind, raw: Bytes): PublicKey {
        if (kind === 'rsa') {
            return PublicKey.fromPkcs1(raw);
        }
        if (kind === 'ed25519') {
            return PublicKey.ed25519(raw);
        }
        // A shared secret is no kind of ML-DSA either, which refuses it as `unsupported`.
        const curve = curveOf(kind);
        return curve === undefined ? PublicKey.mlDsa(kind, raw) : PublicKey.ec(curve, raw);
    }

    /** The RSA key a DER PKCS#1 `RSAPublicKey` holds (RFC 8017, appendix A.1.1). */
    static fromPkcs1(der: Bytes): PublicKey {
        if (der.length > MOST_KEY_BYTES) {
            throw new KeyError('too_large');
        }
        const numbers = new Reader(whole(der, SEQUENCE) ?? encoding());
        const modulus = numbers.unsigned() ?? encoding();
        const exponent = numbers.unsigned() ?? encoding();
        ended(numbers);
        return PublicKey.rsa(modulus, exponent);
    }

    /**
     * The key the one PEM block `text` holds: a `PUBLIC KEY`, which is a `SubjectPublicKeyInfo`, or
     * an `RSA PUBLIC KEY`, which is PKCS#1.
     */
    static fromPem(text: string): PublicKey {
        if (longerThan(text, MOST_TEXT_BYTES)) {
            throw new KeyError('too_large');
        }
        const [label, der] = unarmour(text) ?? notArmoured();
        if (label === PUBLIC_KEY) {
            return PublicKey.fromSpki(der);
        }
        return label === RSA_PUBLIC_KEY ? PublicKey.fromPkcs1(der) : notArmoured();
    }

    /** The kind of the key. */
    kind(): KeyKind {
        return this.#kind;
    }

    /** How many bits the key has: an RSA key's modulus, counted from its first bit that is set, or its curve's. */
    bits(): number {
        switch (this.#kind) {
            case 'rsa': {
                const [modulus = new Uint8Array()] = this.#numbers;
                const [top = 0] = modulus;
                return modulus.length * 8 - Math.clz32(top) + 24;
            }
            case 'ec_p384':
                return 384;
            case 'ml_dsa_44':
            case 'ml_dsa_65':
            case 'ml_dsa_87': {
                // The size OpenSSL gives an ML-DSA key: its bytes, as bits.
                const [key = new Uint8Array()] = this.#numbers;
                return key.length * 8;
            }
            default:
                return 256;
        }
    }

    /**
     * Whether a signature is made or checked with the key at all: an RSA key is taken where its
     * modulus is odd and of {@link FEWEST_RSA_BITS} to {@link MOST_RSA_BITS} bits, and its exponent
     * odd, above 1 and at most 2^33 - 1. A key of another kind holds to no bound here.
     *
     * A key that is read is not therefore one to check with: an even modulus is no RSA key, an
     * exponent of 1 makes everything its own signature, and a short key is forged. A caller tells
     * such a key from a signature that does not hold by asking this before there is one.
     */
    takes(): boolean {
        return this.takesFrom(FEWEST_RSA_BITS);
    }

    /**
     * Whether a signature is made or checked with the key, as {@link PublicKey.takes} says, with
     * RSA keys of `fewestBits` bits and more: a rule about key sizes is the caller's, one that has
     * promised to take what another verifier takes.
     */
    takesFrom(fewestBits: number): boolean {
        const [modulus = new Uint8Array(), exponent = new Uint8Array()] = this.#numbers;
        if (this.#kind !== 'rsa') {
            return true;
        }
        const bits = this.bits();
        const [last = 0] = modulus.subarray(-1);
        // An exponent longer than five bytes is past the largest, and so is the number it reads as,
        // however inexactly.
        const value = exponent.reduce((value, byte) => value * 256 + byte, 0);
        return (
            bits >= fewestBits &&
            bits <= MOST_RSA_BITS &&
            (last & 1) === 1 &&
            value % 2 === 1 &&
            value > 1 &&
            value <= LARGEST_EXPONENT
        );
    }

    /** The numbers the key is, each a copy. */
    material(): Material {
        const [first = new Uint8Array(), second = new Uint8Array()] = this.#numbers.map(
            (number) => new Uint8Array(number),
        );
        const curve = curveOf(this.#kind);
        if (this.#kind === 'rsa') {
            return { kind: 'rsa', modulus: first, exponent: second };
        }
        if (isMlDsa(this.#kind)) {
            return { kind: 'ml_dsa', parameters: this.#kind, key: first };
        }
        return curve === undefined
            ? { kind: 'ed25519', key: first }
            : { kind: 'ec', curve, point: first };
    }

    /** Whether `other` is the same key, however each was written. */
    equals(other: PublicKey): boolean {
        // The structure names the kind and writes each number in one way only.
        return same(this.toSpki(), other.toSpki());
    }

    /** The key as a DER `SubjectPublicKeyInfo`. */
    toSpki(): Bytes {
        const [first = new Uint8Array()] = this.#numbers;
        const key = this.#kind === 'rsa' ? this.#pkcs1() : first;
        return write(
            SEQUENCE,
            write(SEQUENCE, ...this.#algorithm()),
            write(BIT_STRING, Uint8Array.of(0), key),
        );
    }

    /** The parts of the `AlgorithmIdentifier` of the key's kind. */
    #algorithm(): Bytes[] {
        if (this.#kind === 'rsa') {
            return [oid(RSA_ENCRYPTION), write(NULL)];
        }
        const mlDsa = ML_DSA.find(([named]) => named === this.#kind);
        if (mlDsa !== undefined) {
            return [oid(mlDsa[2])];
        }
        const curve = curveOf(this.#kind);
        return curve === undefined ? [oid(ED25519)] : [oid(EC_PUBLIC_KEY), oid(oidOf(curve))];
    }

    /** An RSA key as a DER PKCS#1 `RSAPublicKey`, and nothing for a key of another kind, which has no such form. */
    toPkcs1(): Bytes | undefined {
        return this.#kind === 'rsa' ? this.#pkcs1() : undefined;
    }

    /** The DER PKCS#1 `RSAPublicKey` of the two numbers an RSA key is. */
    #pkcs1(): Bytes {
        const [modulus = new Uint8Array(), exponent = new Uint8Array()] = this.#numbers;
        return write(SEQUENCE, integer(modulus), integer(exponent));
    }

    /** The key as a `PUBLIC KEY` PEM block, its `SubjectPublicKeyInfo` in lines of 64 characters. */
    toPem(): string {
        return armour(this.toSpki(), PUBLIC_KEY);
    }

    /**
     * The key as a JWK with the members its type requires and no other, in the order of their names
     * and with no white space. That is the text RFC 7638 hashes for the key's thumbprint, so the
     * SHA-256 of this text, in base64url, is the key's JWK thumbprint, however the key was written.
     * An ML-DSA key has none, which JWS gives no form.
     */
    toJwk(): string | undefined {
        const [first = new Uint8Array(), second = new Uint8Array()] = this.#numbers;
        const curve = curveOf(this.#kind);
        if (isMlDsa(this.#kind)) {
            return undefined;
        }
        if (this.#kind === 'rsa') {
            return `{"e":"${base64url(second)}","kty":"RSA","n":"${base64url(first)}"}`;
        }
        if (curve === undefined) {
            return `{"crv":"Ed25519","kty":"OKP","x":"${base64url(first)}"}`;
        }
        const length = curveLength(curve);
        const [x, y] = [first.subarray(1, 1 + length), first.subarray(1 + length)];
        return `{"crv":"${curve}","kty":"EC","x":"${base64url(x)}","y":"${base64url(y)}"}`;
    }

    /** The kind of the key and its size, which is what tells two keys apart in a log. */
    toString(): string {
        return `PublicKey { kind: ${this.#kind}, bits: ${this.bits()} }`;
    }
}

/** Refuses a key whose bytes are not written as its structure is. */
export function encoding(): never {
    throw new KeyError('encoding');
}

/** Refuses a text that is not one PEM block of a key. */
export function notArmoured(): never {
    throw new KeyError('armour');
}

/** Refuses a structure that `reader` has not read to its end. */
export function ended(reader: Reader): void {
    if (!reader.empty()) {
        encoding();
    }
}

/** Whether a key of the kind `kind` is an ML-DSA key. */
export function isMlDsa(kind: KeyKind): boolean {
    return ML_DSA.some(([named]) => named === kind);
}

/** A public key read from a `COSE_Key`, with the algorithm it is for and the bytes it was read from. */
export class CoseKey {
    readonly #key: PublicKey;
    readonly #algorithm: Algorithm;
    readonly #length: number;

    constructor(key: PublicKey, algorithm: Algorithm, length: number) {
        this.#key = key;
        this.#algorithm = algorithm;
        this.#length = length;
    }

    /** The key. */
    key(): PublicKey {
        return this.#key;
    }

    /** The algorithm the key is for, which fits it. */
    algorithm(): Algorithm {
        return this.#algorithm;
    }

    /** The bytes the key was read from, from the start of what was handed over: where what follows it begins. */
    length(): number {
        return this.#length;
    }
}

/** How deep a COSE key is read: a map, and an array in it, its `key_ops`. */
const COSE_DEPTH = 2;

/** The most items a COSE key is read with: every label of an RSA private key, and room for more. */
const COSE_ITEMS = 64;

/**
 * The bounds a `COSE_Key` is read within, {@link PublicKey.fromCose}'s: a reader that finds where a
 * key ends, or reads one member of it before the key itself, such as an authenticator's data, holds
 * it to the same ones, so that no key is read whole by one and refused by the other.
 */
export const COSE_KEY_LIMITS: Limits = new Limits().depth(COSE_DEPTH).items(COSE_ITEMS);

/** The COSE numbers of the curves read here. */
const COSE_CURVES: Readonly<Record<number, Curve>> = { 1: 'P-256', 2: 'P-384' };
const COSE_ED25519 = 6;

function unsupported(): never {
    throw new KeyError('unsupported');
}

/**
 * The integer of the label `label`, which must be there. One that is text names something not
 * registered, which is not read here, and so is one past what a number holds.
 */
function coseNumber(members: Entries, label: number): number {
    const value = members.integer(label) ?? encoding();
    const integer = value.integer();
    if (integer === undefined) {
        return value.text() === undefined ? encoding() : unsupported();
    }
    return integer.toNumber() ?? unsupported();
}

/** The bytes of the label `label`, which must be there. */
function coseBytes(members: Entries, label: number): Bytes {
    return members.integer(label)?.bytes() ?? encoding();
}

/** Refused as `invalid` where the key carries its private value under `label`. */
function publicAlone(members: Entries, label: number): void {
    if (members.integer(label) !== undefined) {
        throw new KeyError('invalid');
    }
}

/** An `EC2` key: a point on P-256 or P-384 with both its coordinates. */
function coseEc2(members: Entries): PublicKey {
    const curve = COSE_CURVES[coseNumber(members, -1)] ?? unsupported();
    publicAlone(members, -4);
    const x = coseBytes(members, -2);
    const y = members.integer(-3) ?? encoding();
    // `y` as a boolean is its sign alone: the point is compressed.
    if (y.boolean() !== undefined) {
        return unsupported();
    }
    const yBytes = y.bytes() ?? encoding();
    // The point is held to its curve's length where it is made, so the two halves are of its
    // length where they are of one.
    if (x.length !== yBytes.length) {
        throw new KeyError('invalid');
    }
    return PublicKey.ec(curve, Uint8Array.of(UNCOMPRESSED, ...x, ...yBytes));
}

/** An `OKP` key: Ed25519's 32 bytes. */
function coseOkp(members: Entries): PublicKey {
    if (coseNumber(members, -1) !== COSE_ED25519) {
        return unsupported();
    }
    publicAlone(members, -4);
    return PublicKey.ed25519(coseBytes(members, -2));
}

/** An `RSA` key: its modulus and public exponent, and no private part. */
function coseRsa(members: Entries): PublicKey {
    for (let label = -3; label >= -12; label -= 1) {
        publicAlone(members, label);
    }
    return PublicKey.rsa(coseBytes(members, -1), coseBytes(members, -2));
}

/** An `AKP` key of ML-DSA (RFC 9964): its public value, of the parameter set the algorithm names. */
function coseAkp(members: Entries, algorithm: Algorithm): PublicKey {
    publicAlone(members, -2);
    const key = coseBytes(members, -1);
    const kind = keyOf(algorithm);
    if (!isMlDsa(kind)) {
        throw new KeyError('invalid');
    }
    return PublicKey.mlDsa(kind, key);
}
