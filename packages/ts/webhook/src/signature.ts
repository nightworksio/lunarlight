// Whether a signature is a key's, by the crypto-rustcrypto package, in time that says nothing of
// where the two differ.

import { type Bytes } from '@nightworksio/lunarlight-bytes';
import { PublicKey } from '@nightworksio/lunarlight-crypto';
import { ed25519Verifies, mac, macHolds } from '@nightworksio/lunarlight-crypto-rustcrypto';

import type { Algorithm } from './catalogue.ts';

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
        case 'SHA-256':
            return macHolds(algorithm, key, content, signature);
        case 'Ed25519':
            return ed25519(key, content, signature);
        case 'Ed25519 of SHA-256':
            return ed25519(key, await sha256(content), signature);
        case 'token':
            // WebCrypto compares nothing but signatures. Two texts that the key signs the same
            // are the same, and not even the length of the key shows.
            return macHolds('SHA-256', key, signature, await mac('SHA-256', key, key));
    }
}

/**
 * Whether `signature` is the Ed25519 signature of `content` by the 32 bytes `key`, refused as
 * `lunarlight-crypto` refuses what a lenient verifier accepts: a key or a point that fits more than
 * one message, or one spelled as only a lenient verifier reads it.
 */
async function ed25519(key: Bytes, content: Bytes, signature: Bytes): Promise<boolean> {
    let checking: PublicKey;
    try {
        checking = PublicKey.ed25519(key);
    } catch {
        return false;
    }
    return ed25519Verifies(checking, content, signature);
}
