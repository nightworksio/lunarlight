// A hash named by its algorithm, and the digest of bytes by it, as the Rust crate's `Hash` takes
// them. A format that names the hash of a digest of its own, a TPM by a number or RFC 9530 by a
// key, maps its names onto these.

import { type Bytes, sha256 } from '@nightworksio/lunarlight-shared';

import type { Hash } from './algorithm.ts';

/**
 * A hash of FIPS 180-4 a digest is taken with, by the name FIPS 180-4 and Web Crypto give it: every
 * {@link Hash} an algorithm signs over but SHAKE256, which ML-DSA hashes the message with itself.
 * SHA-1 is for what a format names it in and nobody chooses the bytes of.
 */
export type DigestHash = Exclude<Hash, 'SHAKE256'>;

/** Every {@link DigestHash}, shortest first. */
export const DIGEST_HASHES: readonly DigestHash[] = ['SHA-1', 'SHA-256', 'SHA-384', 'SHA-512'];

/**
 * The {@link DigestHash} `name` names, in that case alone, as the Rust crate's `Hash::named` finds
 * one: `SHA-256`, and not `sha-256`, which Web Crypto would take as well.
 */
export function digestHashNamed(name: string): DigestHash | undefined {
    return DIGEST_HASHES.find((hash) => hash === name);
}

/**
 * The digest of `bytes` by `hash`. A hash has one answer, so SHA-256 is `shared`', as every other
 * SHA-256 here is, and each hash `bytes` does not have is the platform's to give. The name is held
 * to {@link digestHashNamed} first, so a caller without types that hands over a name in another
 * case, or one of Web Crypto's own, is refused with a `TypeError`, as the crate holds none but its
 * own. So is one that hands over an `ArrayBuffer` or a view of wider elements: `shared`' SHA-256
 * reads elements of a byte, and would answer the digest of no bytes for a buffer.
 */
export async function digestBy(hash: DigestHash, bytes: Bytes): Promise<Bytes> {
    const named = digestHashNamed(hash);
    if (named === undefined) {
        throw new TypeError(`no hash is named ${JSON.stringify(hash)}`);
    }
    if (bytes.BYTES_PER_ELEMENT !== 1) {
        throw new TypeError('what is digested is no array of bytes');
    }
    return named === 'SHA-256'
        ? sha256(bytes)
        : new Uint8Array(await crypto.subtle.digest(named, bytes));
}
