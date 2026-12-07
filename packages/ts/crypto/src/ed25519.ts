// Ed25519 with WebCrypto, checked as strictly as the Rust implementation checks it.
//
// RFC 8032 leaves a verifier room: it may take a key or a signature's point of small order, and a
// point written with a coordinate that is not reduced. Each of those lets one signature fit more
// than one message, or one message have more than one signature, which a verifier that remembers
// what it has seen must not allow. WebCrypto takes some of them on some runtimes, so they are
// refused here before it is asked.

import { type Bytes, hex, joined } from '@nightworksio/lunarlight-bytes';

import { OCTET_STRING, Reader, SEQUENCE, whole } from './der.ts';
import type { PrivateKey } from './private.ts';
import { ED25519_LENGTH, type PublicKey } from './public.ts';

/**
 * A point that fits more than one message, or one that is spelled as only a lenient verifier reads
 * it: the points of small order, and the numbers past the last of the field. Either sign of a point
 * is here, since the sign is taken out before.
 */
const WEAK = new RegExp(
    '^(?:0[01]0{62}|(?:e[c-f]|f.)f{60}7f|' +
        '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05|' +
        'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a)$',
);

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

/**
 * Whether the 32 bytes `point` are a point a strict verifier refuses, in a key or as the first half
 * of a signature: one of small order, or one whose coordinate is not reduced.
 */
export function ed25519Weak(point: Uint8Array): boolean {
    if (point.length !== ED25519_LENGTH) {
        return false;
    }
    const unsigned = Uint8Array.from(point, (byte, at) => (at === 31 ? byte & 0x7f : byte));
    return WEAK.test(hex(unsigned));
}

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
 * key's seed is written into the one PKCS#8 every runtime imports, and wiped once it has signed.
 */
export async function ed25519Signed(
    key: PrivateKey,
    message: Uint8Array<ArrayBuffer>,
): Promise<Bytes | undefined> {
    if (key.kind() !== 'ed25519') {
        return undefined;
    }
    const der = key.exposePkcs8();
    // The kind was read from this structure, so each part of it is where it was then.
    const info = new Reader(whole(der, SEQUENCE));
    info.version();
    info.element(SEQUENCE);
    const seed = whole(info.element(OCTET_STRING), OCTET_STRING) ?? new Uint8Array();
    const pkcs8 = joined([PKCS8_PREFIX, seed]);
    der.fill(0);
    try {
        const imported = await crypto.subtle.importKey('pkcs8', pkcs8, 'Ed25519', false, ['sign']);
        return new Uint8Array(await crypto.subtle.sign('Ed25519', imported, message));
    } finally {
        pkcs8.fill(0);
    }
}
