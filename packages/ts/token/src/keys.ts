// Every key a token is read under, and the claims of a token that holds.

import { secondInDate, utf8 } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { type Algorithm, Compact, PublicKey, SharedKey } from '@nightworksio/lunarlight-crypto';
import { dateOf } from '@nightworksio/lunarlight-handoff';
import { verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { ED25519_BYTES, HMAC_BYTES, LEEWAY, MOST_LIFE, MOST_TOKEN_BYTES } from './bounds.ts';
import { type Kind, TokenError, unsignable } from './error.ts';
import { type Said, at, carried, isFor, purposed, said, typ } from './format.ts';
import { Hash } from './hash.ts';
import { keyId, strong } from './signing.ts';
import { handed, read as readThrough } from './wasm.ts';

/**
 * What a token is read for: the purpose it must carry, who must have made it for whom where that is
 * named, and how far the clocks may be apart.
 *
 * The leeway forgives a token issued by a host whose clock is a little ahead, and one presented a
 * little after it expired; it is at most `MOST_LIFE`, so no leeway makes a token last for ever.
 */
export interface Expect {
    /** The purpose the token must have been minted for. */
    readonly purpose: string;
    /** The seconds the clocks may be apart, `LEEWAY` where it is left out: less than none is none. */
    readonly leeway?: number | undefined;
    /**
     * Who must have made it: a token that says another did, or says nothing, is refused. Where it is
     * left out, who a token says made it is not asked, and `Claims.issuer` says it.
     */
    readonly issuer?: string | undefined;
    /**
     * Who the reader is: a token for others, or one that does not say whom it is for, is refused.
     * Where it is left out, a token that says whom it is for is refused too, since it is not said to
     * be the reader.
     */
    readonly audience?: string | undefined;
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
    /** Who it says made it, where it says: the issuer that was expected, where one was. */
    readonly issuer: string | undefined;
    /** How it is spent, where it is used once. */
    readonly spend: Spend;

    /** @internal */
    constructor(
        keyId: string,
        purpose: string,
        issued: Date,
        expires: Date,
        subject: string | undefined,
        issuer: string | undefined,
        spend: Spend,
    ) {
        this.keyId = keyId;
        this.purpose = purpose;
        this.issued = issued;
        this.expires = expires;
        this.subject = subject;
        this.issuer = issuer;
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
     * It is read in this order, and refused at the first step it fails: what is expected
     * (`bad_purpose`, `bad_issuer`, `bad_audience`), the form (`malformed`), the key id
     * (`unknown_key`), the algorithm, which is that key's (`wrong_algorithm`), the signature
     * (`bad_signature`), the purpose (`wrong_purpose`), the claims (`malformed`), the issuer
     * (`wrong_issuer`), the audience (`wrong_audience`) and the times (`not_yet_valid`, `expired`).
     * Nothing a token claims is read before its signature holds.
     */
    async read(clock: Clock, presented: string, expect: Expect): Promise<Claims> {
        const asked = handed();
        if (asked !== undefined) {
            const leeway = leewayOf(expect.leeway ?? LEEWAY);
            const answer = await readThrough(asked, this.#keys, clock, presented, {
                ...expect,
                leeway,
            });
            return new Claims(
                answer.key_id,
                answer.purpose,
                dateOf(answer.issued),
                dateOf(answer.expires),
                answer.subject ?? undefined,
                answer.issuer ?? undefined,
                { hash: Hash.read(answer.hash), until: dateOf(answer.until) },
            );
        }
        const { purpose, issuer, audience } = expect;
        expectable(expect);
        const token = or('malformed', () => Compact.read(presented, MOST_TOKEN_BYTES));
        // The id picks one of the keys held, and is no place to look for another; and the key says
        // the algorithm, which the header has only to agree with.
        const id = token.keyId();
        const key = id === undefined ? undefined : this.#key(id);
        if (id === undefined || key === undefined) {
            throw new TokenError('unknown_key');
        }
        or('wrong_algorithm', () => token.algorithm([algorithmOf(key)]));
        if (!(await holds(key, utf8(token.signingInput()), token.signature()))) {
            throw new TokenError('bad_signature');
        }
        // Nothing of the header or the claims is believed before this.
        if (token.member('typ') !== typ(purpose)) {
            throw new TokenError('wrong_purpose');
        }
        const claims = said(or('malformed', () => token.unverifiedClaims()));
        if (issuer !== undefined && claims.issuer !== issuer) {
            throw new TokenError('wrong_issuer');
        }
        if (!isFor(claims.audiences, audience)) {
            throw new TokenError('wrong_audience');
        }
        const until = lastOf(claims, secondInDate(clock.now()), leewayOf(expect.leeway ?? LEEWAY));
        return new Claims(
            id,
            purpose,
            at(claims.issued),
            at(claims.expires),
            claims.subject,
            claims.issuer,
            { hash: Hash.of(presented), until: at(until) },
        );
    }

    /** Each id and the algorithm its key reads, never a key. */
    toJSON(): Record<string, Algorithm> {
        return Object.fromEntries(this.#keys.map(([id, key]) => [id, algorithmOf(key)]));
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

/** The one algorithm `key` checks. */
function algorithmOf(key: SharedKey | PublicKey): Algorithm {
    return key instanceof SharedKey ? 'HmacSha256' : 'Ed25519';
}

/** Refuses what no token says of itself, and no reader can expect of one. */
function expectable({ purpose, issuer, audience }: Expect): void {
    if (!purposed(purpose)) {
        throw new TokenError('bad_purpose');
    }
    if (issuer !== undefined && !carried(issuer)) {
        throw new TokenError('bad_issuer');
    }
    if (audience !== undefined && !carried(audience)) {
        throw new TokenError('bad_audience');
    }
}

/**
 * The second a token of `claims` is read until, `leeway` past its expiry, where `now` is before it
 * and not before the token begins.
 */
function lastOf(claims: Said, now: number, leeway: number): number {
    if (now + leeway < claims.begins) {
        throw new TokenError('not_yet_valid');
    }
    const until = claims.expires + leeway;
    // A clock that reads no time reads no token as in its life.
    if (Number.isNaN(now) || now >= until) {
        throw new TokenError('expired');
    }
    return until;
}

/** What `ask` answers of a token, or the refusal `kind` where the JWS reader refuses it. */
function or<T>(kind: Kind, ask: () => T): T {
    try {
        return ask();
    } catch {
        throw new TokenError(kind);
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
    if (signature.length !== (key instanceof SharedKey ? HMAC_BYTES : ED25519_BYTES)) {
        return false;
    }
    try {
        return await verify(algorithmOf(key), key, message, signature);
    } catch (error) {
        throw unsignable(error);
    }
}

/** `asked` as whole seconds from none to `MOST_LIFE`, so no leeway makes a token last for ever. */
function leewayOf(asked: number): number {
    return Number.isNaN(asked) ? 0 : Math.min(Math.max(Math.floor(asked), 0), MOST_LIFE);
}

// Node's inspector shows each id and the algorithm its key reads, as the Rust crate's `Debug` does,
// and never a key.
inspectedAs(Keys, 'Keys', (keys) => keys.toJSON());
