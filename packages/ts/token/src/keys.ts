// Every key a token is read under, and the claims of a token that holds.

import { secondInDate } from '@nightworksio/lunarlight-bytes';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { type Algorithm, PublicKey, SharedKey } from '@nightworksio/lunarlight-crypto';
import { verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { ED25519_BYTES, HMAC_BYTES, LEEWAY, MOST_LIFE } from './bounds.ts';
import { TokenError } from './error.ts';
import { at, name, read, signed } from './format.ts';
import { Hash } from './hash.ts';
import { keyId, strong } from './signing.ts';
import { handed, read as readThrough } from './wasm.ts';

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
export class Claims {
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
    constructor(
        keyId: string,
        purpose: string,
        issued: Date,
        expires: Date,
        subject: string | undefined,
        spend: Spend,
    ) {
        this.keyId = keyId;
        this.purpose = purpose;
        this.issued = issued;
        this.expires = expires;
        this.subject = subject;
        this.spend = spend;
    }

    /** The hash of the token, which its owner kept in its place. */
    hash(): Hash {
        return this.spend.hash;
    }

    /**
     * The claims, where the token is used for the first time: `written` is whether the caller's
     * store took `spend.hash` as the first to write it, by one compare-and-set, never a read and
     * then a write, which two requests at once would both pass. Refused as `already_used` where it
     * did not.
     */
    once(written: boolean): this {
        if (!written) {
            throw new TokenError('already_used');
        }
        return this;
    }
}

/**
 * Every key a token is read under, by its id. The key that signs new tokens is one of them, and
 * the keys it replaced stay until the last token they signed has expired, so a key is rotated
 * without a token in flight being refused.
 */
export class Keys {
    readonly #keys: readonly (readonly [string, SharedKey | PublicKey])[];

    private constructor(keys: readonly (readonly [string, SharedKey | PublicKey])[]) {
        this.#keys = keys;
    }

    /** No keys yet: every token is refused as `unknown_key` until one is added. */
    static none(): Keys {
        return new Keys([]);
    }

    /**
     * These keys and the shared key `key`, by `id`, that reads HMAC-SHA-256; refused as
     * `bad_key_id` where `id` is no key id or names a key already here, and as `weak_key` where
     * `key` is shorter than `FEWEST_KEY_BYTES`.
     */
    hmac(id: string, key: SharedKey): Keys {
        return this.#with(this.#fresh(id), strong(key));
    }

    /**
     * These keys and the public key `key`, by `id`, that reads Ed25519; refused as `bad_key_id`
     * where `id` is no key id or names a key already here, and as `wrong_key` where `key` is not an
     * Ed25519 key.
     */
    ed25519(id: string, key: PublicKey): Keys {
        const fresh = this.#fresh(id);
        if (key.kind() !== 'ed25519') {
            throw new TokenError('wrong_key');
        }
        return this.#with(fresh, key);
    }

    /** The ids of the keys, in the order they were added. */
    ids(): string[] {
        return this.#keys.map(([id]) => id);
    }

    /** How many keys there are. */
    get size(): number {
        return this.#keys.length;
    }

    /**
     * The claims of `presented`, where it is a token for what `expect` says, signed under one of
     * these keys, at the time `clock` reads.
     *
     * It is read in this order, and refused at the first step it fails: the purpose expected
     * (`bad_purpose`), the form (`malformed`), the version (`unknown_version`), the key id
     * (`unknown_key`), the signature (`bad_signature`), the purpose (`wrong_purpose`) and the times
     * (`not_yet_valid`, `expired`). Nothing a token claims is believed before its signature holds.
     */
    async read(clock: Clock, presented: string, expect: Expect): Promise<Claims> {
        const asked = handed();
        if (asked !== undefined) {
            const leeway = leewayOf(expect.leeway ?? LEEWAY);
            const said = await readThrough(
                asked,
                this.#keys,
                clock,
                presented,
                expect.purpose,
                leeway,
            );
            return new Claims(
                said.key_id,
                said.purpose,
                at(said.issued),
                at(said.expires),
                said.subject ?? undefined,
                { hash: Hash.read(said.hash), until: at(said.until) },
            );
        }
        if (!name(expect.purpose)) {
            throw new TokenError('bad_purpose');
        }
        const parts = read(presented);
        const key = this.#key(parts.keyId);
        if (key === undefined) {
            throw new TokenError('unknown_key');
        }
        if (!(await holds(key, signed(parts.signed), parts.signature))) {
            throw new TokenError('bad_signature');
        }
        if (parts.purpose !== expect.purpose) {
            throw new TokenError('wrong_purpose');
        }
        const now = secondInDate(clock.now());
        const leeway = leewayOf(expect.leeway ?? LEEWAY);
        if (now + leeway < parts.issued) {
            throw new TokenError('not_yet_valid');
        }
        const until = parts.expires + leeway;
        // A clock that reads no time reads no token as in its life.
        if (Number.isNaN(now) || now >= until) {
            throw new TokenError('expired');
        }
        return new Claims(
            parts.keyId,
            parts.purpose,
            at(parts.issued),
            at(parts.expires),
            parts.subject,
            {
                hash: Hash.of(presented),
                until: at(until),
            },
        );
    }

    /** Each id and the algorithm its key reads, never a key. */
    toJSON(): Record<string, Algorithm> {
        return Object.fromEntries(
            this.#keys.map(([id, key]) => [
                id,
                key instanceof SharedKey ? 'HmacSha256' : 'Ed25519',
            ]),
        );
    }

    #key(id: string): SharedKey | PublicKey | undefined {
        return this.#keys.find(([held]) => held === id)?.[1];
    }

    #fresh(id: string): string {
        if (this.#key(keyId(id)) !== undefined) {
            throw new TokenError('bad_key_id');
        }
        return id;
    }

    #with(id: string, key: SharedKey | PublicKey): Keys {
        return new Keys([...this.#keys, [id, key]]);
    }
}

/**
 * Whether `signature` is `key`'s of `message`. A signature of another length than the key's is
 * checked by no key of its kind, and refused without asking; a key that could not check is
 * `crypto`.
 */
async function holds(
    key: SharedKey | PublicKey,
    message: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
    const shared = key instanceof SharedKey;
    if (signature.length !== (shared ? HMAC_BYTES : ED25519_BYTES)) {
        return false;
    }
    try {
        return await verify(shared ? 'HmacSha256' : 'Ed25519', key, message, signature);
    } catch (error) {
        throw new TokenError('crypto', String(error));
    }
}

/** `asked` as whole seconds from none to `MOST_LIFE`, so no leeway makes a token last for ever. */
function leewayOf(asked: number): number {
    return Number.isNaN(asked) ? 0 : Math.min(Math.max(Math.floor(asked), 0), MOST_LIFE);
}

// Node's inspector shows each id and the algorithm its key reads, as the Rust crate's `Debug` does,
// and never a key.
inspectedAs(Keys, 'Keys', (keys) => keys.toJSON());
