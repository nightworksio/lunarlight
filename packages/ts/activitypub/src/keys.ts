// The keys a delivery is signed and checked with: read as `@nightworksio/lunarlight-crypto` reads
// a key, as the Rust crate reads one with `lunarlight-crypto`, and signed and checked through
// WebCrypto.
//
// What is checked of a key before WebCrypto is asked is what the Rust crate's implementation of the
// ports checks: an RSA key the crypto package's key says is taken, and an Ed25519 key or signature
// that a strict check takes, as `@nightworksio/lunarlight-crypto-rustcrypto` checks it.

import { type Bytes, fromLenientBase64, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    type Curve,
    type KeyKind as Kind,
    Jwk,
    PrivateKey,
    PublicKey as Key,
    signatureFromDer,
    signatureToDer,
} from '@nightworksio/lunarlight-crypto';
import { ed25519Signed, ed25519Verifies } from '@nightworksio/lunarlight-crypto-rustcrypto';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { ActivityPubError, refused } from './error.ts';

/** The kind of a key a delivery is signed and checked with, as `lunarlight-crypto` names it. */
export type KeyKind = Exclude<Kind, 'shared'>;

/** The refusal of a key the implementation would not sign or check with. */
function unsupported(): ActivityPubError {
    return ActivityPubError.signature('crypto', 'the implementation refused the key');
}

/** A public key an actor publishes: what checks a delivery's signature. */
export class PublicKey {
    readonly #key: Key;

    private constructor(key: Key) {
        this.#key = key;
    }

    /** The key the PEM `PUBLIC KEY` or `RSA PUBLIC KEY` block `pem` holds. */
    static fromPem(pem: string): PublicKey {
        try {
            return new PublicKey(Key.fromPem(pem));
        } catch {
            // The crypto package refuses a key it cannot read with a `KeyError`, and nothing else.
            throw refused('bad_key');
        }
    }

    /** The kind of the key, as `lunarlight-crypto` names it. */
    kind(): KeyKind {
        return this.#key.kind() as KeyKind;
    }

    /** How many bits the key has: an RSA key's modulus, or the size of its curve. */
    bits(): number {
        return this.#key.bits();
    }

