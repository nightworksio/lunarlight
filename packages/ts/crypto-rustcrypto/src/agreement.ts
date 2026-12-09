// Elliptic curve Diffie-Hellman on P-256 with WebCrypto, as the Rust implementation of the ports
// agrees a secret: the `x` coordinate of the point a private scalar makes of a public point.

import { type Bytes, fromLenientBase64, joined } from '@nightworksio/lunarlight-bytes';
import {
    type AgreementPrivateKey,
    AgreementPublicKey,
    CryptoError,
    SharedKey,
} from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';

/** The algorithm WebCrypto agrees with. */
const ECDH = { name: 'ECDH', namedCurve: 'P-256' } as const;

/** The order of P-256, big-endian: a scalar is below it. */
const ORDER = fromLenientBase64('/////wAAAAD//////////7zm+q2nF56E87nKwvxjJVE=');

/** A PKCS#8 of RFC 5915's `ECPrivateKey` on P-256 up to its scalar, with no public key in it. */
const PKCS8_PREFIX = fromLenientBase64('MEECAQAwEwYHKoZIzj0CAQYIKoZIzj0DAQcEJzAlAgEBBCA=');

/** The bytes a coordinate of a JWK writes, in base64url as every runtime writes it. */
function coordinate(written: unknown): Bytes {
    return fromLenientBase64(String(written).replaceAll('-', '+').replaceAll('_', '/'));
}

/** Whether the 32 bytes `scalar` are a scalar of the curve: not zero, and below its order. */
export function takes(scalar: Uint8Array): boolean {
    if (scalar.length !== ORDER.length || scalar.every((byte) => byte === 0)) {
        return false;
    }
    const differs = scalar.findIndex((byte, at) => byte !== ORDER[at]);
    return differs >= 0 && Number(scalar[differs]) < Number(ORDER[differs]);
}

/** The key WebCrypto holds for `scalar`, or nothing where it is none of the curve's. */
export async function privateKey(scalar: Bytes): Promise<CryptoKey | undefined> {
    return takes(scalar) ? imported(scalar) : undefined;
}

/** The key WebCrypto holds for `scalar`, which is one of the curve's. */
export async function imported(scalar: Bytes): Promise<CryptoKey> {
    return crypto.subtle.importKey('pkcs8', joined([PKCS8_PREFIX, scalar]), ECDH, true, [
        'deriveBits',
    ]);
}

/** The key WebCrypto holds for `point`, or nothing where it is not on the curve. */
export async function publicKey(point: Bytes): Promise<CryptoKey | undefined> {
    try {
        return await crypto.subtle.importKey('raw', point, ECDH, true, []);
    } catch {
        return undefined;
    }
}

/** The public half of `key`, uncompressed: `0x04`, then `x` and `y`. */
export async function half(key: CryptoKey): Promise<AgreementPublicKey> {
    const written = await crypto.subtle.exportKey('jwk', key);
    return AgreementPublicKey.of(
        joined([Uint8Array.of(4), coordinate(written.x), coordinate(written.y)]),
    );
}

/** The secret `key` agrees with `other`. */
export async function agree(key: CryptoKey, other: CryptoKey): Promise<Bytes> {
    return new Uint8Array(
        await crypto.subtle.deriveBits({ name: 'ECDH', public: other }, key, 256),
    );
}

/**
 * The secret `key` agrees with `other`, as a shared key that is named after no secret, as Rust's
 * and PHP's agreed secret is not: refused where `other` is not on the curve or `key` is not a
 * scalar of it.
 */
export async function agreed(
    key: AgreementPrivateKey,
    other: AgreementPublicKey,
): Promise<SharedKey> {
    const refused = new CryptoError('refused', key.name());
    const ours = (await privateKey(key.exposeBytes())) ?? throwing(refused);
    const theirs = (await publicKey(other.bytes())) ?? throwing(refused);
    return SharedKey.of(SecretBytes.of(await agree(ours, theirs)));
}

/** The public half of `key`: refused where it is not a scalar of the curve. */
export async function agreementPublic(key: AgreementPrivateKey): Promise<AgreementPublicKey> {
    return half(
        (await privateKey(key.exposeBytes())) ?? throwing(new CryptoError('refused', key.name())),
    );
}

/** Throws `error`, where an expression is wanted. */
export function throwing(error: Error): never {
    throw error;
}
