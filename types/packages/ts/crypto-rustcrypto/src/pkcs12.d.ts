import { type Bytes, type Random } from '../../bytes/src/index.ts';
import { type PrivateKey, type x509 } from '../../crypto/src/index.ts';
import { type Secret, SecretBytes } from '../../secret/src/index.ts';
/** The iterations each key of a bundle is derived with, where the caller names no other. */
export declare const PKCS12_ITERATIONS = 10000;
/**
 * The fewest iterations a key of a bundle is derived with, unless the bundling asks for fewer by
 * name with `belowFloor`: OpenSSL's and .NET's default too, so that a password on a bundle costs a
 * guess as much as their bundles do.
 */
export declare const FLOOR_PKCS12_ITERATIONS = 10000;
/**
 * The most iterations a key of a bundle is derived with. .NET reads a bundle whose derivations take
 * at most 1,000,000 iterations in all, and a bundle derives three keys; and Cloudflare Workers'
 * WebCrypto derives none past 100,000, so every implementation writes what the others do.
 */
export declare const MOST_PKCS12_ITERATIONS = 100000;
/** The bytes of each salt and of each IV a bundle is written with. */
export declare const PKCS12_SALT_LENGTH = 16;
/**
 * How a bundle is written: under which password, which may be empty, filed under which name, and
 * with how many iterations its keys are derived, {@link PKCS12_ITERATIONS} where it says none, and
 * at least {@link FLOOR_PKCS12_ITERATIONS} unless `belowFloor` says otherwise.
 */
export interface Bundling {
    readonly password: Secret;
    readonly name?: string;
    readonly iterations?: number;
    /**
     * Whether it is written even where its iterations are fewer than the floor. It is for a test,
     * which writes bundles by the hundred, and for a reader that takes fewer iterations and cannot
     * be changed. A bundle written so is as cheap to guess the password of as its iterations say.
     */
    readonly belowFloor?: boolean;
}
/** Why a bundle is not written, by its name in every language. */
export type BundleReason = 'iterations' | 'below_floor' | 'name' | 'unpaired';
/**
 * Why a bundle is not written: `iterations`, `below_floor`, `name` or `unpaired`. A key whose public half is not
 * worked out here, and a source that gives no random bytes, are refused with a `CryptoError`.
 */
export declare class BundleError extends Error {
    readonly name = "BundleError";
    /** Why, by the name a vector expects. */
    readonly kind: BundleReason;
    constructor(kind: BundleReason);
}
/**
 * `certificate` and `key` in a PKCS#12 bundle written as `bundling` says, its salts and IVs drawn
 * from `random`, the host's where none is given. It holds the private key, so it is answered as a
 * secret, named as the key is. It throws the {@link BundleError} `iterations`, `below_floor` or
 * `name` where `bundling` asks for what is not written, `unpaired` where `key` is not the key `certificate` is
 * for, and a `CryptoError` where its public half is not worked out here (`refused`) or `random`
 * gives no bytes (`unsealable`), asked in that order.
 */
export declare function bundled(certificate: x509.Certificate, key: PrivateKey, bundling: Bundling, random?: Random): Promise<SecretBytes>;
/**
 * The key RFC 7292's appendix B derives for a MAC from `password` and `salt` with `iterations` of
 * SHA-256: the hash of a block of the identifier 3, the salt and the password as a `BMPString`
 * ending in two zero bytes, each repeated to a whole number of blocks, hashed again `iterations`
 * less one times. A key of SHA-256's length takes one hash, so the derivation's later rounds are
 * never reached. Every copy it writes of the password, and every key but the last, is wiped once
 * it is hashed. Exported for the tests, which hold it to OpenSSL's.
 */
export declare function macKeyOf(password: string, salt: Bytes, iterations: number): Bytes;
