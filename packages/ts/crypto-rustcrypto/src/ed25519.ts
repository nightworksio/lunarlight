// Ed25519 with WebCrypto, checked as strictly as the Rust implementation of the ports checks it.
//
// RFC 8032 leaves a verifier room: it may take a key or a signature's point of small order, and a
// point written with a coordinate that is not reduced. Each of those lets one signature fit more
// than one message, or one message have more than one signature, which a verifier that remembers
// what it has seen must not allow. WebCrypto takes some of them on some runtimes, so they are
// refused here before it is asked, from the list `@nightworksio/lunarlight-crypto`'s `ed25519Weak`
// holds for every implementation of the ports.

import { type Bytes, joined } from '@nightworksio/lunarlight-shared';
import {
    ED25519_PKCS8_PREFIX,
    Ed25519Pkcs8,
    type PrivateKey,
    PublicKey,
    ed25519Weak,
} from '@nightworksio/lunarlight-crypto';

/** The bytes of a signature: a point and a scalar. */
const SIGNATURE_LENGTH = 64;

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
 * The PKCS#8 every runtime imports the Ed25519 key `key` from, its seed after the crypto package's
 * prefix, and the public key `key` carries, where it carries one: the seed read as the crypto
 * package reads it, so that every way a key is written reads here as it does in every
 * implementation. Nothing where it is a key of another kind, or one that package's reader refuses.
 * The copies of the key it reads are wiped once it has.
 */
export function ed25519Imported(
    key: PrivateKey,
): { pkcs8: Uint8Array<ArrayBuffer>; carried: Bytes | undefined } | undefined {
    const der = key.exposePkcs8();
    let read: Ed25519Pkcs8;
    try {
        read = Ed25519Pkcs8.read(der);
    } catch {
        return undefined;
    } finally {
        der.fill(0);
    }
    const seed = read.exposeSeed();
    const pkcs8 = joined([ED25519_PKCS8_PREFIX, seed]);
    seed.fill(0);
    return { pkcs8, carried: read.public() };
}

/**
 * The Ed25519 signature of `message` by `key`, and nothing where it is a key of another kind or
 * one that carries a public key that does not check it: that key would sign what nobody checks.
 * The seed is written into the one PKCS#8 every runtime imports, which is wiped once it has signed.
 */
export async function ed25519Signed(
    key: PrivateKey,
    message: Uint8Array<ArrayBuffer>,
): Promise<Bytes | undefined> {
    const imported = ed25519Imported(key);
    if (imported === undefined) {
        return undefined;
    }
    const { pkcs8, carried } = imported;
    let signature: Uint8Array<ArrayBuffer>;
    try {
        const made = await crypto.subtle.importKey('pkcs8', pkcs8, 'Ed25519', false, ['sign']);
        signature = new Uint8Array(await crypto.subtle.sign('Ed25519', made, message));
    } finally {
        pkcs8.fill(0);
    }
    const holds =
        carried === undefined ||
        (await ed25519Verifies(PublicKey.ed25519(carried), message, signature));
    return holds ? signature : undefined;
}
