// Elliptic curve Diffie-Hellman on P-256 with WebCrypto, as the Rust implementation of the ports
// agrees a secret: the `x` coordinate of the point a private scalar makes of a public point.

import type { Bytes } from '@nightworksio/lunarlight-shared';
import {
    type AgreementPrivateKey,
    AgreementPublicKey,
    CryptoError,
    SharedKey,
} from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';

import { isScalar, pointOf, unpaired } from './curves.ts';
import { withBytes } from './wiping.ts';

/** The algorithm WebCrypto agrees with. */
const ECDH = { name: 'ECDH', namedCurve: 'P-256' } as const;

/** Whether the 32 bytes `scalar`, read big-endian, are a scalar of the curve: not zero, and below its order. */
export function takes(scalar: Uint8Array): boolean {
    return isScalar('P-256', scalar);
}

/** The key WebCrypto holds for `scalar`, or nothing where it is none of the curve's. */
export async function privateKey(scalar: Bytes): Promise<CryptoKey | undefined> {
    return takes(scalar) ? imported(scalar) : undefined;
}

/**
 * The key WebCrypto holds for `scalar`, which is one of the curve's. The PKCS #8 written around it
 * is wiped once WebCrypto has its own copy.
 */
export async function imported(scalar: Bytes): Promise<CryptoKey> {
    return withBytes(unpaired('P-256', scalar), (pkcs8) =>
        crypto.subtle.importKey('pkcs8', pkcs8, ECDH, true, ['deriveBits']),
    );
}

/** The key WebCrypto holds for `key`, or nothing where it is none of the curve's; its copy is wiped. */
export async function privateOf(key: AgreementPrivateKey): Promise<CryptoKey | undefined> {
    return withBytes(key.exposeBytes(), privateKey);
}

/** The key WebCrypto holds for `point`, or nothing where it is not on the curve. */
export async function publicKey(point: Bytes): Promise<CryptoKey | undefined> {
    try {
        return await crypto.subtle.importKey('raw', point, ECDH, false, []);
    } catch {
        return undefined;
    }
}

/** The public half of `key`, uncompressed: `0x04`, then `x` and `y`. */
export async function half(key: CryptoKey): Promise<AgreementPublicKey> {
    return AgreementPublicKey.of(await pointOf(key));
}

/** The secret `key` agrees with `other`. */
export async function agree(key: CryptoKey, other: CryptoKey): Promise<Bytes> {
    return new Uint8Array(
        await crypto.subtle.deriveBits({ name: 'ECDH', public: other }, key, 256),
    );
}

/**
 * The secret `key` agrees with `other`, as a shared key that is named after no secret, as Rust's
 * agreed secret is not: refused where `other` is not on the curve or `key` is not a scalar of it.
 */
export async function agreed(
    key: AgreementPrivateKey,
    other: AgreementPublicKey,
): Promise<SharedKey> {
    const refused = new CryptoError('refused', key.name());
    const ours = (await privateOf(key)) ?? throwing(refused);
    const theirs = (await publicKey(other.bytes())) ?? throwing(refused);
    return SharedKey.of(SecretBytes.of(await agree(ours, theirs)));
}

/** The public half of `key`: refused where it is not a scalar of the curve. */
export async function agreementPublic(key: AgreementPrivateKey): Promise<AgreementPublicKey> {
    return half((await privateOf(key)) ?? throwing(new CryptoError('refused', key.name())));
}

/** Throws `error`, where an expression is wanted. */
export function throwing(error: Error): never {
    throw error;
}
