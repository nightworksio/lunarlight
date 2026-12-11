// A hash named by its algorithm, and the digest of bytes by it, as the Rust crate's `Hash` takes
// them. A format that names the hash of a digest of its own, a TPM by a number or RFC 9530 by a
// key, maps its names onto these.

import type { Bytes } from '@nightworksio/lunarlight-bytes';

import type { Hash } from './algorithm.ts';

/**
 * A hash of FIPS 180-4 a digest is taken with, by the name FIPS 180-4 and Web Crypto give it: every
 * {@link Hash} an algorithm signs over but SHAKE256, which ML-DSA hashes the message with itself.
 * SHA-1 is for what a format names it in and nobody chooses the bytes of.
 */
export type DigestHash = Exclude<Hash, 'SHAKE256'>;

/** Every {@link DigestHash}, shortest first. */
export const DIGEST_HASHES: readonly DigestHash[] = ['SHA-1', 'SHA-256', 'SHA-384', 'SHA-512'];

/** The digest of `bytes` by `hash`. A hash has one answer, so it is the platform's to give. */
export async function digestBy(hash: DigestHash, bytes: Bytes): Promise<Bytes> {
    return new Uint8Array(await crypto.subtle.digest(hash, bytes));
}
