// The keys a delivery is signed and checked with, through WebCrypto.
//
// What is checked of a key before WebCrypto is asked is what the Rust crate's library checks: an
// RSA key of 2048 to 8192 bits, with an odd modulus and an exponent from 2 to 2^33 - 1, and an
// Ed25519 key or signature that a strict check takes.

import {
    type Bytes,
    base64,
    fromBase64,
    fromLenientBase64,
    utf8,
} from '@nightworksio/lunarlight-bytes';
import type { Secret } from '@nightworksio/lunarlight-secret';

import {
    EC_PUBLIC_KEY,
    ED25519,
    type KeyKind,
    NULL,
    OCTET_STRING,
    OID,
    type Public,
    RSA_ENCRYPTION,
    Reader,
    SEQUENCE,
    bitsOf,
    curveOf,
    fromDer,
    integer,
    publicKey,
    toDer,
    unarmour,
    whole,
    write,
} from './der.ts';
import { ActivityPubError, refused } from './error.ts';

export type { KeyKind } from './der.ts';

/** A public key an actor publishes: what checks a delivery's signature. */
export class PublicKey {
    readonly #key: Public;

    private constructor(key: Public) {
        this.#key = key;
    }

    /** The key the PEM `PUBLIC KEY` or `RSA PUBLIC KEY` block `pem` holds. */
    static fromPem(pem: string): PublicKey {
        const key = publicKey(pem);
        if (key === undefined) {
            throw refused('bad_key');
        }
        return new PublicKey(key);
    }

    /** The kind of the key, as `lunarlight-crypto` names it. */
    kind(): KeyKind {
        return this.#key.kind;
    }

