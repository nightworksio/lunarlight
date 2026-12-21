import type { Bytes } from '../../bytes/src/index.ts';
import type { Hash } from './algorithm.ts';
/**
 * A hash of FIPS 180-4 a digest is taken with, by the name FIPS 180-4 and Web Crypto give it: every
 * {@link Hash} an algorithm signs over but SHAKE256, which ML-DSA hashes the message with itself.
 * SHA-1 is for what a format names it in and nobody chooses the bytes of.
 */
export type DigestHash = Exclude<Hash, 'SHAKE256'>;
/** Every {@link DigestHash}, shortest first. */
export declare const DIGEST_HASHES: readonly DigestHash[];
/**
 * The {@link DigestHash} `name` names, in that case alone, as the Rust crate's `Hash::named` finds
 * one: `SHA-256`, and not `sha-256`, which Web Crypto would take as well.
 */
export declare function digestHashNamed(name: string): DigestHash | undefined;
/**
 * The digest of `bytes` by `hash`. A hash has one answer, so it is the platform's to give; the
 * name is held to {@link digestHashNamed} first, so a caller without types that hands over a name
 * in another case, or one of Web Crypto's own, is refused with a `TypeError`, as the crate holds
 * none but its own.
 */
export declare function digestBy(hash: DigestHash, bytes: Bytes): Promise<Bytes>;
