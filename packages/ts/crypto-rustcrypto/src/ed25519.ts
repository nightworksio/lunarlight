// Ed25519 with WebCrypto, checked as strictly as the Rust implementation of the ports checks it.
//
// RFC 8032 leaves a verifier room: it may take a key or a signature's point of small order, and a
// point written with a coordinate that is not reduced. Each of those lets one signature fit more
// than one message, or one message have more than one signature, which a verifier that remembers
// what it has seen must not allow. WebCrypto takes some of them on some runtimes, so they are
// refused here before it is asked, from the list `@nightworksio/lunarlight-crypto`'s `ed25519Weak`
// holds for every implementation of the ports.

import { type Bytes, joined } from '@nightworksio/lunarlight-bytes';
import { type PrivateKey, type PublicKey, ed25519Weak } from '@nightworksio/lunarlight-crypto';

/** The bytes of a signature: a point and a scalar. */
const SIGNATURE_LENGTH = 64;

/** The PKCS#8 of RFC 8410 up to the seed, which is how every runtime imports an Ed25519 key. */
const PKCS8_PREFIX = Uint8Array.of(
    0x30,
    0x2e,
    0x02,
    0x01,
    0x00,
    0x30,
    0x05,
    0x06,
    0x03,
    0x2b,
    0x65,
    0x70,
    0x04,
    0x22,
    0x04,
    0x20,
);

/** Whether `signature` is the Ed25519 signature of `message` by `key`. A key of another kind signed nothing. */
export async function ed25519Verifies(
    key: PublicKey,
    message: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
    const material = key.material();
    if (
        material.kind !== 'ed25519' ||
        signature.length !== SIGNATURE_LENGTH ||
        ed25519Weak(material.key) ||
        ed25519Weak(signature.subarray(0, 32))
    ) {
        return false;
    }
    try {
        const imported = await crypto.subtle.importKey('raw', material.key, 'Ed25519', false, [
            'verify',
        ]);
        return await crypto.subtle.verify('Ed25519', imported, signature, message);
    } catch {
        // Some runtimes refuse bytes that are no point where others find that nothing verifies.
        return false;
    }
}

/**
 * The Ed25519 signature of `message` by `key`, and nothing where it is a key of another kind. The
 * seed the key exposes is written into the one PKCS#8 every runtime imports, and both are wiped
 * once it has signed.
 */
export async function ed25519Signed(
    key: PrivateKey,
    message: Uint8Array<ArrayBuffer>,
): Promise<Bytes | undefined> {
    const seed = key.exposeEd25519Seed();
    if (seed === undefined) {
        return undefined;
    }
    const pkcs8 = joined([PKCS8_PREFIX, seed]);
    seed.fill(0);
    try {
        const imported = await crypto.subtle.importKey('pkcs8', pkcs8, 'Ed25519', false, ['sign']);
        return new Uint8Array(await crypto.subtle.sign('Ed25519', imported, message));
    } finally {
        pkcs8.fill(0);
    }
}