    /** How many bits the key has: an RSA key's modulus, or the size of its curve. */
    bits(): number {
        return bitsOf(this.#key);
    }

    /** Whether `signature` is this key's of `message`, as a delivery is signed with a key of its kind. */
    async verifies(message: Bytes, signature: Bytes): Promise<boolean> {
        const [first = new Uint8Array(), second = new Uint8Array()] = this.#key.numbers;
        switch (this.#key.kind) {
            case 'rsa':
                if (!takenRsa(first, second)) {
                    throw ActivityPubError.signature(
                        'crypto',
                        'the implementation refused the key',
                    );
                }
                return check(
                    { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' },
                    'jwk',
                    { kty: 'RSA', n: base64url(first), e: base64url(second) },
                    message,
                    signature,
                );
            case 'ed25519':
                return (
                    !weak(first) &&
                    !weak(signature.subarray(0, 32)) &&
                    check('Ed25519', 'raw', first, message, signature)
                );
            default: {
                const length = this.#key.kind === 'ec_p256' ? 32 : 48;
                const fixed = fromDer(signature, length);
                const curve = length === 32 ? 'P-256' : 'P-384';
                return (
                    fixed !== undefined &&
                    check(
                        { name: 'ECDSA', namedCurve: curve, hash: `SHA-${length * 8}` },
                        'raw',
                        first,
                        message,
                        fixed,
                    )
                );
            }
        }
    }
}

/** Whether the numbers of an RSA key make one the library takes. */
function takenRsa(modulus: Bytes, exponent: Bytes): boolean {
    const bits = bitsOf({ kind: 'rsa', numbers: [modulus] });
    const e = BigInt(`0x${hex(exponent)}`);
    return (
        bits >= 2048 &&
        bits <= 8192 &&
        ((modulus.at(-1) ?? 0) & 1) === 1 &&
        e >= 2n &&
        e <= (1n << 33n) - 1n
    );
}

async function check(
    algorithm: AlgorithmIdentifier | EcKeyImportParams | RsaHashedImportParams,
    format: 'jwk' | 'raw',
    key: JsonWebKey | Bytes,
    message: Bytes,
    signature: Bytes,
): Promise<boolean> {
    try {
        const imported =
            format === 'jwk'
                ? await crypto.subtle.importKey('jwk', key as JsonWebKey, algorithm, false, [
                      'verify',
                  ])
                : await crypto.subtle.importKey('raw', key as Bytes, algorithm, false, ['verify']);
        return await crypto.subtle.verify(algorithm, imported, signature, message);
    } catch {
        // A point that is not on its curve signed nothing.
        return false;
    }
}

/**
 * A point that fits more than one message, or one that is spelled as only a lenient verifier reads
 * it: the points of small order, and the numbers past the last of the field. Either sign of a
 * point is here, since the sign is taken out before.
 */
const WEAK = new RegExp(
    '^(?:0[01]0{62}|(?:e[c-f]|f.)f{60}7f|' +
        '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05|' +
        'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a)$',
);

function weak(point: Bytes): boolean {
    return WEAK.test(hex(point.map((byte, at) => (at === 31 ? byte & 0x7f : byte))));
}

function hex(bytes: Bytes): string {
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

function base64url(bytes: Bytes): string {
    return base64(bytes, false).replace(/\+/g, '-').replace(/\//g, '_');
}

/** A private key a delivery is signed with: its kind, and what WebCrypto imports it from. */
export interface Signing {
    readonly kind: KeyKind;
    readonly key: CryptoKey;
    readonly algorithm: AlgorithmIdentifier | EcdsaParams;
}

/**
 * The key the PEM `pem` holds: a PKCS #8 `PRIVATE KEY`, an RSA key's PKCS #1 `RSA PRIVATE KEY`, or
 * an EC key's `EC PRIVATE KEY` (RFC 5915).
 */
export async function signing(pem: Secret): Promise<Signing> {
    const [label, der] = unarmour(pem.expose()) ?? [];
    const pkcs8 =
        der === undefined
            ? undefined
            : label === 'PRIVATE KEY'
              ? der
              : label === 'RSA PRIVATE KEY'
                ? wrapped(write(SEQUENCE, write(OID, RSA_ENCRYPTION), write(NULL)), der)
                : label === 'EC PRIVATE KEY'
                  ? sec1(der)
                  : undefined;
    const kind = pkcs8 === undefined ? undefined : kindOf(pkcs8);
    if (pkcs8 === undefined || kind === undefined) {
        throw refused('bad_key');
    }
    const [imported, algorithm] = algorithms(kind);
    try {
        const key = await crypto.subtle.importKey('pkcs8', pkcs8, imported, false, ['sign']);
        return { kind, key, algorithm };
    } catch {
        throw refused('bad_key');
    }
}

/** What a JWK of a private key holds, of what is read. */
interface PrivateJwk {
    readonly kty?: unknown;
    readonly crv?: unknown;
    readonly n?: unknown;
}

/**
 * The private key the JWK `jwk` holds (RFC 7517): an RSA key, an Ed25519 key (RFC 8037), or an EC
 * key on P-256 or P-384.
 */
export async function signingJwk(jwk: Secret): Promise<Signing> {
    let parsed: unknown;
    try {
        parsed = JSON.parse(jwk.expose());
    } catch {
        throw refused('bad_key');
    }
    const read = (typeof parsed === 'object' && parsed !== null ? parsed : {}) as PrivateJwk;
    const kind: KeyKind | undefined =
        read.kty === 'RSA'
            ? 'rsa'
            : read.kty === 'OKP' && read.crv === 'Ed25519'
              ? 'ed25519'
              : read.kty === 'EC' && read.crv === 'P-256'
                ? 'ec_p256'
                : read.kty === 'EC' && read.crv === 'P-384'
                  ? 'ec_p384'
                  : undefined;
    if (kind === undefined) {
        throw refused('bad_key');
    }
    if (kind === 'rsa') {
        const modulus = fromLenientBase64(
            (typeof read.n === 'string' ? read.n : '').replace(/-/g, '+').replace(/_/g, '/'),
        );
        const bits = bitsOf({ kind, numbers: [modulus] });
        if (bits < 2048 || bits > 8192) {
            throw ActivityPubError.signature('crypto', 'the implementation refused the key');
        }
    }
    const [imported, algorithm] = algorithms(kind);
    try {
        const key = await crypto.subtle.importKey('jwk', read as JsonWebKey, imported, false, [
            'sign',
        ]);
        return { kind, key, algorithm };
    } catch {
        throw refused('bad_key');
    }
}

/** What WebCrypto imports a key of `kind` as, and signs with it as. */
function algorithms(
    kind: KeyKind,
): [
    AlgorithmIdentifier | RsaHashedImportParams | EcKeyImportParams,
    AlgorithmIdentifier | EcdsaParams,
] {
    switch (kind) {
        case 'rsa':
            return [{ name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }, 'RSASSA-PKCS1-v1_5'];
        case 'ed25519':
            return ['Ed25519', 'Ed25519'];
        default: {
            const p256 = kind === 'ec_p256';
            return [
                { name: 'ECDSA', namedCurve: p256 ? 'P-256' : 'P-384' },
                { name: 'ECDSA', hash: p256 ? 'SHA-256' : 'SHA-384' },
            ];
        }
    }
}

/** `key`'s signature of `message`, as the `Signature` header carries it: an ECDSA one as DER. */
export async function sign(key: Signing, message: string): Promise<Bytes> {
    const signature = new Uint8Array(
        await crypto.subtle.sign(key.algorithm, key.key, utf8(message)),
    );
    return key.kind.startsWith('ec_') ? toDer(signature) : signature;
}

/** A PKCS #8 key of `algorithm` around the private key `der`. */
function wrapped(algorithm: Bytes, der: Bytes): Bytes {
    return write(SEQUENCE, integer(new Uint8Array()), algorithm, write(OCTET_STRING, der));
}

/** The PKCS #8 key around the EC private key `der`, on the curve its parameters name. */
function sec1(der: Bytes): Bytes | undefined {
    const key = new Reader(whole(der, SEQUENCE) ?? new Uint8Array());
    key.element(0x02);
    key.element(OCTET_STRING);
    const curve = whole(key.element(0xa0) ?? new Uint8Array(), OID);
    return curve === undefined
        ? undefined
        : wrapped(write(SEQUENCE, write(OID, EC_PUBLIC_KEY), write(OID, curve)), der);
}

/** The kind of the PKCS #8 key `der`, where it is one a delivery is signed with. */
function kindOf(der: Bytes): KeyKind | undefined {
    const info = new Reader(whole(der, SEQUENCE) ?? new Uint8Array());
    info.element(0x02);
    const algorithm = new Reader(info.element(SEQUENCE) ?? new Uint8Array());
    const oid = algorithm.element(OID) ?? new Uint8Array();
    const key = info.element(OCTET_STRING) ?? new Uint8Array();
    if (hex(oid) === hex(RSA_ENCRYPTION)) {
        const numbers = new Reader(whole(key, SEQUENCE) ?? new Uint8Array());
        numbers.element(0x02);
        const modulus = numbers.unsigned();
        const bits = modulus === undefined ? 0 : bitsOf({ kind: 'rsa', numbers: [modulus] });
        if (bits < 2048 || bits > 8192) {
            // The key is read, and the library refuses to sign with one of its size.
            throw ActivityPubError.signature('crypto', 'the implementation refused the key');
        }
        return 'rsa';
    }
    if (hex(oid) === hex(EC_PUBLIC_KEY)) {
        return curveOf(algorithm.element(OID) ?? new Uint8Array());
    }
    return hex(oid) === hex(ED25519) ? 'ed25519' : undefined;
}

/** `text` in standard base64, as a `Signature` header carries a signature. */
export function decoded(text: string): Bytes | undefined {
    return fromBase64(text);
}
