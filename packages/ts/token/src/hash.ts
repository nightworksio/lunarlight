// A token kept as the SHA-256 of itself.

import { sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { Secret, inspectedAs } from '@nightworksio/lunarlight-secret';

import { HASH_PREFIX } from './bounds.ts';
import { TokenError } from './error.ts';
import { handed, hashHolds, hashed } from './wasm.ts';

/** The digits of a kept hash, as they are written. */
const HEX = /^[0-9a-f]{64}$/;

/**
 * A token kept as the SHA-256 of itself, written `sha256:` and 64 lowercase hex digits.
 *
 * Whoever issues a token keeps this and never the token, so a copy of the store opens nothing: a
 * token has 128 bits or more of random in it, so its hash cannot be guessed back. Two are compared
 * in constant time, so a lookup by a presented token does not tell how much of a kept hash it
 * matched.
 */
export class Hash {
    readonly #hex: string;

    private constructor(hexDigits: string) {
        this.#hex = hexDigits;
    }

    /** The hash of `token`, as it is presented. */
    static of(token: string): Hash {
        const asked = handed();
        return asked === undefined
            ? new Hash(hex(sha256(utf8(token))))
            : Hash.read(hashed(asked, token));
    }

    /** The hash a store kept, as `toString` writes it; refused as `bad_hash` where it is not so. */
    static read(written: string): Hash {
        if (!written.startsWith(HASH_PREFIX)) {
            throw new TokenError('bad_hash');
        }
        return Hash.readHex(written.slice(HASH_PREFIX.length));
    }

    /**
     * The hash whose digits alone are `hexDigits`, as {@link hex} writes them: for a store that keeps
     * the SHA-256 of a token and no name of what worked it out. Its caller vouches that they are a
     * SHA-256. Refused as `bad_hash` where they are not 64 lowercase hex digits, the prefix before
     * them among it, so neither this nor {@link read} stands in for the other.
     */
    static readHex(hexDigits: string): Hash {
        if (!HEX.test(hexDigits)) {
            throw new TokenError('bad_hash');
        }
        return new Hash(hexDigits);
    }

    /**
     * The first of `hashes` that `token` is the hash of, where one is, each compared in constant
     * time: what a caller that keeps a few hashes of one owner looks a presented token up by.
     */
    static among(hashes: Iterable<Hash>, token: string): Hash | undefined {
        const presented = Hash.of(token);
        for (const hash of hashes) {
            if (hash.equals(presented)) {
                return hash;
            }
        }
        return undefined;
    }

    /** The 64 lowercase hex digits, without the prefix. */
    hex(): string {
        return this.#hex;
    }

    /** Whether this is the hash of `token`, compared in constant time. */
    holds(token: string): boolean {
        const asked = handed();
        return asked === undefined
            ? this.equals(Hash.of(token))
            : hashHolds(asked, this.toString(), token);
    }

    /** Whether the two are the same hash, compared in constant time. */
    equals(other: Hash): boolean {
        return new Secret(this.#hex).sameAs(new Secret(other.#hex));
    }

    /** `sha256:` and the hex digits. */
    toString(): string {
        return HASH_PREFIX + this.#hex;
    }

    /** As `toString` writes it: a hash is no secret. */
    toJSON(): string {
        return this.toString();
    }
}

// Node's inspector shows it as the Rust crate's `Debug` does, by its prefix and its digits: a hash
// is no secret, and a private field shows nothing.
inspectedAs(Hash, 'Hash', (hash) => ({ hash: hash.toString() }));