    /**
     * Whether `signature` is this key's of `message`, as a delivery is signed with a key of its
     * kind. An RSA key that is not taken is refused as a signature's `crypto`, as the Rust crate's
     * implementation refuses it.
     */
    async verifies(message: Bytes, signature: Bytes): Promise<boolean> {
        const material = this.#key.material();
        switch (material.kind) {
            case 'rsa':
                if (!this.#key.takes()) {
                    throw unsupported();
                }
                return check(
                    { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' },
                    this.#key.toSpki(),
                    message,
                    signature,
                );
            case 'ed25519':
                return ed25519Verifies(this.#key, message, signature);
            default: {
                const fixed = signatureFromDer(material.curve, signature);
                return (
                    fixed !== undefined &&
                    check(
                        {
                            name: 'ECDSA',
                            namedCurve: material.curve,
                            hash: hashOf(material.curve),
                        },
                        this.#key.toSpki(),
                        message,
                        fixed,
                    )
                );
            }
        }
    }
}

/** The hash a signature by a key on `curve` is made over. */
function hashOf(curve: Curve): string {
    return curve === 'P-256' ? 'SHA-256' : 'SHA-384';
}

async function check(
    algorithm: RsaHashedImportParams | (EcKeyImportParams & EcdsaParams),
    spki: Bytes,
    message: Bytes,
    signature: Bytes,
): Promise<boolean> {
    try {
        const imported = await crypto.subtle.importKey('spki', spki, algorithm, false, ['verify']);
        return await crypto.subtle.verify(algorithm, imported, signature, message);
    } catch {
        // A point that is not on its curve signed nothing.
        return false;
    }
}

/** A private key a delivery is signed with: its kind, the key, and WebCrypto's key of it. */
export interface Signing {
    readonly kind: KeyKind;
    /** The key, which prints its kind and never itself. */
    readonly key: PrivateKey;
    /** The key as WebCrypto signs with it, where it is not an Ed25519 key. */
    readonly made: CryptoKey | undefined;
}

/**
 * The key the PEM `pem` holds: a PKCS #8 `PRIVATE KEY`, an RSA key's PKCS #1 `RSA PRIVATE KEY`, or
 * an EC key's `EC PRIVATE KEY` (RFC 5915). One that is none is refused as `bad_key`, and an RSA
 * key that is not taken as a signature's `crypto`.
 */
export async function signing(pem: Secret): Promise<Signing> {
    return made(() => PrivateKey.fromPem(pem));
}

/**
 * The private key the JWK `jwk` holds (RFC 7517): an RSA key, an Ed25519 key (RFC 8037), or an EC
 * key on P-256 or P-384. One that is none is refused as `bad_key`, and an RSA key that is not
 * taken as a signature's `crypto`.
 */
export async function signingJwk(jwk: Secret): Promise<Signing> {
    return made(() => Jwk.readSecret(jwk).private());
}

/**
 * The signing key `read` reads: an Ed25519 key as it is, and another as WebCrypto imports it. An
 * RSA key is taken where its public half is, as the crypto package's key says, as the Rust crate's
 * implementation signs only with such a key. A key that is not read, or that WebCrypto does not
 * import, is refused as `bad_key`.
 */
async function made(read: () => PrivateKey | undefined): Promise<Signing> {
    try {
        const key = read() ?? unread();
        const kind = key.kind() as KeyKind;
        if (kind === 'ed25519') {
            return { kind, key, made: undefined };
        }
        const [imported] = algorithms(kind);
        const pkcs8 = key.exposePkcs8();
        try {
            const made = await crypto.subtle.importKey('pkcs8', pkcs8, imported, false, ['sign']);
            if (kind === 'rsa' && !(await taken(pkcs8, imported))) {
                throw unsupported();
            }
            return { kind, key, made };
        } finally {
            pkcs8.fill(0);
        }
    } catch (error) {
        throw error instanceof ActivityPubError ? error : refused('bad_key');
    }
}

function unread(): never {
    throw refused('bad_key');
}

/**
 * Whether the public half of the RSA key `pkcs8` is one that is taken. WebCrypto hands out the
 * numbers of a key only with the rest of it, so a key that can be exported is made for the one
 * reading, and left.
 */
async function taken(
    pkcs8: Bytes,
    imported: RsaHashedImportParams | EcKeyImportParams,
): Promise<boolean> {
    const numbers = await crypto.subtle.exportKey(
        'jwk',
        await crypto.subtle.importKey('pkcs8', pkcs8, imported, true, ['sign']),
    );
    return Key.rsa(exported(numbers.n), exported(numbers.e)).takes();
}

/** The bytes of a number of a key WebCrypto exported, which writes every one in base64url. */
function exported(number: string | undefined): Bytes {
    return fromLenientBase64(String(number).replaceAll('-', '+').replaceAll('_', '/'));
}

/** What WebCrypto imports a key of `kind` as, and signs with it as. */
function algorithms(
    kind: Exclude<KeyKind, 'ed25519'>,
): [RsaHashedImportParams | EcKeyImportParams, AlgorithmIdentifier | EcdsaParams] {
    if (kind === 'rsa') {
        return [{ name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }, 'RSASSA-PKCS1-v1_5'];
    }
    const curve: Curve = kind === 'ec_p256' ? 'P-256' : 'P-384';
    return [
        { name: 'ECDSA', namedCurve: curve },
        { name: 'ECDSA', hash: hashOf(curve) },
    ];
}

/** `key`'s signature of `message`, as the `Signature` header carries it: an ECDSA one as DER. */
export async function sign(key: Signing, message: string): Promise<Bytes> {
    if (key.made === undefined) {
        return (await ed25519Signed(key.key, utf8(message))) ?? unsigned();
    }
    const kind = key.kind as Exclude<KeyKind, 'ed25519'>;
    const signature = new Uint8Array(
        await crypto.subtle.sign(algorithms(kind)[1], key.made, utf8(message)),
    );
    if (kind === 'rsa') {
        return signature;
    }
    return signatureToDer(kind === 'ec_p256' ? 'P-256' : 'P-384', signature) ?? unsigned();
}

function unsigned(): never {
    throw unsupported();
}
