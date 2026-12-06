// Whether a signature is a key's, by WebCrypto, in time that says nothing of where the two
// differ.

import { type Bytes } from '@nightworksio/lunarlight-bytes';

import { hex } from './bytes.ts';
import type { Algorithm } from './catalogue.ts';

/**
 * A point that fits more than one message, or one that is spelled as only a lenient verifier
 * reads it: the points of small order, and the numbers past the last of the field. Either
 * sign of a point is here, since the sign is taken out before.
 */
const WEAK = new RegExp(
    '^(?:0[01]0{62}|(?:e[c-f]|f.)f{60}7f|' +
        '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05|' +
        'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a)$',
);

export async function sha256(content: Bytes): Promise<Bytes> {
    return new Uint8Array(await crypto.subtle.digest('SHA-256', content));
}

/** Whether `signature` is what `key` makes of `content`. */
export async function holds(
    algorithm: Algorithm,
    key: Bytes,
    content: Bytes,
    signature: Bytes,
): Promise<boolean> {
    switch (algorithm) {
        case 'SHA-1':
        case 'SHA-256': {
            const hmac = await hmacKey(algorithm, key);
            return crypto.subtle.verify('HMAC', hmac, signature, content);
        }
        case 'Ed25519':
            return ed25519(key, content, signature);
        case 'Ed25519 of SHA-256':
            return ed25519(key, await sha256(content), signature);
        case 'token': {
            // WebCrypto compares nothing but signatures. Two texts that the key signs the same
            // are the same, and not even the length of the key shows.
            const hmac = await hmacKey('SHA-256', key);
            const expected = await crypto.subtle.sign('HMAC', hmac, key);
            return crypto.subtle.verify('HMAC', hmac, expected, signature);
        }
    }
}

function hmacKey(hash: string, key: Bytes): Promise<CryptoKey> {
    return crypto.subtle.importKey('raw', key, { name: 'HMAC', hash }, false, ['sign', 'verify']);
}

async function ed25519(key: Bytes, content: Bytes, signature: Bytes): Promise<boolean> {
    if (weak(key) || weak(signature.subarray(0, 32))) {
        return false;
    }
    try {
        const imported = await crypto.subtle.importKey('raw', key, 'Ed25519', false, ['verify']);
        return await crypto.subtle.verify('Ed25519', imported, signature, content);
    } catch {
        // Some runtimes refuse bytes that are no key where others find that nothing verifies.
        // Another key may still have made the signature.
        return false;
    }
}

function weak(point: Bytes): boolean {
    const unsigned = Uint8Array.from(point, (byte, at) => (at === 31 ? byte & 0x7f : byte));
    return WEAK.test(hex(unsigned));
}
