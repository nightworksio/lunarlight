import type { Clock } from '../../clock/src/index.ts';
import { type Algorithm, PrivateKey, SharedKey } from '../../crypto/src/index.ts';
import { type Random } from '../../crypto-rustcrypto/src/index.ts';
import type { Hash } from './hash.ts';
import { Token } from './token.ts';
/** What a token is minted for. */
export interface Mint {
    /** What the token is for, such as `invite`: a token for one purpose never opens another. */
    readonly purpose: string;
    /**
     * How many seconds it lasts from the second it is issued, from 1 to `MOST_LIFE`: its whole
     * seconds, as the Rust crate counts a `Duration`'s, so 1.5 lasts one second and 0.5 none.
     */
    readonly lasts: number;
    /**
     * What it is about, in the caller's own words, such as the id of the project an invite is to:
     * 1 to `MOST_SUBJECT_BYTES` bytes of UTF-8, written into the token where anyone who holds it
     * reads it, so an id and never a secret.
     */
    readonly subject?: string | undefined;
}
/** A token that was minted, with what its owner keeps of it. */
export interface Minted {
    /** The token, to write into the link it is sent in. */
    readonly token: Token;
    /** The hash its owner keeps in its place: the store never holds the token. */
    readonly hash: Hash;
    /** The second it was issued at. */
    readonly issued: Date;
    /** The second it expires at. */
    readonly expires: Date;
}
/** `id`, where it is a key id; refused as `bad_key_id` where it is not. */
export declare function keyId(id: string): string;
/** `key`, where it is long enough to sign a token with; refused as `weak_key` where it is not. */
export declare function strong(key: SharedKey): SharedKey;
/**
 * The one key new tokens are signed with, by its id.
 *
 * HMAC-SHA-256 under a shared key is the default: the application that mints a token is the one
 * that reads it. Ed25519 is for one that mints tokens another reads, which holds only the public
 * half. The key, not the token, says which: a token names no algorithm, so none can be asked for.
 * A key is rotated by signing with a new one while `Keys` still reads under the old.
 */
export declare class Signing {
    #private;
    private constructor();
    /**
     * The shared key `key`, by `id`, that signs with HMAC-SHA-256; refused as `bad_key_id` where
     * `id` is no key id, and as `weak_key` where `key` is shorter than `FEWEST_KEY_BYTES`.
     */
    static hmac(id: string, key: SharedKey): Signing;
    /**
     * The private key `key`, by `id`, that signs with Ed25519; refused as `bad_key_id` where `id` is
     * no key id, and as `wrong_key` where `key` is not an Ed25519 key.
     */
    static ed25519(id: string, key: PrivateKey): Signing;
    /** The id written into every token it signs. */
    id(): string;
    /** The algorithm its key signs with. */
    algorithm(): Algorithm;
    /**
     * A token as `mint` asks, signed with this key, issued at the second `clock` reads, with its
     * nonce drawn from `random`, the host's own where none is given.
     *
     * It is refused, in the order they are asked, as `bad_purpose`, `bad_lasts` and `bad_subject`
     * where `mint` is outside what a token carries, `bad_time` where the clock reads before 1970 or
     * so late that the token would expire past `MOST_SECOND`, `unrandom` where `random` had no
     * bytes to give, and `crypto` where the key could not sign.
     */
    mint(clock: Clock, mint: Mint, random?: Random): Promise<Minted>;
    /** Its id and its algorithm, never its key. */
    toJSON(): {
        id: string;
        algorithm: Algorithm;
    };
}
