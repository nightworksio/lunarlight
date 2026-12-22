import type { Clock } from '../../clock/src/index.ts';
import { type Algorithm, PublicKey, SharedKey } from '../../crypto/src/index.ts';
import { Hash } from './hash.ts';
/**
 * What a token is read for: the purpose it must carry, and how far the clocks may be apart. The
 * leeway forgives a token issued by a host whose clock is a little ahead, and one presented a
 * little after it expired; it is at most `MOST_LIFE`, so no leeway makes a token last for ever.
 */
export interface Expect {
    /** The purpose the token must have been minted for. */
    readonly purpose: string;
    /** The seconds the clocks may be apart, `LEEWAY` where it is left out: less than none is none. */
    readonly leeway?: number | undefined;
}
/**
 * How a token used once is spent: the key the caller's store writes it under, by one
 * compare-and-set that succeeds only where nothing is there yet, and how long that key is kept.
 * Nothing here reads or writes a store.
 */
export interface Spend {
    /** The key the store writes, the token's hash, which opens nothing. */
    readonly hash: Hash;
    /** When the store may forget it: the token's expiry and the leeway. */
    readonly until: Date;
}
/** What a token that holds says, once its signature, its purpose and its times were checked. */
export declare class Claims {
    /** The id of the key it was signed under. */
    readonly keyId: string;
    /** What it is for: the purpose that was expected. */
    readonly purpose: string;
    /** The second it was issued at. */
    readonly issued: Date;
    /** The second it expires at. */
    readonly expires: Date;
    /** What it is about, in the words of whoever minted it, where they wrote it. */
    readonly subject: string | undefined;
    /** How it is spent, where it is used once. */
    readonly spend: Spend;
    /** @internal */
    constructor(keyId: string, purpose: string, issued: Date, expires: Date, subject: string | undefined, spend: Spend);
    /** The hash of the token, which its owner kept in its place. */
    hash(): Hash;
    /**
     * The claims, where the token is used for the first time: `written` is whether the caller's
     * store took `spend.hash` as the first to write it, by one compare-and-set, never a read and
     * then a write, which two requests at once would both pass. Refused as `already_used` where it
     * did not.
     */
    once(written: boolean): this;
}
/**
 * Every key a token is read under, by its id. The key that signs new tokens is one of them, and
 * the keys it replaced stay until the last token they signed has expired, so a key is rotated
 * without a token in flight being refused.
 */
export declare class Keys {
    #private;
    private constructor();
    /** No keys yet: every token is refused as `unknown_key` until one is added. */
    static none(): Keys;
    /**
     * These keys and the shared key `key`, by `id`, that reads HMAC-SHA-256; refused as
     * `bad_key_id` where `id` is no key id or names a key already here, and as `weak_key` where
     * `key` is shorter than `FEWEST_KEY_BYTES`.
     */
    hmac(id: string, key: SharedKey): Keys;
    /**
     * These keys and the public key `key`, by `id`, that reads Ed25519; refused as `bad_key_id`
     * where `id` is no key id or names a key already here, and as `wrong_key` where `key` is not an
     * Ed25519 key.
     */
    ed25519(id: string, key: PublicKey): Keys;
    /** The ids of the keys, in the order they were added. */
    ids(): string[];
    /** How many keys there are. */
    get size(): number;
    /**
     * The claims of `presented`, where it is a token for what `expect` says, signed under one of
     * these keys, at the time `clock` reads.
     *
     * It is read in this order, and refused at the first step it fails: the purpose expected
     * (`bad_purpose`), the form (`malformed`), the version (`unknown_version`), the key id
     * (`unknown_key`), the signature (`bad_signature`), the purpose (`wrong_purpose`) and the times
     * (`not_yet_valid`, `expired`). Nothing a token claims is believed before its signature holds.
     */
    read(clock: Clock, presented: string, expect: Expect): Promise<Claims>;
    /** Each id and the algorithm its key reads, never a key. */
    toJSON(): Record<string, Algorithm>;
}
